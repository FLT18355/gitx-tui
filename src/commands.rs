use crate::api::ApiClient;
use crate::app::Page;
use crate::cache::{Cache, STALE_CACHE_SECS};
use crate::cli::{CacheAction, ConfigAction};
use crate::config::{Config, Paths};
use crate::format;
use crate::icons;
use crate::local::{self, LocalRepo};
use crate::local_ops;
use crate::model::IssueState;
use crate::paint::{self, Paint};
use crate::theme::Theme;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn status(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}  {}",
        p.fg(paint::MAUVE, icons::REPO),
        p.bold(&repo.display_root()),
        p.fg(
            paint::LAVENDER,
            &format!(
                "[{}]",
                if repo.branch.is_empty() {
                    "HEAD"
                } else {
                    &repo.branch
                }
            )
        )
    );
    if !repo.upstream.is_empty() {
        let mut tracking = vec![p.fg(paint::SUBTEXT, &repo.upstream)];
        if repo.ahead > 0 {
            tracking.push(p.fg(paint::GREEN, &format!("↑{}", repo.ahead)));
        }
        if repo.behind > 0 {
            tracking.push(p.fg(paint::YELLOW, &format!("↓{}", repo.behind)));
        }
        if repo.ahead == 0 && repo.behind == 0 {
            tracking.push(p.fg(paint::GREEN, "同步"));
        }
        println!("  {}", tracking.join(" · "));
    }
    if repo.files.is_empty() {
        println!(
            "  {}",
            p.fg(paint::GREEN, &format!("{} 工作区干干净净喵~", icons::CHECK))
        );
        return Ok(());
    }
    println!();
    for file in &repo.files {
        let mark = if file.untracked() {
            "??".to_string()
        } else {
            format!("{}{}", file.index, file.worktree)
                .trim()
                .to_string()
        };
        let label = file.status_label();
        let color = status_color(&label);
        let pad = " ".repeat(6usize.saturating_sub(format::text_width(&label)));
        println!(
            "  {}  {}{}  {}",
            p.fg(color, &format!("{mark:<2}")),
            p.fg(color, &label),
            pad,
            p.fg(paint::TEXT, &file.path)
        );
    }
    Ok(())
}

pub fn log(path: &Path, limit: usize) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::COMMIT),
        p.bold(&repo.display_root())
    );
    println!();
    if repo.commits.is_empty() {
        println!("  {}", p.dim("还没有提交喵~"));
        return Ok(());
    }
    for commit in repo.commits.iter().take(limit) {
        println!(
            "  {}  {}{}",
            p.fg(paint::YELLOW, &commit.short),
            p.fg(paint::TEXT, &commit.summary),
            p.dim(&format!("  {} · {}", commit.author, commit.when))
        );
    }
    Ok(())
}

pub fn tags(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::TAG),
        p.bold(&repo.display_root())
    );
    println!();
    if repo.tags.is_empty() {
        println!("  {}", p.dim("还没有标签喵~"));
        return Ok(());
    }
    for tag in &repo.tags {
        let subject = if tag.subject.is_empty() || tag.subject == tag.name {
            String::new()
        } else {
            format!("  {}", p.fg(paint::TEXT, &tag.subject))
        };
        println!(
            "  {}  {}{}",
            p.fg(paint::LAVENDER, &tag.name),
            p.fg(paint::SUBTEXT, &tag.when),
            subject
        );
    }
    Ok(())
}

pub fn push(path: &Path) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let message = local_ops::push(&repo.root, &repo.branch)?;
    let p = Paint::auto();
    println!("  {} {}", p.fg(paint::GREEN, icons::CHECK), message);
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

pub fn repo_issues(repo: &str, limit: usize, state: IssueState) -> Result<(), String> {
    repo_issue_list(repo, limit, state, false)
}

pub fn repo_pulls(repo: &str, limit: usize, state: IssueState) -> Result<(), String> {
    repo_issue_list(repo, limit, state, true)
}

fn repo_issue_list(
    repo: &str,
    limit: usize,
    state: IssueState,
    pulls: bool,
) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let issues = client.issues(&full_name, state, false)?;
    let items: Vec<_> = issues
        .into_iter()
        .filter(|issue| issue.is_pull_request() == pulls)
        .collect();
    let (kind, icon) = if pulls {
        ("合并请求", icons::PULL)
    } else {
        ("议题", icons::ISSUE)
    };
    let scope = match state {
        IssueState::Open => "打开的",
        IssueState::Closed => "已关闭的",
        IssueState::All => "全部的",
    };
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icon),
        p.bold(&format!("{full_name} {scope}{kind}"))
    );
    println!();
    if items.is_empty() {
        println!("  {}", p.dim(&format!("没有{scope}{kind}喵~")));
        return Ok(());
    }
    for issue in items.iter().take(limit) {
        let mut meta = Vec::new();
        if !issue.author().is_empty() {
            meta.push(format!("@{}", issue.author()));
        }
        meta.push(issue.state_label().to_string());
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

fn issue_state_paint(issue: &crate::model::Issue) -> (&'static str, &'static str) {
    if issue.is_merged() {
        ("已合并", paint::BLUE)
    } else {
        match issue.state.as_str() {
            "open" => ("打开", paint::GREEN),
            "closed" => ("已关闭", paint::RED),
            _ => ("未知", paint::OVERLAY),
        }
    }
}

/// `gxt issue` / `gxt pr` 共用的只读详情页，直接在终端里看正文和评论喵~
pub fn issue_view(repo: &str, number: u64, limit: usize, pull_only: bool) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let issue = client.issue_detail(&full_name, number, false)?;
    if pull_only && !issue.is_pull_request() {
        return Err(format!("#{number} 是议题不是合并请求喵~"));
    }
    let comments = client.issue_comments(&full_name, number, false)?;
    let files = if issue.is_pull_request() {
        client.pull_files(&full_name, number, false)?
    } else {
        Vec::new()
    };
    let p = Paint::auto();
    let (state_label, state_color) = issue_state_paint(&issue);
    let icon = if issue.is_pull_request() {
        icons::PULL
    } else {
        icons::ISSUE
    };
    println!();
    println!(
        "  {}  {}  {}  {}",
        p.fg(paint::MAUVE, icon),
        p.fg(paint::BLUE, &format!("#{number}")),
        p.fg(state_color, state_label),
        p.bold(&format::clean_text(&issue.title))
    );
    let mut meta = vec![issue.kind_label().to_string(), full_name.clone()];
    if !issue.author().is_empty() {
        meta.push(format!("@{}", issue.author()));
    }
    if !issue.created_at.is_empty() {
        meta.push(format!("创建于 {}", format::relative_time(&issue.created_at)));
    }
    println!("  {}", p.dim(&meta.join(" · ")));
    let labels = issue.labels_label();
    if !labels.is_empty() {
        println!("  {} {}", p.fg(paint::OVERLAY, "标签"), p.fg(paint::YELLOW, &labels));
    }
    if let Some(milestone) = issue.milestone.as_ref()
        && !milestone.title.trim().is_empty()
    {
        println!(
            "  {} {}",
            p.fg(paint::OVERLAY, "里程碑"),
            p.fg(paint::YELLOW, &format::clean_text(&milestone.title))
        );
    }
    println!();
    println!("  {}", p.fg(paint::MAUVE, "正文喵~"));
    let body = format::clean_text(issue.body_text());
    for line in body.trim_end().lines() {
        println!("  {line}");
    }
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, "评论喵~"),
        p.dim(&format!(
            "{} 条，显示 {} 条",
            comments.len(),
            comments.len().min(limit)
        ))
    );
    if comments.is_empty() {
        println!("  {}", p.dim("还没有人评论喵~"));
    } else {
        for (index, comment) in comments.iter().take(limit).enumerate() {
            let author = if comment.author().is_empty() {
                "未知"
            } else {
                comment.author()
            };
            println!(
                "  {} {} · {}",
                p.fg(paint::MAUVE, &format!("#{} 条", index + 1)),
                p.fg(paint::TEXT, &format!("@{author}")),
                p.dim(&format::relative_time(&comment.created_at))
            );
            for line in format::clean_text(comment.body_text()).trim_end().lines() {
                println!("    {line}");
            }
        }
        if comments.len() > limit {
            println!(
                "  {}",
                p.dim(&format!("还有 {} 条评论喵~用 -n 调大显示条数吧喵~", comments.len() - limit))
            );
        }
    }
    if issue.is_pull_request() {
        println!();
        println!(
            "  {}  {}",
            p.fg(paint::MAUVE, "改动文件喵~"),
            p.dim(&format!(
                "{} 个，显示 {} 个",
                files.len(),
                files.len().min(limit)
            ))
        );
        if files.is_empty() {
            println!("  {}", p.dim("这个合并请求没有改动文件喵~"));
        } else {
            for file in files.iter().take(limit) {
                println!(
                    "  {} {}  {}  {}",
                    p.fg(paint::GREEN, &format!("+{}", file.additions)),
                    p.fg(paint::RED, &format!("-{}", file.deletions)),
                    p.fg(paint::OVERLAY, &file.status),
                    p.fg(paint::TEXT, &file.filename)
                );
            }
            if files.len() > limit {
                println!(
                    "  {}",
                    p.dim(&format!("还有 {} 个改动文件喵~用 -n 调大显示条数吧喵~", files.len() - limit))
                );
            }
        }
    }
    println!();
    println!("  {}", p.fg(paint::BLUE, &issue.html_url));
    Ok(())
}

pub fn remote_tags(repo: &str, limit: usize) -> Result<(), String> {
    let (full_name, client) = remote_client(repo)?;
    let tags = client.tags(&full_name, false)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::TAG),
        p.bold(&format!("{full_name} 的标签"))
    );
    println!();
    if tags.is_empty() {
        println!("  {}", p.dim("这个仓库还没有标签喵~"));
        return Ok(());
    }
    for tag in tags.iter().take(limit) {
        println!(
            "  {}  {}",
            p.fg(paint::LAVENDER, &format::clean_text(&tag.name)),
            p.dim(tag.short_sha())
        );
    }
    println!();
    println!(
        "  {}",
        p.dim(&format!(
            "一共 {} 个标签，显示 {} 个喵~",
            tags.len(),
            tags.len().min(limit)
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

pub fn add(paths: &[PathBuf]) -> Result<(), String> {
    let repo = LocalRepo::open(Path::new("."))?;
    let message = local_ops::add(&repo.root, paths)?;
    print_ok(&message);
    Ok(())
}

pub fn commit(
    message: Option<&str>,
    all: bool,
    amend: bool,
    allow_empty: bool,
    paths: &[String],
) -> Result<(), String> {
    let repo = LocalRepo::open(Path::new("."))?;
    let message = local_ops::commit(&repo.root, message, all, amend, allow_empty, paths)?;
    print_ok(&message);
    Ok(())
}

pub fn pull(path: &Path, rebase: bool) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let message = local_ops::pull(&repo.root, rebase)?;
    print_ok(&message);
    Ok(())
}

pub fn fetch(path: &Path, prune: bool) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    let message = local_ops::fetch(&repo.root, prune)?;
    print_ok(&message);
    Ok(())
}

pub fn tag_new(name: &str, message: Option<&str>) -> Result<(), String> {
    let repo = LocalRepo::open(Path::new("."))?;
    let message = local_ops::tag_new(&repo.root, name, message)?;
    print_ok(&message);
    Ok(())
}

pub fn tag_delete(name: &str) -> Result<(), String> {
    let repo = LocalRepo::open(Path::new("."))?;
    let message = local_ops::tag_delete(&repo.root, name)?;
    print_ok(&message);
    Ok(())
}

pub fn tag_push(name: Option<&str>) -> Result<(), String> {
    let repo = LocalRepo::open(Path::new("."))?;
    let message = local_ops::tag_push(&repo.root, name)?;
    print_ok(&message);
    Ok(())
}

fn print_ok(message: &str) {
    let p = Paint::auto();
    println!("  {} {}", p.fg(paint::GREEN, icons::CHECK), message);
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
            let p = Paint::auto();
            println!(
                "  {} {} = {}",
                p.fg(paint::GREEN, icons::CHECK),
                p.fg(paint::LAVENDER, &key),
                p.fg(paint::TEXT, &config_value(&config, &key)?)
            );
            return Ok(());
        }
        ConfigAction::Summary => {}
    }
    let p = Paint::auto();
    println!();
    println!("  {}  {}", p.fg(paint::MAUVE, icons::COGS), p.bold("配置"));
    println!();
    row(
        p,
        "文件",
        &p.fg(paint::TEXT, &format::display_path(&paths.config_file())),
    );
    row(p, "主题", &p.fg(paint::TEXT, &config.theme));
    row(p, "代理", &p.fg(paint::TEXT, &config.proxy));
    row(p, "下载", &p.fg(paint::TEXT, &config.download_dir));
    row(
        p,
        "提交",
        &p.fg(paint::TEXT, &config.commit_limit.to_string()),
    );
    row(
        p,
        "默认页",
        &p.fg(paint::TEXT, &config.default_page),
    );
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
        "search_forks" => Ok(config.search_forks.to_string()),
        "show_file_tree" => Ok(config.show_file_tree.to_string()),
        "show_readme" => Ok(config.show_readme.to_string()),
        "language_icons" => Ok(config.language_icons.to_string()),
        "release_default_draft" => Ok(config.release_default_draft.to_string()),
        "release_default_prerelease" => Ok(config.release_default_prerelease.to_string()),
        "release_default_generate_notes" => Ok(config.release_default_generate_notes.to_string()),
        "release_default_latest" => Ok(config.release_default_latest.to_string()),
        "download_dir" => Ok(config.download_dir.clone()),
        "clone_dir" => Ok(config.clone_dir.clone()),
        "local_clone_dir" => Ok(config.local_clone_dir.clone()),
        "commit_limit" => Ok(config.commit_limit.to_string()),
        "default_page" => Ok(config.default_page.clone()),
        _ => Err(format!(
            "不认识的配置键：{key}喵~支持 theme / transparent / proxy / repos_ttl_secs / detail_ttl_secs / search_ttl_secs / search_forks / show_file_tree / show_readme / language_icons / release_default_draft / release_default_prerelease / release_default_generate_notes / release_default_latest / download_dir / clone_dir / local_clone_dir / commit_limit / default_page"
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
        "search_forks" => config.search_forks = boolean()?,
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
        "clone_dir" => {
            if value.trim().is_empty() {
                return Err("克隆目录不能空着喵~".to_string());
            }
            config.clone_dir = value.trim().to_string();
        }
        "local_clone_dir" => {
            if value.trim().is_empty() {
                return Err("本地克隆目录不能空着喵~".to_string());
            }
            config.local_clone_dir = value.trim().to_string();
        }
        "commit_limit" => {
            config.commit_limit = value
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|limit| (10..=100).contains(limit))
                .ok_or_else(|| "commit_limit 要写 10 到 100 喵~".to_string())?;
        }
        "default_page" => {
            let raw = value.trim().to_ascii_lowercase();
            let valid = [
                "home",
                "repositories",
                "repos",
                "starred",
                "search",
                "trending",
                "account",
                "notifications",
                "gists",
                "local",
                "local_clones",
                "clones",
                "insights",
            ];
            if !valid.contains(&raw.as_str()) {
                return Err(format!(
                    "default_page 只支持 home / repositories / starred / search / trending / account / notifications / gists / local / insights 喵~：{value}"
                ));
            }
            config.default_page = Page::from_default_name(&raw).default_name().to_string();
        }
        _ => return config_value(config, key).map(|_| ()),
    }
    Ok(())
}

pub fn remote_commits(repo: &str, limit: usize) -> Result<(), String> {
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let client = ApiClient::new(config.proxy.clone());
    let detail = client.repository(repo, false)?;
    let branch = detail.default_branch.clone();
    let mut commits = client.commits(repo, &branch, limit, 1, detail.private)?;
    crate::model::sort_commits_by_date(&mut commits);
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}  {}",
        p.fg(paint::MAUVE, icons::COMMIT),
        p.bold(repo),
        p.fg(paint::LAVENDER, &branch)
    );
    println!();
    if commits.is_empty() {
        println!("  {}", p.dim("这个分支还没有提交喵~"));
        return Ok(());
    }
    for commit in commits {
        println!(
            "  {}  {}{}",
            p.fg(paint::YELLOW, commit.short_sha()),
            p.fg(paint::TEXT, commit.summary()),
            p.dim(&format!(
                "  {} · {}",
                commit.author_name(),
                format::relative_time(commit.date())
            ))
        );
    }
    Ok(())
}

pub fn remote_branches(repo: &str) -> Result<(), String> {
    let paths = Paths::discover();
    let config = Config::load(&paths);
    let client = ApiClient::new(config.proxy.clone());
    let branches = client.branches(repo, false)?;
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::BRANCH),
        p.bold(&format!("{repo} 的分支"))
    );
    println!();
    if branches.is_empty() {
        println!("  {}", p.dim("这个仓库还没有分支喵~"));
        return Ok(());
    }
    let count = branches.len();
    for branch in branches {
        let sha = branch.commit.sha.get(..7).unwrap_or(&branch.commit.sha);
        println!("  {}  {}", p.fg(paint::LAVENDER, &branch.name), p.dim(sha));
    }
    println!();
    println!("  {}", p.dim(&format!("这次取到 {count} 个分支喵~")));
    Ok(())
}

pub fn switch_branch(path: &Path, branch: &str) -> Result<(), String> {
    let repo = LocalRepo::open(path)?;
    local_ops::checkout(&repo.root, branch)?;
    let p = Paint::auto();
    println!(
        "  {} 切到 {} 分支啦喵~",
        p.fg(paint::GREEN, icons::CHECK),
        p.fg(paint::LAVENDER, branch)
    );
    Ok(())
}

pub fn cache(action: CacheAction) -> Result<(), String> {
    let paths = Paths::discover();
    let cache = Cache::new(paths.cache_dir().to_path_buf());
    let p = Paint::auto();
    match action {
        CacheAction::Path => {
            println!("{}", format::display_path(paths.cache_dir()));
        }
        CacheAction::Stats => {
            let stats = cache.stats();
            println!();
            println!(
                "  {}  {}",
                p.fg(paint::MAUVE, icons::DATABASE),
                p.bold("缓存")
            );
            println!();
            row(
                p,
                "目录",
                &p.fg(paint::TEXT, &format::display_path(paths.cache_dir())),
            );
            row(
                p,
                "内容",
                &p.fg(
                    paint::TEXT,
                    &format!(
                        "{} 个文件 · {}",
                        stats.files,
                        format::format_size(stats.bytes)
                    ),
                ),
            );
        }
        CacheAction::Clear => {
            cache
                .clear()
                .map_err(|err| format!("缓存没清掉喵~：{err}"))?;
            println!(
                "  {} {}",
                p.fg(paint::GREEN, icons::CHECK),
                p.fg(paint::GREEN, "缓存清掉啦喵~")
            );
        }
        CacheAction::Prune => {
            let removed = cache
                .prune_prefixes(&[""], STALE_CACHE_SECS)
                .map_err(|err| format!("旧缓存没清掉喵~：{err}"))?;
            println!(
                "  {} {}",
                p.fg(paint::GREEN, icons::CHECK),
                p.fg(
                    paint::GREEN,
                    &format!(
                        "7 天前的旧缓存清掉啦：{} 个文件 · {}喵~",
                        removed.files,
                        format::format_size(removed.bytes)
                    )
                )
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
    let p = Paint::auto();
    let login = if token {
        p.fg(paint::GREEN, "已登录喵~")
    } else {
        p.fg(paint::RED, "未登录喵~")
    };
    let git_value = if git.starts_with("没有找到") {
        p.fg(paint::RED, &git)
    } else {
        p.fg(paint::TEXT, &git)
    };
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, icons::COGS),
        p.bold(&format!("gxt {} 环境自检", env!("CARGO_PKG_VERSION")))
    );
    println!();
    row(p, "git", &git_value);
    row(p, "登录", &login);
    row(p, "主题", &p.fg(paint::TEXT, &config.theme));
    row(p, "代理", &p.fg(paint::TEXT, &config.proxy));
    row(
        p,
        "配置",
        &p.fg(paint::TEXT, &format::display_path(&paths.config_file())),
    );
    row(
        p,
        "缓存",
        &p.fg(
            paint::TEXT,
            &format!(
                "{}（{} 个文件 · {}）",
                format::display_path(paths.cache_dir()),
                stats.files,
                format::format_size(stats.bytes)
            ),
        ),
    );
    Ok(())
}

fn env_token() -> Option<String> {
    ["GITHUB_TOKEN", "GH_TOKEN"]
        .iter()
        .find_map(|key| std::env::var(key).ok())
        .filter(|value| !value.trim().is_empty())
}

fn row(p: Paint, label: &str, value: &str) {
    let pad = " ".repeat(6usize.saturating_sub(format::text_width(label)));
    println!("  {}  {}{}", p.fg(paint::OVERLAY, label), pad, value);
}

fn status_color(label: &str) -> &'static str {
    match label {
        "新增" => paint::GREEN,
        "修改" => paint::YELLOW,
        "删除" => paint::RED,
        "重命名" | "复制" => paint::BLUE,
        "未跟踪" => paint::MAUVE,
        _ => paint::OVERLAY,
    }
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
        set_config_value(&mut config, &paths, "search_forks", "on").unwrap();
        assert!(config.search_forks);
        set_config_value(&mut config, &paths, "clone_dir", "~/code").unwrap();
        assert_eq!(config.clone_dir, "~/code");
        assert!(set_config_value(&mut config, &paths, "clone_dir", "  ").is_err());
        set_config_value(&mut config, &paths, "local_clone_dir", "~/local").unwrap();
        assert_eq!(config.local_clone_dir, "~/local");
        set_config_value(&mut config, &paths, "default_page", "repos").unwrap();
        assert_eq!(config.default_page, "repositories");
        assert!(set_config_value(&mut config, &paths, "default_page", "nope").is_err());
        assert!(set_config_value(&mut config, &paths, "theme", "neon").is_err());
        assert!(set_config_value(&mut config, &paths, "nope", "1").is_err());
        assert_eq!(config_value(&config, "clone_dir").unwrap(), "~/code");
        assert_eq!(config_value(&config, "default_page").unwrap(), "repositories");
    }
}
