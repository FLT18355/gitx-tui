mod git;
mod paint;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use git::{
    accelerate, current_branch, display_path, git_at, git_status_at, has_conflicts,
    has_upstream, normalize_clone_source, repo_root, url_rewrite_config,
};
use paint::Paint;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const CLI_VERSION: &str = "v0.1.0.cli-beta.1";
const REPO_ICON: &str = "\u{f02a6}";
const BRANCH_ICON: &str = "\u{e0a0}";
const COMMIT_ICON: &str = "\u{f417}";
const CHECK_ICON: &str = "\u{f00c}";
const CROSS_ICON: &str = "\u{f00d}";

const DEFAULT_PROXY: &str = "https://v4.gh-proxy.org";

const HELP_TEMPLATE: &str = "\
{name} {version}  {about}

{usage-heading} {usage}

{all-args}{after-help}";

const AFTER_HELP: &str = "\
示例喵~:
  gxc clone ratatui/ratatui
  gxc commit -m \"feat: 加点新东西喵~\"
  gxc push
  gxc pull --rebase
  gxc status
  gxc log -n 5
  gxc branch
  gxc switch main
  gxc diff --staged

加速说明喵~:
  clone 会先走 ~/.config/gitx-tui/config.toml 里的 proxy 镜像，失败自动回退直连
  pull 的 fetch 也会顺手加速，--no-proxy 可以全程直连哦喵~"
;

#[derive(Parser)]
#[command(
    version = CLI_VERSION,
    propagate_version = true,
    disable_help_subcommand = true,
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Cli {
    /// 不走近路，直接连 GitHub 喵~
    #[arg(long, global = true)]
    no_proxy: bool,

    /// 显示帮助喵~
    #[arg(short = 'h', long = "help", global = true, action = clap::ArgAction::Help)]
    help: Option<bool>,

    /// 显示版本喵~
    #[arg(
        short = 'V',
        long = "version",
        global = true,
        action = clap::ArgAction::Version
    )]
    version: Option<bool>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 克隆仓库，默认走加速镜像喵~
    Clone {
        /// 仓库地址或 owner/repo 喵~
        repository: String,
        /// 克隆到哪个目录喵~（默认当前目录下的仓库名）
        directory: Option<PathBuf>,
    },
    /// 把改动放进暂存区喵~
    Add {
        /// 要暂存的路径，默认当前目录喵~
        paths: Vec<String>,
    },
    /// 把暂存的改动提交喵~
    Commit {
        /// 提交说明喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 自动把已跟踪文件的改动也暂存喵~
        #[arg(short, long)]
        all: bool,
        /// 修改上一次提交喵~
        #[arg(long)]
        amend: bool,
        /// 允许空提交喵~
        #[arg(long)]
        allow_empty: bool,
        /// 不自动暂存改动，只提交暂存区喵~
        #[arg(long)]
        no_add: bool,
        /// 只自动暂存并提交这些路径喵~
        paths: Vec<String>,
    },
    /// 把当前分支推到远端喵~
    Push {
        /// 远端名字，默认自动判断喵~
        remote: Option<String>,
        /// 分支名字，默认当前分支喵~
        branch: Option<String>,
        /// 顺便设置上游分支喵~
        #[arg(short = 'u', long)]
        set_upstream: bool,
    },
    /// 拉取远端更新喵~
    Pull {
        /// 用 rebase 方式拉取喵~
        #[arg(long)]
        rebase: bool,
    },
    /// 看本地仓库状态喵~
    Status {
        /// 用紧凑格式显示喵~
        #[arg(short, long)]
        short: bool,
    },
    /// 看最近提交喵~
    Log {
        /// 显示几条提交喵~
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
    },
    /// 看本地分支、新建分支或删除分支喵~
    Branch {
        /// 分支名字，不写就列出分支喵~
        name: Option<String>,
        /// 删除这个分支喵~
        #[arg(short, long)]
        delete: bool,
        /// 顺便列出远端分支喵~
        #[arg(short, long)]
        all: bool,
    },
    /// 切换分支喵~
    Switch {
        /// 要切过去的分支名喵~
        branch: String,
        /// 分支不存在就新建再切过去喵~
        #[arg(short, long)]
        create: bool,
    },
    /// 看改动差异喵~
    Diff {
        /// 只看已经暂存的改动喵~
        #[arg(long)]
        staged: bool,
        /// 只看这些路径的改动喵~
        paths: Vec<String>,
    },
    /// 显示帮助喵~
    Help {
        /// 想看哪个子命令的帮助喵~
        command: Option<String>,
    },
}

fn clap_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::BrightMagenta.on_default().effects(Effects::BOLD))
        .usage(AnsiColor::BrightMagenta.on_default().effects(Effects::BOLD))
        .literal(AnsiColor::BrightCyan.on_default().effects(Effects::BOLD))
        .placeholder(AnsiColor::Magenta.on_default())
        .error(AnsiColor::BrightRed.on_default().effects(Effects::BOLD))
        .valid(AnsiColor::BrightGreen.on_default())
        .invalid(AnsiColor::BrightYellow.on_default())
}

fn styled_command() -> clap::Command {
    Cli::command()
        .version(CLI_VERSION)
        .styles(clap_styles())
        .help_template(HELP_TEMPLATE)
        .after_help(AFTER_HELP)
        .about(
            "带加速的 git 小帮手喵~ clone / add / commit / push / pull / status / log / branch / switch / diff",
        )
}

fn main() -> ExitCode {
    let mut command = styled_command();
    let matches = command.clone().get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => error.format(&mut command).exit(),
    };
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let p = Paint::auto();
            eprintln!(
                "\n  {} {}",
                p.fg(paint::RED, CROSS_ICON),
                p.fg(paint::RED, &error)
            );
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let no_proxy = cli.no_proxy;
    match cli.command {
        Commands::Clone {
            repository,
            directory,
        } => clone_repo(&repository, directory.as_deref(), no_proxy),
        Commands::Add { paths } => add_paths(&paths),
        Commands::Commit {
            message,
            all,
            amend,
            allow_empty,
            no_add,
            paths,
        } => commit_changes(
            message.as_deref(),
            all,
            amend,
            allow_empty,
            no_add,
            &paths,
        ),
        Commands::Push {
            remote,
            branch,
            set_upstream,
        } => push_branch(remote.as_deref(), branch.as_deref(), set_upstream),
        Commands::Pull { rebase } => pull_changes(rebase, no_proxy),
        Commands::Status { short } => show_status(short),
        Commands::Log { limit } => show_log(limit),
        Commands::Branch { name, delete, all } => branch_cmd(name.as_deref(), delete, all),
        Commands::Switch { branch, create } => switch_branch(&branch, create),
        Commands::Diff { staged, paths } => show_diff(staged, &paths),
        Commands::Help { command } => show_help(command.as_deref()),
    }
}

fn show_help(topic: Option<&str>) -> Result<(), String> {
    let mut command = styled_command();
    match topic {
        Some(name) => match command.find_subcommand_mut(name) {
            Some(sub) => {
                sub.print_long_help()
                    .map_err(|err| format!("帮助打印不出来喵~：{err}"))?;
            }
            None => {
                return Err(format!(
                    "没有 {name} 这个命令喵~可用：clone / add / commit / push / pull / status / log / branch / switch / diff"
                ));
            }
        },
        None => {
            command
                .print_long_help()
                .map_err(|err| format!("帮助打印不出来喵~：{err}"))?;
        }
    }
    println!();
    Ok(())
}

fn load_proxy() -> String {
    if let Ok(value) = std::env::var("GXC_PROXY")
        && !value.trim().is_empty()
    {
        return value.trim().to_string();
    }
    let Some(home) = std::env::var_os("HOME") else {
        return DEFAULT_PROXY.to_string();
    };
    let path = PathBuf::from(home)
        .join(".config")
        .join("gitx-tui")
        .join("config.toml");
    let Ok(text) = std::fs::read_to_string(path) else {
        return DEFAULT_PROXY.to_string();
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("proxy")
            && let Some((_, value)) = rest.split_once('=')
        {
            let value = value.trim().trim_matches('"').trim_matches('\'');
            return value.to_string();
        }
    }
    DEFAULT_PROXY.to_string()
}

fn expand_tilde(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if text == "~"
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home);
    }
    if let Some(rest) = text.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    path.to_path_buf()
}

fn clone_repo(raw: &str, directory: Option<&Path>, no_proxy: bool) -> Result<(), String> {
    let (full_name, direct) = normalize_clone_source(raw)?;
    let name = full_name.rsplit('/').next().unwrap_or("repo").to_string();
    let target = match directory {
        Some(path) => expand_tilde(path),
        None => std::env::current_dir()
            .map_err(|err| format!("找不到当前目录喵~：{err}"))?
            .join(&name),
    };
    if target.exists() {
        if !target.is_dir() {
            return Err(format!("{} 已经有个文件占着啦喵~", display_path(&target)));
        }
        let not_empty = std::fs::read_dir(&target)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if not_empty {
            return Err(format!("{} 不是空目录喵~换个地方吧喵~", display_path(&target)));
        }
    }
    let proxy = load_proxy();
    let can_proxy = !no_proxy && !proxy.trim().is_empty() && direct.starts_with("https://github.com/");
    let accelerated = accelerate(&proxy, &direct);
    let use_proxy = can_proxy && accelerated != direct;
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, REPO_ICON),
        p.bold("gxc clone")
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "仓库"),
        p.fg(paint::TEXT, &full_name)
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "来源"),
        p.fg(
            paint::GREEN,
            if use_proxy {
                "加速镜像"
            } else {
                "直连 GitHub"
            }
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "位置"),
        p.fg(paint::SUBTEXT, &display_path(&target))
    );
    println!();

    let existed_empty = target.exists();
    let mut used_proxy = false;
    let mut result = if use_proxy {
        used_proxy = true;
        clone_command(&accelerated, &target)
    } else {
        clone_command(&direct, &target)
    };
    if result.is_err() && use_proxy {
        cleanup_failed_clone(&target, existed_empty);
        println!();
        println!(
            "  {} 加速镜像没拉下来，换直连再试一次喵~",
            p.fg(paint::YELLOW, BRANCH_ICON)
        );
        used_proxy = false;
        result = clone_command(&direct, &target);
    }
    result?;
    if used_proxy {
        let _ = git_at(
            Some(&target),
            &[],
            &["remote", "set-url", "origin", &direct],
        );
    }
    println!();
    println!(
        "  {} 克隆完成喵~",
        p.fg(paint::GREEN, CHECK_ICON)
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "位置"),
        p.fg(paint::TEXT, &display_path(&target))
    );
    Ok(())
}

fn clone_command(url: &str, target: &Path) -> Result<(), String> {
    let status = std::process::Command::new("git")
        .args(["clone", "--progress", "--"])
        .arg(url)
        .arg(target)
        .status()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(match status.code() {
            Some(code) => format!("git clone 没成功喵~（退出码 {code}）"),
            None => "git clone 被信号中断了喵~".to_string(),
        })
    }
}

fn cleanup_failed_clone(target: &Path, existed_empty: bool) {
    if target.exists() {
        let _ = std::fs::remove_dir_all(target);
    }
    if existed_empty {
        let _ = std::fs::create_dir_all(target);
    }
}

fn add_paths(paths: &[String]) -> Result<(), String> {
    let root = repo_root()?;
    let targets: Vec<String> = if paths.is_empty() {
        vec![".".to_string()]
    } else {
        paths.to_vec()
    };
    let mut args: Vec<String> = vec!["add".to_string(), "--".to_string()];
    args.extend(targets);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git_at(Some(&root), &[], &refs)?;
    let staged = git_at(
        Some(&root),
        &[],
        &["diff", "--cached", "--name-status"],
    )
    .unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, REPO_ICON),
        p.bold("gxc add")
    );
    println!();
    let mut count = 0usize;
    for line in staged.lines() {
        if line.trim().is_empty() {
            continue;
        }
        count += 1;
        let mut parts = line.splitn(2, '\t');
        let code = parts.next().unwrap_or("M").chars().next().unwrap_or('M');
        let path = parts.next().unwrap_or("").trim();
        let color = status_color(code);
        println!(
            "  {}  {}",
            p.fg(color, &format!("{code}")),
            p.fg(paint::TEXT, path)
        );
    }
    if count == 0 {
        println!("  {}", p.dim("没有新暂存的改动喵~"));
    } else {
        println!();
        println!(
            "  {} 暂存了 {} 个文件喵~",
            p.fg(paint::GREEN, CHECK_ICON),
            count
        );
    }
    Ok(())
}

fn commit_changes(
    message: Option<&str>,
    all: bool,
    amend: bool,
    allow_empty: bool,
    no_add: bool,
    paths: &[String],
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    if !no_add {
        // 不用先 add 啦喵~ 提交前自动把所有改动放进暂存区喵~
        let mut add_args: Vec<String> = vec!["add".to_string(), "-A".to_string(), "--".to_string()];
        if paths.is_empty() {
            add_args.push(".".to_string());
        } else {
            add_args.extend(paths.iter().cloned());
        }
        let add_refs: Vec<&str> = add_args.iter().map(String::as_str).collect();
        git_at(Some(&root), &[], &add_refs)?;
        println!();
        println!(
            "  {} 已经自动把改动都暂存好啦喵~",
            p.fg(paint::GREEN, CHECK_ICON)
        );
    }
    let mut args: Vec<String> = vec!["commit".to_string()];
    if let Some(message) = message {
        args.push("-m".to_string());
        args.push(message.to_string());
    } else if amend {
        args.push("--no-edit".to_string());
    }
    if all {
        args.push("-a".to_string());
    }
    if amend {
        args.push("--amend".to_string());
    }
    if allow_empty {
        args.push("--allow-empty".to_string());
    }
    if !paths.is_empty() {
        args.push("--".to_string());
        args.extend(paths.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if no_add {
        println!();
    }
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold("gxc commit")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    println!();
    println!("  {} 提交好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    Ok(())
}

fn push_branch(
    remote: Option<&str>,
    branch: Option<&str>,
    set_upstream: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let current = current_branch(&root)?;
    let mut args: Vec<String> = vec!["push".to_string()];
    let mut display_remote = "origin".to_string();
    let mut display_branch = current.clone();
    match (remote, branch) {
        (Some(remote), Some(branch)) => {
            if set_upstream {
                args.push("-u".to_string());
            }
            args.push(remote.to_string());
            args.push(branch.to_string());
            display_remote = remote.to_string();
            display_branch = branch.to_string();
        }
        (Some(remote), None) => {
            args.push(remote.to_string());
            args.push(current.clone());
            display_remote = remote.to_string();
        }
        (None, Some(branch)) => {
            args.push("origin".to_string());
            args.push(branch.to_string());
            display_branch = branch.to_string();
        }
        (None, None) => {
            if has_upstream(&root) {
                args.push("origin".to_string());
                args.push(current.clone());
                let upstream = git_at(
                    Some(&root),
                    &[],
                    &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
                )
                .unwrap_or_default();
                if let Some((remote, branch)) = upstream.trim().split_once('/') {
                    display_remote = remote.to_string();
                    display_branch = branch.to_string();
                }
            } else {
                args.push("-u".to_string());
                args.push("origin".to_string());
                args.push(current.clone());
            }
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let p = Paint::auto();
    println!();
    println!("  {} {}", p.fg(paint::MAUVE, BRANCH_ICON), p.bold("gxc push"));
    println!(
        "  {}  {} {} {}",
        p.fg(paint::OVERLAY, "目标"),
        p.fg(paint::LAVENDER, &display_branch),
        p.dim("->"),
        p.fg(paint::LAVENDER, &display_remote)
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    println!();
    println!("  {} 推送好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    Ok(())
}

fn pull_changes(rebase: bool, no_proxy: bool) -> Result<(), String> {
    let root = repo_root()?;
    let proxy = load_proxy();
    let configs = if no_proxy {
        Vec::new()
    } else {
        url_rewrite_config(&proxy)
    };
    let mut args: Vec<String> = vec!["pull".to_string()];
    if rebase {
        args.push("--rebase".to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let p = Paint::auto();
    println!();
    println!("  {} {}", p.fg(paint::MAUVE, BRANCH_ICON), p.bold("gxc pull"));
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "加速"),
        p.fg(
            paint::GREEN,
            if configs.is_empty() {
                "直连"
            } else {
                "走加速镜像"
            }
        )
    );
    println!();
    let accelerated = git_status_at(Some(&root), &configs, &refs);
    if accelerated.is_err() && !configs.is_empty() && !has_conflicts(&root) {
        println!();
        println!(
            "  {} 加速通道没成功，换直连再拉一次喵~",
            p.fg(paint::YELLOW, BRANCH_ICON)
        );
        println!();
        git_status_at(Some(&root), &[], &refs)?;
    } else {
        accelerated?;
    }
    println!();
    println!("  {} 拉取好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    Ok(())
}

#[derive(Clone)]
struct StatusEntry {
    index: char,
    worktree: char,
    path: String,
}

fn parse_status(raw: &str) -> (String, String, Option<u64>, Option<u64>, Vec<StatusEntry>) {
    let mut branch = String::new();
    let mut tracking = String::new();
    let mut ahead = None;
    let mut behind = None;
    let mut entries = Vec::new();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let (left, extra) = match rest.split_once(" [") {
                Some((left, extra)) => (left, Some(extra.trim_end_matches(']'))),
                None => (rest, None),
            };
            if let Some((_, after)) = left.split_once("...") {
                branch = left.split_once("...").map(|(a, _)| a.to_string()).unwrap_or_default();
                if branch == "HEAD" {
                    branch = "游离 HEAD".to_string();
                }
                tracking = left
                    .split_once("...")
                    .map(|(_, b)| b.to_string())
                    .unwrap_or_default();
                let _ = after;
            } else if let Some(name) = left.strip_prefix("No commits yet on ") {
                branch = name.to_string();
            } else {
                branch = left.to_string();
            }
            if let Some(extra) = extra {
                for part in extra.split(',') {
                    let part = part.trim();
                    if let Some(value) = part.strip_prefix("ahead ") {
                        ahead = value.trim().parse().ok();
                    } else if let Some(value) = part.strip_prefix("behind ") {
                        behind = value.trim().parse().ok();
                    }
                }
            }
            continue;
        }
        let mut chars = line.chars();
        let index = chars.next().unwrap_or(' ');
        let worktree = chars.next().unwrap_or(' ');
        let path = line.chars().skip(3).collect::<String>();
        if path.is_empty() {
            continue;
        }
        entries.push(StatusEntry {
            index,
            worktree,
            path,
        });
    }
    (branch, tracking, ahead, behind, entries)
}

fn status_color(code: char) -> &'static str {
    match code {
        'A' => paint::GREEN,
        'M' | 'T' => paint::YELLOW,
        'D' => paint::RED,
        'R' | 'C' => paint::BLUE,
        'U' => paint::PEACH,
        '?' => paint::MAUVE,
        _ => paint::OVERLAY,
    }
}

fn show_status(short: bool) -> Result<(), String> {
    let root = repo_root()?;
    let raw = git_at(Some(&root), &[], &["status", "--porcelain=v1", "-b"])?;
    let (branch, tracking, ahead, behind, entries) = parse_status(&raw);
    let p = Paint::auto();
    if short {
        for entry in &entries {
            let label = if entry.index == '?' && entry.worktree == '?' {
                "??".to_string()
            } else {
                format!("{}{}", entry.index, entry.worktree)
            };
            let color = if entry.index == '?' {
                paint::MAUVE
            } else if entry.index != ' ' && entry.index != '?' {
                status_color(entry.index)
            } else {
                status_color(entry.worktree)
            };
            println!(
                "{} {}",
                p.fg(color, &label),
                p.fg(paint::TEXT, &entry.path)
            );
        }
        return Ok(());
    }
    println!();
    println!(
        "  {}  {}  {} {}",
        p.fg(paint::MAUVE, REPO_ICON),
        p.bold(&display_path(&root)),
        p.fg(paint::LAVENDER, BRANCH_ICON),
        p.fg(paint::LAVENDER, if branch.is_empty() { "HEAD" } else { &branch })
    );
    let mut track = Vec::new();
    if !tracking.is_empty() {
        track.push(p.fg(paint::SUBTEXT, &format!("-> {tracking}")));
    }
    if let Some(ahead) = ahead {
        track.push(p.fg(paint::GREEN, &format!("↑{ahead}")));
    }
    if let Some(behind) = behind {
        track.push(p.fg(paint::YELLOW, &format!("↓{behind}")));
    }
    if track.is_empty() && !tracking.is_empty() {
        track.push(p.fg(paint::GREEN, "同步"));
    }
    if !track.is_empty() {
        println!("     {}", track.join(" · "));
    }
    if entries.is_empty() {
        println!();
        println!(
            "  {} 工作区干干净净喵~",
            p.fg(paint::GREEN, CHECK_ICON)
        );
        return Ok(());
    }
    let staged: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.index != ' ' && entry.index != '?')
        .collect();
    let unstaged: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.worktree != ' ' && entry.worktree != '?' && entry.index != '?')
        .collect();
    let untracked: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.index == '?' && entry.worktree == '?')
        .collect();
    let section = |title: &str, color: &str| {
        println!();
        println!("  {}", p.fg(color, title));
    };
    if !staged.is_empty() {
        section("已暂存", paint::GREEN);
        for entry in staged {
            println!(
                "    {}  {}",
                p.fg(status_color(entry.index), &entry.index.to_string()),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    if !unstaged.is_empty() {
        section("未暂存", paint::YELLOW);
        for entry in unstaged {
            println!(
                "    {}  {}",
                p.fg(status_color(entry.worktree), &entry.worktree.to_string()),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    if !untracked.is_empty() {
        section("未跟踪", paint::MAUVE);
        for entry in untracked {
            println!(
                "    {}  {}",
                p.fg(paint::MAUVE, "??"),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    Ok(())
}

fn show_log(limit: usize) -> Result<(), String> {
    let root = repo_root()?;
    let limit = limit.max(1);
    let limit_text = limit.to_string();
    let raw = match git_at(
        Some(&root),
        &[],
        &[
            "log",
            "-n",
            &limit_text,
            "--date=relative",
            "--pretty=format:%h%x1f%an%x1f%ar%x1f%s",
        ],
    ) {
        Ok(raw) => raw,
        Err(error)
            if error.contains("does not have any commits")
                || error.contains("unknown revision")
                || error.contains("your current branch")
                || error.contains("bad default revision") =>
        {
            let p = Paint::auto();
            println!();
            println!("  {}", p.dim("还没有任何提交喵~"));
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let branch = current_branch(&root).unwrap_or_else(|_| "HEAD".to_string());
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold(&display_path(&root)),
        p.fg(paint::LAVENDER, BRANCH_ICON),
        p.fg(paint::LAVENDER, &branch)
    );
    println!();
    let mut count = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\u{1f}');
        let hash = fields.next().unwrap_or("");
        let author = fields.next().unwrap_or("");
        let when = fields.next().unwrap_or("");
        let subject = fields.next().unwrap_or("");
        count += 1;
        println!(
            "  {}  {}  {}",
            p.fg(paint::YELLOW, hash),
            p.fg(paint::TEXT, subject),
            p.dim(&format!("{author} · {when}"))
        );
    }
    if count == 0 {
        println!("  {}", p.dim("还没有任何提交喵~"));
    }
    Ok(())
}

fn branch_cmd(name: Option<&str>, delete: bool, all: bool) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    if delete {
        let Some(name) = name else {
            return Err("要删哪个分支呀喵~写个分支名嘛喵~".to_string());
        };
        git_at(Some(&root), &[], &["branch", "-d", name])?;
        println!();
        println!(
            "  {} 删掉分支 {} 啦喵~",
            p.fg(paint::GREEN, CHECK_ICON),
            p.fg(paint::LAVENDER, name)
        );
        return Ok(());
    }
    if let Some(name) = name {
        git_at(Some(&root), &[], &["branch", name])?;
        println!();
        println!(
            "  {} 新建分支 {} 啦喵~用 gxc switch {} 切过去哦喵~",
            p.fg(paint::GREEN, CHECK_ICON),
            p.fg(paint::LAVENDER, name),
            name
        );
        return Ok(());
    }
    let mut args = vec![
        "branch",
        "--format=%(HEAD)%x1f%(refname:short)%x1f%(upstream:short)%x1f%(objectname:short)",
    ];
    if all {
        args.insert(1, "--all");
    }
    let raw = git_at(Some(&root), &[], &args)?;
    println!();
    println!(
        "  {}  {} 的分支",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold(&display_path(&root))
    );
    println!();
    let mut count = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\u{1f}');
        let head = fields.next().unwrap_or("");
        let name = fields.next().unwrap_or("");
        let upstream = fields.next().unwrap_or("");
        let hash = fields.next().unwrap_or("");
        let current = head.trim() == "*";
        count += 1;
        let mark = if current {
            p.fg(paint::GREEN, "*")
        } else {
            p.dim(" ")
        };
        let mut detail = vec![p.fg(paint::YELLOW, hash)];
        if !upstream.is_empty() {
            detail.push(p.fg(paint::SUBTEXT, &format!("-> {upstream}")));
        }
        println!(
            "  {} {}  {}",
            mark,
            p.fg(
                if current { paint::LAVENDER } else { paint::TEXT },
                name
            ),
            p.dim(&detail.join(" "))
        );
    }
    if count == 0 {
        println!("  {}", p.dim("还没有分支喵~"));
    }
    Ok(())
}

fn switch_branch(branch: &str, create: bool) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let args: Vec<&str> = if create {
        vec!["switch", "-c", branch]
    } else {
        vec!["switch", branch]
    };
    git_at(Some(&root), &[], &args)?;
    println!();
    println!(
        "  {} 切到 {} 分支啦喵~",
        p.fg(paint::GREEN, CHECK_ICON),
        p.fg(paint::LAVENDER, branch)
    );
    Ok(())
}

fn show_diff(staged: bool, paths: &[String]) -> Result<(), String> {
    let root = repo_root()?;
    let mut args: Vec<String> = vec!["diff".to_string()];
    if staged {
        args.push("--staged".to_string());
    }
    if !paths.is_empty() {
        args.push("--".to_string());
        args.extend(paths.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git_status_at(Some(&root), &[], &refs)
}
