//! 带加速和断点续传的下载小工具喵~
use crate::git::accelerate;
use crate::paint::{self, Paint};
use crossterm::event::{read, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use serde_json::{Value, json};
use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

fn apply_noninteractive(command: &mut Command) {
    if crate::output::no_input() {
        command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_PAGER", "cat")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true");
    }
}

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
    name: Option<&str>,
    extract: bool,
    force: bool,
    restart: bool,
    no_proxy: bool,
    proxy_override: Option<&str>,
) -> Result<(), String> {
    let p = Paint::auto();
    let json_mode = crate::output::json_mode();
    let cfg = crate::config::RuntimeConfig::load();
    let output_path = configured_output(output, &cfg)?;
    let candidates = resolve_candidates(source, branch)?;
    let proxy = proxy_override
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .unwrap_or_else(crate::load_proxy);
    let mut last_error = String::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let filename = name.unwrap_or(&candidate.filename);
        let destination = destination_for(filename, output_path.as_deref())?;
        if destination.exists() && !force {
            return Err(format!(
                "{} 已经存在啦喵~想覆盖就加 --force 哦喵~",
                crate::git::display_path(&destination)
            ));
        }
        let use_proxy = !no_proxy && candidate.url.starts_with("https://github.com/");
        let accelerated = accelerate(&proxy, &candidate.url);
        let use_proxy = use_proxy && accelerated != candidate.url;
        if !json_mode {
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
        }
        let part = part_path(&destination);
        if restart || !cfg.resume {
            let _ = fs::remove_file(&part);
        }
        let started = Instant::now();
        match download_with_fallback(&candidate.url, &destination, &part, use_proxy, &proxy, &p) {
            Ok(size) => {
                let elapsed = started.elapsed().as_secs_f64().max(0.001);
                let speed = human_size((size as f64 / elapsed) as u64);
                let extracted = if extract {
                    extract_archive(&destination)?
                } else {
                    None
                };
                if json_mode {
                    crate::output::success(json!({
                        "action": "download",
                        "source": source,
                        "path": destination.display().to_string(),
                        "size": size,
                        "elapsed_seconds": elapsed,
                        "channel": if use_proxy { "proxy" } else { "direct" },
                        "extracted_to": extracted.as_ref().map(|path| path.display().to_string()),
                    }));
                    return Ok(());
                }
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
                if let Some(dir) = &extracted {
                    println!(
                        "  {}  {}",
                        p.fg(paint::OVERLAY, "解压到"),
                        p.fg(paint::TEXT, &crate::git::display_path(dir))
                    );
                } else if extract {
                    println!(
                        "  {} {}",
                        p.fg(paint::YELLOW, "\u{f071}"),
                        p.fg(
                            paint::SUBTEXT,
                            "这个格式不会自动解压喵~支持 zip / tar / tar.gz / tgz / tar.xz / tar.bz2"
                        )
                    );
                }
                return Ok(());
            }
            Err(error) => {
                last_error = error;
                if index + 1 < candidates.len() && !json_mode {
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

fn configured_output(
    output: Option<&Path>,
    cfg: &crate::config::RuntimeConfig,
) -> Result<Option<PathBuf>, String> {
    if let Some(path) = output {
        return Ok(Some(path.to_path_buf()));
    }
    if cfg.download_dir.trim().is_empty() {
        return Ok(None);
    }
    let dir = crate::expand_tilde(Path::new(&cfg.download_dir));
    fs::create_dir_all(&dir).map_err(|err| format!("下载目录建不出来喵~：{err}"))?;
    Ok(Some(dir))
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

/// 下载完顺手解压喵~ 不认识的格式返回 None，交给上层提示喵~
fn extract_archive(archive: &Path) -> Result<Option<PathBuf>, String> {
    let lower = archive
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (program, flag) = if lower.ends_with(".zip") {
        ("unzip", "-o")
    } else if lower.ends_with(".tar")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".txz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tbz2")
        || lower.ends_with(".tar.zst")
    {
        ("tar", "-xf")
    } else {
        return Ok(None);
    };
    let Some(file) = archive.file_name() else {
        return Err("这个下载文件的名字怪怪的喵~解压不了".to_string());
    };
    let parent = archive
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let status = Command::new(program)
        .arg(flag)
        .arg(file)
        .current_dir(parent)
        .status()
        .map_err(|err| format!("自动解压要调用 {program} 喵~没找到的话先装一下：{err}"))?;
    if !status.success() {
        return Err(format!(
            "{program} 解压没成功喵~（退出码 {:?}）",
            status.code()
        ));
    }
    Ok(Some(
        fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf()),
    ))
}

fn progress_enabled() -> bool {
    !crate::output::json_mode()
        && std::io::stdout().is_terminal()
        && std::env::var("TERM").is_ok_and(|term| term != "dumb")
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
    proxy: &str,
    p: &Paint,
) -> Result<u64, String> {
    let mut urls = Vec::new();
    if use_proxy {
        let accelerated = accelerate(proxy, direct_url);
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

struct ReleaseInfo {
    tag: String,
    name: String,
    prerelease: bool,
    date: String,
}

struct AssetInfo {
    name: String,
    url: String,
    size: u64,
}

fn clip(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn parse_repo_source(source: &str) -> Result<(String, String), String> {
    let source = source.trim();
    let stripped = source
        .strip_prefix("https://github.com/")
        .or_else(|| source.strip_prefix("http://github.com/"))
        .unwrap_or(source);
    let cleaned = stripped.split(['?', '#']).next().unwrap_or(stripped);
    let cleaned = cleaned.trim_end_matches('/');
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
            "Release 下载要写 owner/repo 或者 GitHub 仓库链接喵~：{source}"
        ));
    }
    Ok((format!("{}/{}", parts[0], parts[1]), parts[1].to_string()))
}

fn gh_json(args: &[String]) -> Result<Value, String> {
    let mut command = Command::new("gh");
    command.args(args);
    apply_noninteractive(&mut command);
    let output = command
        .output()
        .map_err(|err| format!("跑不了 gh 喵~先装一下 GitHub CLI 吧喵~：{err}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if detail.is_empty() {
            format!("gh {} 没有成功喵~", args.join(" "))
        } else {
            detail
        });
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("gh 返回的数据人家看不懂喵~：{err}"))
}

fn fetch_releases(repo: &str, limit: usize) -> Result<Vec<ReleaseInfo>, String> {
    let args: Vec<String> = vec![
        "release".to_string(),
        "list".to_string(),
        "--repo".to_string(),
        repo.to_string(),
        "--limit".to_string(),
        limit.clamp(1, 100).to_string(),
        "--json".to_string(),
        "tagName,name,isPrerelease,publishedAt".to_string(),
    ];
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|item| {
            let tag = item.get("tagName")?.as_str()?.to_string();
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let prerelease = item
                .get("isPrerelease")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let published = item
                .get("publishedAt")
                .and_then(Value::as_str)
                .unwrap_or("");
            let date = published.get(..10).unwrap_or(published).to_string();
            Some(ReleaseInfo {
                tag,
                name,
                prerelease,
                date,
            })
        })
        .collect())
}

fn fetch_assets(repo: &str, tag: &str) -> Result<Vec<AssetInfo>, String> {
    let args: Vec<String> = vec![
        "release".to_string(),
        "view".to_string(),
        tag.to_string(),
        "--repo".to_string(),
        repo.to_string(),
        "--json".to_string(),
        "assets".to_string(),
    ];
    let value = gh_json(&args)?;
    let list = value
        .get("assets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let url = item
                .get("url")
                .or_else(|| item.get("browserDownloadUrl"))
                .and_then(Value::as_str)?
                .to_string();
            let size = item.get("size").and_then(Value::as_u64).unwrap_or(0);
            Some(AssetInfo { name, url, size })
        })
        .collect())
}

struct RawModeGuard;

impl RawModeGuard {
    fn new() -> Result<Self, String> {
        enable_raw_mode().map_err(|err| format!("终端切不到选择模式喵~：{err}"))?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

/// 上下键选择列表项喵~ 返回 None 表示用户取消啦~
fn pick_index(title: &str, items: &[String], p: Paint) -> Result<Option<usize>, String> {
    if items.is_empty() {
        return Ok(None);
    }
    if crate::output::no_input() {
        return Err("--no-input 下不能上下选择喵~请用 --tag / --asset 指定喵~".to_string());
    }
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("上下选择要在交互终端里哦喵~不能重定向输入喵~".to_string());
    }
    let page = 10usize;
    let mut selected = 0usize;
    let mut offset = 0usize;
    println!();
    println!(
        "  {} {}  {}",
        p.fg(paint::MAUVE, DOWNLOAD_ICON),
        p.bold(title),
        p.dim("↑/↓ 选择 · Enter 确认 · Esc 取消")
    );
    let _guard = RawModeGuard::new()?;
    let mut drawn = 0usize;
    loop {
        if selected < offset {
            offset = selected;
        }
        if selected >= offset + page {
            offset = selected + 1 - page;
        }
        let end = (offset + page).min(items.len());
        let mut lines: Vec<String> = Vec::new();
        for (index, item) in items.iter().enumerate().skip(offset).take(end - offset) {
            if index == selected {
                lines.push(format!(
                    "  {} {}",
                    p.fg(paint::GREEN, ">"),
                    p.fg(paint::LAVENDER, item)
                ));
            } else {
                lines.push(format!("    {}", p.fg(paint::TEXT, item)));
            }
        }
        lines.push(format!(
            "  {}",
            p.dim(&format!("{}/{}", selected + 1, items.len()))
        ));
        let mut out = std::io::stdout();
        if drawn > 0 {
            let _ = write!(out, "\x1b[{drawn}A\x1b[J");
        }
        for line in &lines {
            let _ = write!(out, "\r\x1b[2K{line}\r\n");
        }
        let _ = out.flush();
        drawn = lines.len();
        let event = read().map_err(|err| format!("读按键失败喵~：{err}"))?;
        if let Event::Key(key) = event {
            if key.kind != KeyEventKind::Press && key.kind != KeyEventKind::Repeat {
                continue;
            }
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = selected.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if selected + 1 < items.len() {
                        selected += 1;
                    }
                }
                KeyCode::PageUp => selected = selected.saturating_sub(page),
                KeyCode::PageDown => selected = (selected + page).min(items.len() - 1),
                KeyCode::Home => selected = 0,
                KeyCode::End => selected = items.len() - 1,
                KeyCode::Enter => return Ok(Some(selected)),
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(None);
                }
                _ => {}
            }
        }
    }
}

pub fn download_release(
    source: &str,
    output: Option<&Path>,
    tag: Option<&str>,
    asset_name: Option<&str>,
    latest: bool,
    include_prereleases: bool,
    limit: Option<usize>,
    name: Option<&str>,
    extract: bool,
    force: bool,
    restart: bool,
    no_proxy: bool,
    proxy_override: Option<&str>,
) -> Result<(), String> {
    let p = Paint::auto();
    let json_mode = crate::output::json_mode();
    let cfg = crate::config::RuntimeConfig::load();
    let output_path = configured_output(output, &cfg)?;
    let (repo, _repo_name) = parse_repo_source(source)?;
    if json_mode && tag.is_none() && !latest {
        return Err(
            "--json 下请用 --tag 或 --latest 指定 Release，再用 --asset 指定文件喵~".to_string(),
        );
    }
    let release_limit = limit.unwrap_or(cfg.release_limit);
    let proxy = proxy_override
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .unwrap_or_else(crate::load_proxy);
    let release_tag = if let Some(tag) = tag {
        tag.to_string()
    } else {
        let releases = fetch_releases(&repo, release_limit)?;
        if releases.is_empty() {
            return Err(format!("{repo} 还没有 Release 喵~"));
        }
        if latest {
            releases
                .iter()
                .find(|release| include_prereleases || !release.prerelease)
                .map(|release| release.tag.clone())
                .ok_or_else(|| {
                    format!(
                        "{repo} 还没有正式版 Release 喵~想拿预发布就加 --include-prereleases 喵~"
                    )
                })?
        } else {
            println!();
            println!(
                "  {}  {} 的 Release 列表",
                p.fg(paint::MAUVE, DOWNLOAD_ICON),
                p.bold(&repo)
            );
            let labels: Vec<String> = releases
                .iter()
                .map(|release| {
                    let badge = if release.prerelease {
                        "预发布"
                    } else {
                        "正式版"
                    };
                    let title = if release.name.is_empty() || release.name == release.tag {
                        String::new()
                    } else {
                        format!("  {}", clip(&release.name, 28))
                    };
                    format!(
                        "{}  {}{}  {}",
                        release.tag, badge, title, release.date
                    )
                })
                .collect();
            let Some(release_index) = pick_index("选择要下载的 Release", &labels, p)? else {
                return Err("取消选择啦喵~".to_string());
            };
            releases[release_index].tag.clone()
        }
    };
    let assets = fetch_assets(&repo, &release_tag)?;
    if assets.is_empty() {
        return Err(format!("Release {release_tag} 里没有可下载的文件喵~"));
    }
    if json_mode && asset_name.is_none() && assets.len() > 1 {
        return Err("--json 下 Release 有多个文件，请用 --asset 指定要下载哪个喵~".to_string());
    }
    let asset_index = if let Some(wanted) = asset_name {
        assets
            .iter()
            .position(|asset| asset.name == wanted)
            .ok_or_else(|| {
                let names = assets
                    .iter()
                    .map(|asset| asset.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                format!("这个 Release 里没有叫 {wanted} 的文件喵~有：{names}")
            })?
    } else if assets.len() == 1 {
        0
    } else {
        let asset_labels: Vec<String> = assets
            .iter()
            .map(|asset| format!("{}  {}", asset.name, human_size(asset.size)))
            .collect();
        let Some(index) = pick_index("选择要下载的文件", &asset_labels, p)? else {
            return Err("取消选择啦喵~".to_string());
        };
        index
    };
    let asset = &assets[asset_index];
    let filename = name.unwrap_or(&asset.name);
    let destination = destination_for(filename, output_path.as_deref())?;
    if destination.exists() && !force {
        return Err(format!(
            "{} 已经存在啦喵~想覆盖就加 --force 哦喵~",
            crate::git::display_path(&destination)
        ));
    }
    let accelerated = accelerate(&proxy, &asset.url);
    let use_proxy =
        !no_proxy && asset.url.starts_with("https://github.com/") && accelerated != asset.url;
    if !json_mode {
        println!();
        println!(
            "  {} {}  {}",
            p.fg(paint::GREEN, CHECK_ICON),
            p.fg(paint::LAVENDER, &release_tag),
            p.fg(paint::TEXT, &asset.name)
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "地址"),
            p.fg(paint::TEXT, &asset.url)
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "位置"),
            p.fg(paint::SUBTEXT, &crate::git::display_path(&destination))
        );
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "通道"),
            p.fg(paint::GREEN, if use_proxy { "加速镜像" } else { "直连" })
        );
        println!();
    }
    let part = part_path(&destination);
    if restart || !cfg.resume {
        let _ = fs::remove_file(&part);
    }
    let started = Instant::now();
    let size = download_with_fallback(&asset.url, &destination, &part, use_proxy, &proxy, &p)?;
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let speed = human_size((size as f64 / elapsed) as u64);
    let extracted = if extract {
        extract_archive(&destination)?
    } else {
        None
    };
    if json_mode {
        crate::output::success(json!({
            "action": "download-release",
            "repository": repo,
            "tag": release_tag,
            "asset": asset.name.as_str(),
            "path": destination.display().to_string(),
            "size": size,
            "elapsed_seconds": elapsed,
            "channel": if use_proxy { "proxy" } else { "direct" },
            "extracted_to": extracted.as_ref().map(|path| path.display().to_string()),
        }));
        return Ok(());
    }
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
    if let Some(dir) = &extracted {
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "解压到"),
            p.fg(paint::TEXT, &crate::git::display_path(dir))
        );
    } else if extract {
        println!(
            "  {} {}",
            p.fg(paint::YELLOW, "\u{f071}"),
            p.fg(
                paint::SUBTEXT,
                "这个格式不会自动解压喵~支持 zip / tar / tar.gz / tgz / tar.xz / tar.bz2"
            )
        );
    }
    Ok(())
}

pub fn list_release(
    source: &str,
    tag: Option<&str>,
    limit: Option<usize>,
    include_prereleases: bool,
) -> Result<(), String> {
    let p = Paint::auto();
    let json_mode = crate::output::json_mode();
    let cfg = crate::config::RuntimeConfig::load();
    let (repo, _repo_name) = parse_repo_source(source)?;
    let limit = limit.unwrap_or(cfg.release_limit);
    if let Some(tag) = tag {
        let assets = fetch_assets(&repo, tag)?;
        if json_mode {
            crate::output::success(json!({
                "action": "download-list-assets",
                "repository": repo,
                "tag": tag,
                "assets": assets
                    .iter()
                    .map(|asset| json!({
                        "name": asset.name,
                        "size": asset.size,
                        "url": asset.url,
                    }))
                    .collect::<Vec<_>>(),
            }));
            return Ok(());
        }
        println!();
        println!(
            "  {}  {} {} 的文件",
            p.fg(paint::MAUVE, DOWNLOAD_ICON),
            p.bold(&repo),
            p.fg(paint::LAVENDER, tag)
        );
        println!();
        if assets.is_empty() {
            println!("  {}", p.dim("这个 Release 里没有文件喵~"));
        }
        for asset in &assets {
            println!(
                "    {}  {}",
                p.fg(paint::TEXT, &format!("{:<42}", clip(&asset.name, 42))),
                p.fg(paint::LAVENDER, &human_size(asset.size))
            );
        }
        println!();
        return Ok(());
    }
    let releases = fetch_releases(&repo, limit)?;
    let visible: Vec<&ReleaseInfo> = releases
        .iter()
        .filter(|release| include_prereleases || !release.prerelease)
        .collect();
    if json_mode {
        crate::output::success(json!({
            "action": "download-list-releases",
            "repository": repo,
            "include_prereleases": include_prereleases,
            "releases": visible
                .iter()
                .map(|release| json!({
                    "tag": release.tag,
                    "name": release.name,
                    "prerelease": release.prerelease,
                    "date": release.date,
                }))
                .collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    println!();
    println!(
        "  {}  {} 的 Release 列表",
        p.fg(paint::MAUVE, DOWNLOAD_ICON),
        p.bold(&repo)
    );
    println!();
    if visible.is_empty() {
        println!(
            "  {}",
            p.dim("还没有正式版 Release 喵~加 --include-prereleases 看看预发布喵~")
        );
    }
    for release in &visible {
        let badge = if release.prerelease {
            p.fg(paint::YELLOW, "预发布")
        } else {
            p.fg(paint::GREEN, "正式版")
        };
        let title = if release.name.is_empty() || release.name == release.tag {
            String::new()
        } else {
            format!("  {}", clip(&release.name, 32))
        };
        println!(
            "    {}  {}  {}  {}",
            p.fg(paint::LAVENDER, &format!("{:<20}", release.tag)),
            badge,
            p.fg(paint::TEXT, &title),
            p.fg(paint::OVERLAY, &release.date)
        );
    }
    println!();
    println!(
        "  {} {}",
        p.fg(paint::OVERLAY, "下一步"),
        p.fg(
            paint::SUBTEXT,
            &format!("gxc download {repo} --release --tag <标签> --list 看文件喵~")
        )
    );
    println!();
    Ok(())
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
