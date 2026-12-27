//! 带加速和断点续传的下载小工具喵~
use crate::git::accelerate;
use crate::paint::{self, Paint};
use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const DOWNLOAD_ICON: &str = "\u{f019}";
const CHECK_ICON: &str = "\u{f00c}";

struct Candidate {
    url: String,
    filename: String,
}

pub fn run(
    source: &str,
    output: Option<&Path>,
    branch: Option<&str>,
    force: bool,
    restart: bool,
    no_proxy: bool,
) -> Result<(), String> {
    let p = Paint::auto();
    let candidates = resolve_candidates(source, branch)?;
    let mut last_error = String::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let destination = destination_for(&candidate.filename, output)?;
        if destination.exists() && !force {
            return Err(format!(
                "{} 已经存在啦喵~想覆盖就加 --force 哦喵~",
                crate::git::display_path(&destination)
            ));
        }
        let proxy = crate::load_proxy();
        let use_proxy = !no_proxy && candidate.url.starts_with("https://github.com/");
        let accelerated = accelerate(&proxy, &candidate.url);
        let use_proxy = use_proxy && accelerated != candidate.url;
        println!();
        println!(
            "  {} {}",
            p.fg(paint::MAUVE, DOWNLOAD_ICON),
            p.bold("gxc download")
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "地址"),
            p.fg(paint::TEXT, &candidate.url)
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "位置"),
            p.fg(paint::SUBTEXT, &crate::git::display_path(&destination))
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "通道"),
            p.fg(
                paint::GREEN,
                if use_proxy {
                    "加速镜像"
                } else {
                    "直连"
                }
            )
        );
        println!();
        let part = part_path(&destination);
        if restart {
            let _ = fs::remove_file(&part);
        }
        let started = Instant::now();
        match download_with_fallback(&candidate.url, &destination, &part, use_proxy, &p) {
            Ok(size) => {
                let elapsed = started.elapsed().as_secs_f64().max(0.001);
                let speed = human_size((size as f64 / elapsed) as u64);
                if progress_enabled() {
                    print!("\r\x1b[2K");
                    let _ = std::io::stdout().flush();
                }
                println!(
                    "  {} 下载完成喵~ {} · {:.1}s · {}/s",
                    p.fg(paint::GREEN, CHECK_ICON),
                    p.fg(paint::TEXT, &human_size(size)),
                    elapsed,
                    p.fg(paint::LAVENDER, &speed)
                );
                println!(
                    "  {}  {}",
                    p.fg(paint::OVERLAY, "文件"),
                    p.fg(paint::TEXT, &crate::git::display_path(&destination))
                );
                return Ok(());
            }
            Err(error) => {
                last_error = error;
                if index + 1 < candidates.len() {
                    println!(
                        "  {} 这个分支没下到，换下一个分支试试喵~",
                        p.fg(paint::YELLOW, "\u{f252}")
                    );
                }
            }
        }
    }
    Err(last_error)
}

fn resolve_candidates(source: &str, branch: Option<&str>) -> Result<Vec<Candidate>, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("要下载什么呀喵~给个链接或者 owner/repo 嘛喵~".to_string());
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        let filename = url_filename(source);
        return Ok(vec![Candidate {
            url: source.to_string(),
            filename,
        }]);
    }
    let cleaned = source.trim_end_matches('/');
    let cleaned = cleaned.strip_suffix(".git").unwrap_or(cleaned);
    let parts: Vec<&str> = cleaned.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() != 2
        || parts.iter().any(|part| {
            part.starts_with('.')
                || part.contains(':')
                || part.chars().any(char::is_whitespace)
        })
    {
        return Err(format!(
            "下载只支持 http(s) 链接和 owner/repo 喵~：{source}"
        ));
    }
    let (owner, repo) = (parts[0], parts[1]);
    let branches: Vec<String> = match branch {
        Some(branch) => vec![branch.to_string()],
        None => vec!["main".to_string(), "master".to_string()],
    };
    Ok(branches
        .into_iter()
        .map(|branch| Candidate {
            url: format!("https://github.com/{owner}/{repo}/archive/refs/heads/{branch}.zip"),
            filename: format!("{repo}-{branch}.zip"),
        })
        .collect())
}

fn url_filename(url: &str) -> String {
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    let last = clean.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    if last.is_empty() || last.contains(':') {
        "download".to_string()
    } else {
        last.to_string()
    }
}

fn destination_for(filename: &str, output: Option<&Path>) -> Result<PathBuf, String> {
    match output {
        Some(path) => {
            let path = crate::expand_tilde(path);
            let text = path.to_string_lossy();
            if path.is_dir() || text.ends_with('/') {
                fs::create_dir_all(&path)
                    .map_err(|err| format!("下载目录建不出来喵~：{err}"))?;
                Ok(path.join(filename))
            } else {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)
                        .map_err(|err| format!("下载目录建不出来喵~：{err}"))?;
                }
                Ok(path)
            }
        }
        None => {
            let dir = std::env::current_dir().map_err(|err| format!("找不到当前目录喵~：{err}"))?;
            Ok(dir.join(filename))
        }
    }
}

fn part_path(destination: &Path) -> PathBuf {
    let mut part = destination.as_os_str().to_os_string();
    part.push(".part");
    PathBuf::from(part)
}

fn progress_enabled() -> bool {
    std::io::stdout().is_terminal() && std::env::var("TERM").is_ok_and(|term| term != "dumb")
}

fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.2} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    }
}

fn draw_progress(
    p: Paint,
    received: u64,
    total: Option<u64>,
    started: Instant,
    last_draw: &mut Instant,
    last_bytes: &mut u64,
    last_time: &mut Instant,
) {
    if !progress_enabled() || last_draw.elapsed() < Duration::from_millis(120) {
        return;
    }
    *last_draw = Instant::now();
    let now = Instant::now();
    let dt = now.duration_since(*last_time).as_secs_f64().max(0.001);
    let speed = (received.saturating_sub(*last_bytes)) as f64 / dt;
    *last_bytes = received;
    *last_time = now;
    let _ = started;
    let size_text = human_size(received);
    let line = match total {
        Some(total) if total > 0 => {
            let percent = (received as f64 / total as f64 * 100.0).min(100.0);
            let width = 24usize;
            let filled = ((percent / 100.0) * width as f64).round() as usize;
            let bar = format!(
                "{}{}",
                "█".repeat(filled.min(width)),
                "░".repeat(width.saturating_sub(filled.min(width)))
            );
            format!(
                "  {} {}  {:>5.1}%  {}/{}  {}/s",
                p.fg(paint::MAUVE, DOWNLOAD_ICON),
                p.fg(paint::LAVENDER, &bar),
                percent,
                size_text,
                human_size(total),
                human_size(speed as u64)
            )
        }
        _ => format!(
            "  {} {}  {}/s",
            p.fg(paint::MAUVE, DOWNLOAD_ICON),
            size_text,
            human_size(speed as u64)
        ),
    };
    print!("\r\x1b[2K{line}");
    let _ = std::io::stdout().flush();
}

fn download_with_fallback(
    direct_url: &str,
    destination: &Path,
    part: &Path,
    use_proxy: bool,
    p: &Paint,
) -> Result<u64, String> {
    let mut urls = Vec::new();
    if use_proxy {
        let proxy = crate::load_proxy();
        let accelerated = accelerate(&proxy, direct_url);
        if accelerated != direct_url {
            urls.push(accelerated);
        }
    }
    urls.push(direct_url.to_string());
    let mut errors = Vec::new();
    for url in urls {
        match download_resume(&url, destination, part, p) {
            Ok(size) => return Ok(size),
            Err(error) => errors.push(error),
        }
    }
    Err(format!("下载没有成功：{}喵~", errors.join("；")))
}

fn download_resume(
    url: &str,
    destination: &Path,
    part: &Path,
    p: &Paint,
) -> Result<u64, String> {
    const MAX_RETRIES: usize = 4;
    let mut last_error = String::new();
    for attempt in 0..MAX_RETRIES {
        match download_attempt(url, destination, part, p) {
            Ok(size) => return Ok(size),
            Err((error, retryable)) => {
                last_error = error;
                if !retryable || attempt + 1 >= MAX_RETRIES {
                    break;
                }
                std::thread::sleep(Duration::from_millis(350 * (attempt as u64 + 1)));
            }
        }
    }
    Err(last_error)
}

fn download_attempt(
    url: &str,
    destination: &Path,
    part: &Path,
    p: &Paint,
) -> Result<u64, (String, bool)> {
    let have = fs::metadata(part).map(|meta| meta.len()).unwrap_or(0);
    let agent = build_agent();
    let mut request = agent
        .get(url)
        .header("Accept", "application/octet-stream");
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let mut response = request
        .call()
        .map_err(|err| (format!("网络没连上呢：{err}喵~"), true))?;
    let status = response.status().as_u16();
    if status == 416 {
        let _ = fs::remove_file(part);
        return Err(("续传位置不对喵~重新下一次喵~".to_string(), true));
    }
    let (offset, total) = match status {
        200 => {
            let total = response
                .headers()
                .get("content-length")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            (0_u64, total)
        }
        206 => {
            let range = response
                .headers()
                .get("content-range")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let parsed = range.as_deref().and_then(|value| {
                let body = value.strip_prefix("bytes ")?;
                let (span, total) = body.split_once('/')?;
                let (start, _end) = span.split_once('-')?;
                let start = start.trim().parse::<u64>().ok()?;
                let total = total.trim().parse::<u64>().ok()?;
                Some((start, total))
            });
            let Some((start, total)) = parsed else {
                return Err(("服务器给的分段信息看不懂喵~".to_string(), false));
            };
            if start != have {
                return Err((format!("续传位置对不上喵~（想要 {have}，给了 {start}）"), true));
            }
            (have, Some(total))
        }
        _ => {
            let body = response.body_mut().read_to_string().unwrap_or_default();
            let detail = body.split_whitespace().collect::<Vec<_>>().join(" ");
            let compact: String = detail.chars().take(120).collect();
            let message = if compact.is_empty() {
                format!("服务器回了 {status} 喵~")
            } else {
                format!("服务器回了 {status} 喵~：{compact}")
            };
            let retryable = status == 408 || status == 429 || status >= 500;
            return Err((message, retryable));
        }
    };
    if offset == 0 {
        let _ = fs::remove_file(part);
    }
    let mut file = if offset == 0 {
        fs::File::create(part)
    } else {
        fs::OpenOptions::new().append(true).open(part)
    }
    .map_err(|err| (format!("临时文件写不进去：{err}喵~"), false))?;
    let mut reader = response.body_mut().as_reader();
    let mut buffer = [0_u8; 128 * 1024];
    let mut received = offset;
    let started = Instant::now();
    let mut last_draw = Instant::now() - Duration::from_secs(1);
    let mut last_bytes = received;
    let mut last_time = Instant::now();
    draw_progress(
        *p,
        received,
        total,
        started,
        &mut last_draw,
        &mut last_bytes,
        &mut last_time,
    );
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(err) => {
                let _ = file.flush();
                return Err((
                    format!("下载到一半断掉了：{err}喵~会从断点接着下哦喵~"),
                    true,
                ));
            }
        };
        if let Some(total) = total
            && received + read as u64 > total
        {
            drop(file);
            let _ = fs::remove_file(part);
            return Err(("下载回来的内容比文件本身还长喵~".to_string(), false));
        }
        if let Err(err) = file.write_all(&buffer[..read]) {
            return Err((format!("文件写不进去：{err}喵~"), false));
        }
        received += read as u64;
        draw_progress(
            *p,
            received,
            total,
            started,
            &mut last_draw,
            &mut last_bytes,
            &mut last_time,
        );
    }
    if let Err(err) = file.flush() {
        return Err((format!("文件没有写完：{err}喵~"), true));
    }
    drop(file);
    if let Some(total) = total
        && received < total
    {
        return Err((format!("只下到 {received}/{total} 喵~会接着补上的喵~"), true));
    }
    if destination.exists() {
        let _ = fs::remove_file(destination);
    }
    if let Err(err) = fs::rename(part, destination) {
        return Err((format!("下载好了，但是改名没成功：{err}喵~"), false));
    }
    Ok(received)
}

fn build_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3600)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .user_agent(concat!("gxc/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}
