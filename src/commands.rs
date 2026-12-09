use crate::api::ApiClient;
use crate::cache::{Cache, STALE_CACHE_SECS};
use crate::cli::{CacheAction, ConfigAction};
use crate::config::{Config, Paths};
use crate::format;
use crate::icons;
use crate::local::{self, LocalRepo};
use crate::local_ops;
use crate::paint::{self, Paint};
use crate::theme::Theme;
use std::path::Path;
use std::process::Command;

pub fn status(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    println!("{}  [{}]", repo.display_root(), repo.branch);
    if !repo.upstream.is_empty() {
        let mut tracking = format!("upstream {}", repo.upstream);
        if repo.ahead > 0 {
            tracking.push_str(&format!("  ahead {}", repo.ahead));
        }
        if repo.behind > 0 {
            tracking.push_str(&format!("  behind {}", repo.behind));
        }
        println!("{tracking}");
    }
    if repo.files.is_empty() {
        println!("工作区干干净净喵~");
        return Ok(());
    }
    for file in &repo.files {
        let mark = if file.untracked() {
            "??".to_string()
        } else {
            format!("{}{}", file.index, file.worktree)
                .trim()
                .to_string()
        };
        println!("{:<2}  {:<6} {}", mark, file.status_label(), file.path);
    }
    Ok(())
}

pub fn log(path: &Path, limit: usize) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    if repo.commits.is_empty() {
        println!("还没有提交喵~");
        return Ok(());
    }
    for commit in repo.commits.iter().take(limit) {
        println!(
            "{}  {}  ({}, {})",
            commit.short, commit.summary, commit.author, commit.when
        );
    }
    Ok(())
}

pub fn tags(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    if repo.tags.is_empty() {
        println!("还没有标签喵~");
        return Ok(());
    }
    for tag in &repo.tags {
        if tag.subject.is_empty() {
            println!("{}  {}", tag.name, tag.when);
        } else {
            println!("{}  {}  {}", tag.name, tag.when, tag.subject);
        }
    }
    Ok(())
}

pub fn push(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let message = local_ops::push(&repo.root, &repo.branch)?;
    println!("{message}");
    Ok(())
}

pub fn clone(repo: &str, dir: Option<&Path>) -> Result<(), String> {
    let (full_name, name) = local::parse_repo_ref(repo)?;
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let target = match dir {
        Some(path) => crate::config::expand_tilde(&path.to_string_lossy()),
        None => std::env::current_dir()
            .map_err(|err| format!("找不到当前目录喵~：{err}"))?
            .join(&name),
    };
    let direct = format!("https://github.com/{full_name}.git");
    let client = ApiClient::without_auth(config.proxy.clone());
    let url = client.proxy_url(&direct);
    let paint = Paint::auto();

    println!();
    println!(
        "  {}",
        paint.fg(paint::MAUVE, &format!("{} gxt clone", icons::DOWNLOAD))
    );
    println!(
        "  {}  {}",
        paint.fg(paint::OVERLAY, "仓库"),
        paint.fg(paint::TEXT, &full_name)
    );
    println!(
        "  {}  {}",
        paint.fg(paint::OVERLAY, "来源"),
        paint.fg(
            paint::GREEN,
            if url == direct {
                "直连 GitHub"
            } else {
                "加速镜像"
            }
        )
    );
    println!(
        "  {}  {}",
        paint.fg(paint::OVERLAY, "位置"),
        paint.fg(paint::SUBTEXT, &format::display_path(&target))
    );
    println!();

    let status = Command::new("git")
        .args(["clone", "--progress", "--"])
        .arg(&url)
        .arg(&target)
        .status()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if !status.success() {
        return Err(match status.code() {
            Some(code) => format!("git clone 没成功喵~（退出码 {code}）"),
            None => "git clone 被信号中断了喵~".to_string(),
        });
    }
    if url != direct {
        // 克隆时走镜像，origin 留干净的 GitHub 地址喵~
        let _ = Command::new("git")
            .arg("-C")
            .arg(&target)
            .args(["remote", "set-url", "origin", &direct])
            .status();
    }
    println!();
    println!("  {} 克隆完成喵~", paint.fg(paint::GREEN, icons::CHECK));
    println!(
        "  {}  {}",
        paint.fg(paint::OVERLAY, "位置"),
        paint.fg(paint::TEXT, &format::display_path(&target))
    );
    Ok(())
}

pub fn repo_info(repo: &str) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let detail = client.repository(&full_name, false)?;
    let p = Paint::auto();
    let language = detail
        .language
        .as_deref()
        .and_then(icons::language)
        .unwrap_or(icons::CODE);

    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::REPO),
        p.bold(&detail.display_full_name())
    );
    if let Some(description) = detail
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        println!("  {}", p.fg(paint::SUBTEXT, description));
    }
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "星标"),
        p.fg(
            paint::TEXT,
            &format!(
                "{} {}",
                icons::STAR,
                format::human_count(detail.stargazers_count)
            )
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "Fork"),
        p.fg(
            paint::TEXT,
            &format!(
                "{} {}",
                icons::FORK,
                format::human_count(detail.forks_count)
            )
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "议题"),
        p.fg(
            paint::TEXT,
            &format!(
                "{} {}",
                icons::ISSUE,
                format::human_count(detail.open_issues_count)
            )
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "语言"),
        p.fg(
            paint::TEXT,
            &format!("{language} {}", detail.language_label())
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "分支"),
        p.fg(
            paint::TEXT,
            &format!(
                "{} {}",
                icons::BRANCH,
                if detail.default_branch.is_empty() {
                    "未知"
                } else {
                    &detail.default_branch
                }
            )
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "许可"),
        p.fg(
            paint::TEXT,
            &format!("{} {}", icons::LICENSE, detail.license_label())
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "可见"),
        p.fg(paint::TEXT, detail.visibility())
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "更新"),
        p.fg(paint::TEXT, &format::relative_time(detail.updated_at()))
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "大小"),
        p.fg(
            paint::TEXT,
            &format::format_size(detail.size.saturating_mul(1024))
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "地址"),
        p.fg(paint::BLUE, &detail.html_url)
    );
    Ok(())
}

pub fn repo_releases(repo: &str, limit: usize) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let releases = client.releases_limit(&full_name, false, limit)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::TAG),
        p.bold(&format!("{full_name} 的发行版"))
    );
    println!();
    if releases.is_empty() {
        println!("  {}", p.dim("还没有发行版喵~"));
        return Ok(());
    }
    for release in releases.iter().take(limit) {
        let mut meta = Vec::new();
        let badge = if release.draft {
            format!("{} ", p.fg(paint::RED, "草稿"))
        } else if release.prerelease {
            format!("{} ", p.fg(paint::YELLOW, "预发布"))
        } else {
            String::new()
        };
        meta.push(format!("{} 个文件", release.assets.len()));
        meta.push(format::relative_time(release.date()));
        println!(
            "  {}{}",
            p.fg(paint::LAVENDER, &release.tag_name),
            if release.title() == release.tag_name {
                String::new()
            } else {
                format!("  {}", p.fg(paint::TEXT, release.title()))
            }
        );
        println!("      {badge}{}", p.dim(&meta.join(" · ")));
        println!("      {}", p.fg(paint::OVERLAY, &release.html_url));
    }
    Ok(())
}

pub fn repo_issues(repo: &str, limit: usize) -> Result<(), String> {
    repo_issue_list(repo, limit, false)
}

pub fn repo_pulls(repo: &str, limit: usize) -> Result<(), String> {
    repo_issue_list(repo, limit, true)
}

fn repo_issue_list(repo: &str, limit: usize, pulls: bool) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let issues = client.issues(&full_name, crate::model::IssueState::Open, false)?;
    let items: Vec<_> = issues
        .into_iter()
        .filter(|issue| issue.is_pull_request() == pulls)
        .collect();
    let (kind, icon) = if pulls {
        ("合并请求", icons::PULL)
    } else {
        ("议题", icons::ISSUE)
    };
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icon),
        p.bold(&format!("{full_name} 打开的{kind}"))
    );
    println!();
    if items.is_empty() {
        println!("  {}", p.dim(&format!("没有打开的{kind}喵~")));
        return Ok(());
    }
    for issue in items.iter().take(limit) {
        let mut meta = Vec::new();
        if !issue.author().is_empty() {
            meta.push(format!("@{}", issue.author()));
        }
        if !issue.updated_at.is_empty() {
            meta.push(format::relative_time(&issue.updated_at));
        }
        let labels = issue.labels_label();
        if !labels.is_empty() {
            meta.push(labels);
        }
        println!(
            "  {}  {}",
            p.fg(paint::LAVENDER, &format!("#{}", issue.number)),
            p.fg(paint::TEXT, &issue.title)
        );
        if !meta.is_empty() {
            println!("      {}", p.dim(&meta.join(" · ")));
        }
    }
    println!();
    println!(
        "  {}",
        p.dim(&format!(
            "这次取到 {} 个，显示 {} 个喵~",
            items.len(),
            items.len().min(limit)
        ))
    );
    Ok(())
}

pub fn repo_readme(repo: &str) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let readme = client.readme(&full_name, "", false)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::BOOK),
        p.bold(if readme.name.is_empty() {
            "README"
        } else {
            &readme.name
        })
    );
    if !readme.path.is_empty() {
        println!("  {}", p.dim(&readme.path));
    }
    println!();
    let content = readme.content.trim_end();
    if content.is_empty() {
        println!("  {}", p.dim("README 空空的喵~"));
    } else {
        println!("{content}");
    }
    Ok(())
}

fn remote_client(repo: &str) -> Result<(String, ApiClient), String> {
    let (full_name, _) = local::parse_repo_ref(repo)?;
    let paths = Paths::discover();
    let config = Config::load(&paths);
    Ok((full_name, ApiClient::new(config.proxy.clone())))
}

pub fn config(action: ConfigAction) -> Result<(), String> {
    let paths = Paths::discover();
    let mut config = Config::load(&paths);
    match action {
        ConfigAction::Show => {
            let raw = std::fs::read_to_string(paths.config_file())
                .map_err(|err| format!("配置文件读不出来喵~：{err}"))?;
            print!("{raw}");
            return Ok(());
        }
        ConfigAction::Path => {
            println!("{}", format::display_path(&paths.config_file()));
            return Ok(());
        }
        ConfigAction::Get(key) => {
            println!("{}", config_value(&config, &key)?);
            return Ok(());
        }
        ConfigAction::Set(key, value) => {
            set_config_value(&mut config, &paths, &key, &value)?;
            config
                .save(&paths)
                .map_err(|err| format!("配置没存上喵~：{err}"))?;
            println!("{key} = {}", config_value(&config, &key)?);
            return Ok(());
        }
        ConfigAction::Summary => {}
    }
    println!("配置文件：{}", format::display_path(&paths.config_file()));
    println!("主题：{}", config.theme);
    println!("代理：{}", config.proxy);
    println!("下载目录：{}", config.download_dir);
    println!("提交条数：{}", config.commit_limit);
    Ok(())
}

fn config_value(config: &Config, key: &str) -> Result<String, String> {
    match key {
        "theme" => Ok(config.theme.clone()),
        "transparent" => Ok(config.transparent.to_string()),
        "proxy" => Ok(config.proxy.clone()),
        "repos_ttl_secs" => Ok(config.repos_ttl_secs.to_string()),
        "detail_ttl_secs" => Ok(config.detail_ttl_secs.to_string()),
        "search_ttl_secs" => Ok(config.search_ttl_secs.to_string()),
        "show_file_tree" => Ok(config.show_file_tree.to_string()),
        "show_readme" => Ok(config.show_readme.to_string()),
        "language_icons" => Ok(config.language_icons.to_string()),
        "release_default_draft" => Ok(config.release_default_draft.to_string()),
        "release_default_prerelease" => Ok(config.release_default_prerelease.to_string()),
        "release_default_generate_notes" => Ok(config.release_default_generate_notes.to_string()),
        "release_default_latest" => Ok(config.release_default_latest.to_string()),
        "download_dir" => Ok(config.download_dir.clone()),
        "commit_limit" => Ok(config.commit_limit.to_string()),
        _ => Err(format!(
            "不认识的配置键：{key}喵~支持 theme / transparent / proxy / repos_ttl_secs / detail_ttl_secs / search_ttl_secs / show_file_tree / show_readme / language_icons / release_default_draft / release_default_prerelease / release_default_generate_notes / release_default_latest / download_dir / commit_limit"
        )),
    }
}

fn set_config_value(
    config: &mut Config,
    paths: &Paths,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let boolean = || match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" => Ok(true),
        "false" | "0" | "off" | "no" => Ok(false),
        _ => Err(format!("这个键要写 true 或 false 喵~：{value}")),
    };
    let number = || {
        value
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("这个键要写正整数喵~：{value}"))
    };
    match key {
        "theme" => {
            let theme = value.trim().to_ascii_lowercase();
            if !Theme::exists(paths, &theme) {
                return Err(format!(
                    "主题 {theme} 还没装喵~把主题文件放到 ~/.config/gitx-tui/themes/{theme}.toml 再试喵~"
                ));
            }
            config.theme = theme;
        }
        "proxy" => config.proxy = value.trim().to_string(),
        "transparent" => config.transparent = boolean()?,
        "repos_ttl_secs" => config.repos_ttl_secs = number()?,
        "detail_ttl_secs" => config.detail_ttl_secs = number()?,
        "search_ttl_secs" => config.search_ttl_secs = number()?,
        "show_file_tree" => config.show_file_tree = boolean()?,
        "show_readme" => config.show_readme = boolean()?,
        "language_icons" => config.language_icons = boolean()?,
        "release_default_draft" => config.release_default_draft = boolean()?,
        "release_default_prerelease" => config.release_default_prerelease = boolean()?,
        "release_default_generate_notes" => config.release_default_generate_notes = boolean()?,
        "release_default_latest" => config.release_default_latest = boolean()?,
        "download_dir" => {
            if value.trim().is_empty() {
                return Err("下载目录不能空着喵~".to_string());
            }
            config.download_dir = value.trim().to_string();
        }
        "commit_limit" => {
            config.commit_limit = value
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|limit| (10..=100).contains(limit))
                .ok_or_else(|| "commit_limit 要写 10 到 100 喵~".to_string())?;
        }
        _ => return config_value(config, key).map(|_| ()),
    }
    Ok(())
}

pub fn remote_commits(repo: &str, limit: usize) -> Result<(), String> {
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let client = ApiClient::new(config.proxy.clone());
    let detail = client
        .repository(repo, true)
        .or_else(|_| client.repository(repo, false))?;
    let branch = detail.default_branch.clone();
    let mut commits = client.commits(repo, &branch, limit, detail.private)?;
    crate::model::sort_commits_by_date(&mut commits);
    println!("{repo} · {branch}");
    if commits.is_empty() {
        println!("这个分支还没有提交喵~");
        return Ok(());
    }
    for commit in commits {
        println!(
            "{}  {}  ({}, {})",
            commit.short_sha(),
            commit.summary(),
            commit.author_name(),
            format::relative_time(&commit.date())
        );
    }
    Ok(())
}

pub fn remote_branches(repo: &str) -> Result<(), String> {
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let client = ApiClient::new(config.proxy.clone());
    let branches = client
        .branches(repo, true)
        .or_else(|_| client.branches(repo, false))?;
    if branches.is_empty() {
        println!("这个仓库还没有分支喵~");
        return Ok(());
    }
    for branch in branches {
        let sha = branch.commit.sha.get(..7).unwrap_or(&branch.commit.sha);
        println!("{}  {}", branch.name, sha);
    }
    Ok(())
}

pub fn switch_branch(path: &Path, branch: &str) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    local_ops::checkout(&repo.root, branch)?;
    println!("切到 {branch} 分支啦喵~");
    Ok(())
}

pub fn cache(action: CacheAction) -> Result<(), String> {
    let paths = Paths::discover();
    let cache = Cache::new(paths.cache_dir().to_path_buf());
    match action {
        CacheAction::Path => {
            println!("{}", format::display_path(paths.cache_dir()));
        }
        CacheAction::Stats => {
            let stats = cache.stats();
            println!("缓存目录：{}", format::display_path(paths.cache_dir()));
            println!(
                "{} 个文件 · {}",
                stats.files,
                format::format_size(stats.bytes)
            );
        }
        CacheAction::Clear => {
            cache
                .clear()
                .map_err(|err| format!("缓存没清掉喵~：{err}"))?;
            println!("缓存清掉啦喵~");
        }
        CacheAction::Prune => {
            let removed = cache
                .prune_prefixes(&[""], STALE_CACHE_SECS)
                .map_err(|err| format!("旧缓存没清掉喵~：{err}"))?;
            println!(
                "7 天前的旧缓存清掉啦：{} 个文件 · {}喵~",
                removed.files,
                format::format_size(removed.bytes)
            );
        }
    }
    Ok(())
}

pub fn doctor() -> Result<(), String> {
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let cache = Cache::new(paths.cache_dir().to_path_buf());
    let stats = cache.stats();
    let git = Command::new("git")
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_else(|| "没有找到 git 喵~".to_string());
    let token = env_token()
        .or_else(|| {
            Command::new("gh")
                .args(["auth", "token", "--hostname", "github.com"])
                .output()
                .ok()
                .filter(|output| output.status.success())
                .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
                .filter(|token| !token.is_empty())
        })
        .is_some();
    println!("gxt {}", env!("CARGO_PKG_VERSION"));
    println!("git：{git}");
    println!(
        "GitHub 登录：{}",
        if token {
            "已登录喵~"
        } else {
            "未登录喵~"
        }
    );
    println!("主题：{}", config.theme);
    println!("代理：{}", config.proxy);
    println!("配置文件：{}", format::display_path(&paths.config_file()));
    println!(
        "缓存目录：{}（{} 个文件 · {}）",
        format::display_path(paths.cache_dir()),
        stats.files,
        format::format_size(stats.bytes)
    );
    Ok(())
}

fn env_token() -> Option<String> {
    ["GITHUB_TOKEN", "GH_TOKEN"]
        .iter()
        .find_map(|key| std::env::var(key).ok())
        .filter(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_set_validates_values() {
        let mut config = Config::default();
        let root = std::env::temp_dir().join(format!("gitx-tui-cmd-{}", std::process::id()));
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        set_config_value(&mut config, &paths, "commit_limit", "80").unwrap();
        assert_eq!(config.commit_limit, 80);
        assert!(set_config_value(&mut config, &paths, "commit_limit", "5").is_err());
        set_config_value(&mut config, &paths, "show_readme", "on").unwrap();
        assert!(config.show_readme);
        assert!(set_config_value(&mut config, &paths, "show_readme", "maybe").is_err());
        set_config_value(&mut config, &paths, "transparent", "on").unwrap();
        assert!(config.transparent);
        set_config_value(&mut config, &paths, "language_icons", "off").unwrap();
        assert!(!config.language_icons);
        assert!(set_config_value(&mut config, &paths, "theme", "neon").is_err());
        assert!(set_config_value(&mut config, &paths, "nope", "1").is_err());
    }
}
