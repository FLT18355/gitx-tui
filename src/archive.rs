//! 纯手写的小 ZIP 打包器喵~只存不压，不拉额外依赖，给文件树目录下载用刚刚好~
use std::io::{Seek, Write};

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
/// UTF-8 文件名标记，中文路径也能乖乖解压喵~
const UTF8_FLAG: u16 = 0x0800;
/// 固定成 1980-01-01，不依赖系统时钟，压缩包内容更稳定喵~
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 0x0021;
const MAX_U16: usize = u16::MAX as usize;

struct CentralEntry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

/// 最小的 ZIP 写入器：只支持 stored（不压缩）方式，但对目录下载够用啦喵~
pub struct ZipWriter<W: Write + Seek> {
    out: W,
    entries: Vec<CentralEntry>,
    offset: u64,
}

impl<W: Write + Seek> ZipWriter<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            entries: Vec::new(),
            offset: 0,
        }
    }

    /// 塞进去一个文件喵~路径里的 `/` 会保留，Unicode 文件名会打上 UTF-8 标记~
    pub fn add_file(&mut self, name: &str, data: &[u8]) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("压缩包里的文件名空空的喵~".to_string());
        }
        let name_bytes = name.as_bytes();
        if name_bytes.len() > MAX_U16 {
            return Err(format!(
                "路径太长啦，压缩包装不下：{} 喵~",
                crate::format::truncate(name, 48)
            ));
        }
        if self.entries.len() >= MAX_U16 {
            return Err("文件太多啦，这个 ZIP 装不下更多项目喵~".to_string());
        }
        if data.len() > u32::MAX as usize {
            return Err(format!(
                "{} 太大啦，超过单个文件 4GB 的 ZIP 上限喵~",
                crate::format::truncate(name, 48)
            ));
        }
        if self.offset > u32::MAX as u64 {
            return Err("压缩包太大啦，超过 4GB 的 ZIP 上限喵~".to_string());
        }
        let crc = crc32(data);
        let size = data.len() as u32;
        let offset = self.offset as u32;
        let mut header = Vec::with_capacity(30 + name_bytes.len());
        header.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        header.extend_from_slice(&20u16.to_le_bytes());
        header.extend_from_slice(&UTF8_FLAG.to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.extend_from_slice(&DOS_TIME.to_le_bytes());
        header.extend_from_slice(&DOS_DATE.to_le_bytes());
        header.extend_from_slice(&crc.to_le_bytes());
        header.extend_from_slice(&size.to_le_bytes());
        header.extend_from_slice(&size.to_le_bytes());
        header.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.extend_from_slice(name_bytes);

        self.out
            .write_all(&header)
            .map_err(|err| format!("写压缩包头失败：{err}喵~"))?;
        self.out
            .write_all(data)
            .map_err(|err| format!("写压缩包内容失败：{err}喵~"))?;
        self.offset += header.len() as u64 + data.len() as u64;
        self.entries.push(CentralEntry {
            name: name.to_string(),
            crc,
            size,
            offset,
        });
        Ok(())
    }

    /// 把底层写入器拿出来喵~测试里方便检查写出的内容~
    #[cfg(test)]
    pub fn into_inner(self) -> W {
        self.out
    }

    /// 补上中央目录和结尾记录，返回最终文件大小喵~
    pub fn finish(&mut self) -> Result<u64, String> {
        let central_offset = self.offset;
        if central_offset > u32::MAX as u64 {
            return Err("压缩包太大啦，中央目录放不下喵~".to_string());
        }
        let mut central = Vec::new();
        for entry in &self.entries {
            let name_bytes = entry.name.as_bytes();
            central.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&UTF8_FLAG.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&DOS_TIME.to_le_bytes());
            central.extend_from_slice(&DOS_DATE.to_le_bytes());
            central.extend_from_slice(&entry.crc.to_le_bytes());
            central.extend_from_slice(&entry.size.to_le_bytes());
            central.extend_from_slice(&entry.size.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&entry.offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }
        if central.len() > u32::MAX as usize {
            return Err("中央目录太大啦，压缩包装不下喵~".to_string());
        }
        let central_size = central.len() as u32;
        let count = self.entries.len() as u16;
        self.out
            .write_all(&central)
            .map_err(|err| format!("写中央目录失败：{err}喵~"))?;
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&END_OF_CENTRAL.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&central_size.to_le_bytes());
        end.extend_from_slice(&(central_offset as u32).to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        self.out
            .write_all(&end)
            .map_err(|err| format!("写压缩包结尾失败：{err}喵~"))?;
        self.out
            .flush()
            .map_err(|err| format!("压缩包还没刷完：{err}喵~"))?;
        self.offset += central.len() as u64 + end.len() as u64;
        Ok(self.offset)
    }
}

/// 标准 CRC32，ZIP 校验就靠它啦喵~
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn crc32_matches_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn zip_contains_local_central_and_end_records() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_file("demo/src/main.rs", b"fn main() {}\n").unwrap();
        zip.add_file("demo/你好.txt", "喵~".as_bytes()).unwrap();
        let size = zip.finish().unwrap();
        let cursor = zip.into_inner();
        let bytes = cursor.into_inner();
        assert_eq!(size, bytes.len() as u64);
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert!(bytes.windows(4).any(|window| window == b"PK\x01\x02"));
        assert_eq!(&bytes[bytes.len() - 22..bytes.len() - 18], b"PK\x05\x06");
        assert_eq!(
            u16::from_le_bytes([bytes[bytes.len() - 12], bytes[bytes.len() - 11]]),
            2
        );
    }
}
