//! git 基础命令小集合喵~ 每个都包一层可爱提示和配色喵~
use crate::git::{display_path, git_at, git_status_at, repo_root, url_rewrite_config};
use crate::output;
use crate::paint::{self, Paint};
use serde_json::json;
use clap::Subcommand;
use std::path::Path;

const CHECK_ICON: &str = "\u{f00c}";
const BRANCH_ICON: &str = "\u{e0a0}";
const COMMIT_ICON: &str = "\u{f417}";
const TAG_ICON: &str = "\u{f02b}";
const REMOTE_ICON: &str = "\u{f0ac}";

fn ok_line(p: Paint, message: &str) {
    println!();
    println!(
        "  {} {}",
        p.fg(paint::GREEN, CHECK_ICON),
        p.fg(paint::GREEN, message)
    );
}

fn hint_line(p: Paint, message: &str) {
    println!(
        "  {} {}",
        p.fg(paint::OVERLAY, "下一步"),
        p.fg(paint::SUBTEXT, message)
    );
}

pub fn init(
    directory: Option<&Path>,
    bare: bool,
    initial_branch: Option<&str>,
) -> Result<(), String> {
    let p = Paint::auto();
    let mut args = vec!["init".to_string()];
    if bare {
        args.push("--bare".to_string());
    }
    if let Some(branch) = initial_branch {
        args.push("-b".to_string());
        args.push(branch.to_string());
    }
    let target = match directory {
        Some(path) => crate::expand_tilde(path),
        None => std::env::current_dir().map_err(|err| format!("找不到当前目录喵~：{err}"))?,
    };
    args.push(target.display().to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git_at(None, &[], &refs)?;
    ok_line(p, &format!("初始化仓库好啦：{}", display_path(&target)));
    if bare {
        hint_line(
            p,
            "裸仓库没有工作区喵~可以 gxc clone <路径> 克隆一份工作副本喵~",
        );
    } else {
        hint_line(
            p,
            "gxc status 看看仓库状态，改完用 gxc commit -m \"说明\" 提交喵~",
        );
    }
    Ok(())
}

pub fn fetch(
    remote: Option<&str>,
    prune: bool,
    all: bool,
    tags: bool,
    depth: Option<u32>,
    force: bool,
    dry_run: bool,
    unshallow: bool,
    no_proxy: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args = vec!["fetch".to_string()];
    if prune {
        args.push("--prune".to_string());
    }
    if all {
        args.push("--all".to_string());
    }
    if tags {
        args.push("--tags".to_string());
    }
    if let Some(depth) = depth {
        args.push("--depth".to_string());
        args.push(depth.to_string());
    }
    if force {
        args.push("--force".to_string());
    }
    if dry_run {
        args.push("--dry-run".to_string());
    }
    if unshallow {
        args.push("--unshallow".to_string());
    }
    if let Some(remote) = remote {
        args.push(remote.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let configs = if no_proxy {
        Vec::new()
    } else {
        url_rewrite_config(&crate::load_proxy())
    };
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, REMOTE_ICON),
        p.bold("gxc fetch")
    );
    println!();
    let result = git_status_at(Some(&root), &configs, &refs);
    if result.is_err() && !configs.is_empty() {
        println!();
        println!(
            "  {} 加速通道没成功，换直连再拉一次喵~",
            p.fg(paint::YELLOW, REMOTE_ICON)
        );
        println!();
        git_status_at(Some(&root), &[], &refs)?;
    } else {
        result?;
    }
    ok_line(p, "远端引用更新好啦喵~");
    Ok(())
}

pub fn merge(
    branch: Option<&str>,
    no_ff: bool,
    squash: bool,
    message: Option<&str>,
    abort: bool,
    continue_: bool,
    no_commit: bool,
    allow_unrelated: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["merge".to_string()];
    if abort {
        args.push("--abort".to_string());
    } else if continue_ {
        args.push("--continue".to_string());
    } else {
        let Some(branch) = branch else {
            return Err("要合并哪个分支呀喵~写个分支名嘛喵~".to_string());
        };
        if no_ff {
            args.push("--no-ff".to_string());
        }
        if squash {
            args.push("--squash".to_string());
        }
        if no_commit {
            args.push("--no-commit".to_string());
        }
        if allow_unrelated {
            args.push("--allow-unrelated-histories".to_string());
        }
        if let Some(message) = message {
            args.push("-m".to_string());
            args.push(message.to_string());
        }
        args.push(branch.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold("gxc merge")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    if abort {
        ok_line(p, "放弃合并啦喵~");
    } else if continue_ {
        ok_line(p, "合并完成啦喵~");
    } else {
        ok_line(p, &format!("把 {} 合进来啦喵~", branch.unwrap_or("分支")));
    }
    Ok(())
}

pub fn rebase(
    upstream: Option<&str>,
    continue_: bool,
    abort: bool,
    skip: bool,
    onto: Option<&str>,
    autostash: bool,
    interactive: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    if interactive && upstream.is_none() && !continue_ && !abort && !skip {
        return Err("交互式变基要写个上游分支喵~".to_string());
    }
    let mut args: Vec<String> = vec!["rebase".to_string()];
    if autostash {
        args.push("--autostash".to_string());
    }
    if interactive {
        args.push("-i".to_string());
    }
    if continue_ {
        args.push("--continue".to_string());
    } else if abort {
        args.push("--abort".to_string());
    } else if skip {
        args.push("--skip".to_string());
    } else {
        if let Some(onto) = onto {
            args.push("--onto".to_string());
            args.push(onto.to_string());
        }
        if let Some(upstream) = upstream {
            args.push(upstream.to_string());
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold("gxc rebase")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    ok_line(p, "变基完成啦喵~");
    Ok(())
}

pub fn tag(
    name: Option<&str>,
    message: Option<&str>,
    delete: bool,
    force: bool,
    list: Option<&str>,
    contains: Option<&str>,
    remote: Option<&str>,
    push: bool,
    push_remote: Option<&str>,
    points_at: Option<&str>,
    merged: Option<&str>,
    limit: Option<usize>,
    sort: &str,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let limit_note = limit
        .map(|count| format!("  · 前 {count} 个"))
        .unwrap_or_default();
    if let Some(remote) = remote {
        let raw = git_at(Some(&root), &[], &["ls-remote", "--tags", "--refs", remote])?;
        let mut rows: Vec<(String, String)> = Vec::new();
        for line in raw.lines() {
            let mut parts = line.split_whitespace();
            let sha = parts.next().unwrap_or("");
            let reference = parts.next().unwrap_or("");
            if let Some(tag_name) = reference.strip_prefix("refs/tags/") {
                rows.push((
                    tag_name.to_string(),
                    sha.chars().take(7).collect::<String>(),
                ));
            }
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some(limit) = limit {
            rows.truncate(limit);
        }
        if output::json_mode() {
            let tags: Vec<serde_json::Value> = rows
                .iter()
                .map(|(name, sha)| json!({ "name": name, "hash": sha }))
                .collect();
            output::success(json!({ "remote": remote, "tags": tags }));
            return Ok(());
        }
        println!();
        println!(
            "  {}  {} 的远端标签{}",
            p.fg(paint::MAUVE, TAG_ICON),
            p.bold(remote),
            p.dim(&limit_note)
        );
        println!();
        if rows.is_empty() {
            println!("  {}", p.dim("远端还没有标签喵~"));
        } else {
            for (tag_name, sha) in &rows {
                println!(
                    "  {}  {}",
                    p.fg(paint::LAVENDER, tag_name),
                    p.fg(paint::YELLOW, sha)
                );
            }
        }
        return Ok(());
    }
    if delete {
        let Some(name) = name else {
            return Err("要删哪个标签呀喵~写个标签名嘛喵~".to_string());
        };
        git_at(Some(&root), &[], &["tag", "-d", name])?;
        if output::json_mode() {
            output::success(json!({ "action": "delete", "tag": name }));
        } else {
            ok_line(p, &format!("删掉标签 {name} 啦喵~"));
        }
        return Ok(());
    }
    if let Some(name) = name {
        let annotated = message.is_some();
        if annotated {
            let mut args: Vec<String> = vec!["tag".to_string()];
            if force {
                args.push("-f".to_string());
            }
            args.push("-a".to_string());
            args.push(name.to_string());
            args.push("-m".to_string());
            args.push(message.unwrap_or("").to_string());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            git_at(Some(&root), &[], &refs)?;
            if !output::json_mode() {
                ok_line(p, &format!("建好带说明的标签 {name} 啦喵~"));
            }
        } else {
            let mut args: Vec<String> = vec!["tag".to_string()];
            if force {
                args.push("-f".to_string());
            }
            args.push(name.to_string());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            git_at(Some(&root), &[], &refs)?;
            if !output::json_mode() {
                ok_line(p, &format!("建好轻量标签 {name} 啦喵~"));
            }
        }
        let mut pushed = false;
        let mut target = String::new();
        if push || push_remote.is_some() {
            target = push_remote.unwrap_or("origin").to_string();
            git_at(Some(&root), &[], &["push", &target, name])?;
            pushed = true;
            if !output::json_mode() {
                ok_line(p, &format!("标签 {name} 推到 {target} 啦喵~"));
            }
        } else if !output::json_mode() {
            hint_line(
                p,
                "想推到远端可以加 --push，或者之后运行 gxc push --tags 喵~",
            );
        }
        if output::json_mode() {
            output::success(json!({
                "action": "create",
                "tag": name,
                "annotated": annotated,
                "pushed": pushed,
                "remote": if pushed { target.as_str() } else { "" },
            }));
        }
        return Ok(());
    }
    let mut args: Vec<String> = vec![
        "tag".to_string(),
        format!("--sort={sort}"),
        "--format=%(refname:short)%00%(creatordate:relative)%00%(subject)".to_string(),
    ];
    if let Some(pattern) = list {
        args.push("-l".to_string());
        args.push(pattern.to_string());
    }
    if let Some(commit) = contains {
        args.push("--contains".to_string());
        args.push(commit.to_string());
    }
    if let Some(commit) = points_at {
        args.push("--points-at".to_string());
        args.push(commit.to_string());
    }
    if let Some(commit) = merged {
        args.push("--merged".to_string());
        args.push(commit.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let raw = git_at(Some(&root), &[], &refs)?;
    if output::json_mode() {
        let mut tags = Vec::new();
        for line in raw.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(limit) = limit
                && tags.len() >= limit
            {
                break;
            }
            let mut fields = line.split('\0');
            let name = fields.next().unwrap_or("");
            let when = fields.next().unwrap_or("");
            let subject = fields.next().unwrap_or("");
            tags.push(json!({
                "name": name,
                "date": when,
                "subject": if subject == name { "" } else { subject },
            }));
        }
        output::success(json!({
            "repository": root.display().to_string(),
            "tags": tags,
        }));
        return Ok(());
    }
    println!();
    println!(
        "  {}  {} 的标签{}",
        p.fg(paint::MAUVE, TAG_ICON),
        p.bold(&display_path(&root)),
        p.dim(&limit_note)
    );
    println!();
    let mut count = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(limit) = limit
            && count >= limit
        {
            break;
        }
        count += 1;
        let mut fields = line.split('\0');
        let name = fields.next().unwrap_or("");
        let when = fields.next().unwrap_or("");
        let subject = fields.next().unwrap_or("");
        let subject = if subject == name {
            String::new()
        } else {
            format!("  {}", p.fg(paint::TEXT, subject))
        };
        println!(
            "  {}  {}{}",
            p.fg(paint::LAVENDER, name),
            p.fg(paint::SUBTEXT, when),
            subject
        );
    }
    if count == 0 {
        println!("  {}", p.dim("还没有标签喵~用 gxc tag <名字> 建一个吧喵~"));
    }
    Ok(())
}

#[derive(Subcommand)]
pub enum StashCmd {
    /// 暂存当前改动喵~
    Push {
        /// 给这次暂存起个名字喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 把未跟踪的文件也一起暂存喵~
        #[arg(short = 'u', long)]
        include_untracked: bool,
        /// 连被忽略的文件也一起暂存喵~
        #[arg(short, long, conflicts_with = "include_untracked")]
        all: bool,
        /// 保留暂存区的改动不动喵~
        #[arg(short = 'k', long)]
        keep_index: bool,
    },
    /// 列出暂存记录喵~
    List {
        /// 按说明搜一下暂存记录喵~
        #[arg(long, value_name = "PATTERN")]
        grep: Option<String>,
    },
    /// 取回最近一次暂存并删掉它喵~
    Pop {
        /// 第几条暂存，默认最近一条喵~
        stash: Option<String>,
        /// 尽量把暂存区也恢复回去喵~
        #[arg(long)]
        index: bool,
    },
    /// 应用一次暂存但保留记录喵~
    Apply {
        /// 第几条暂存，默认最近一条喵~
        stash: Option<String>,
        /// 尽量把暂存区也恢复回去喵~
        #[arg(long)]
        index: bool,
    },
    /// 删掉一条暂存记录喵~
    Drop {
        /// 第几条暂存，默认最近一条喵~
        stash: Option<String>,
    },
    /// 看暂存内容喵~
    Show {
        /// 第几条暂存，默认最近一条喵~
        stash: Option<String>,
        /// 连改动差异一起看喵~
        #[arg(short, long)]
        patch: bool,
        /// 只看改了多少行喵~
        #[arg(long, conflicts_with = "patch")]
        stat: bool,
    },
    /// 清空所有暂存记录喵~
    Clear,
}

pub fn stash(command: Option<StashCmd>) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    match command.unwrap_or(StashCmd::Push {
        message: None,
        include_untracked: false,
        all: false,
        keep_index: false,
    }) {
        StashCmd::Push {
            message,
            include_untracked,
            all,
            keep_index,
        } => {
            let mut args: Vec<String> = vec!["stash".to_string(), "push".to_string()];
            if include_untracked {
                args.push("--include-untracked".to_string());
            }
            if all {
                args.push("--all".to_string());
            }
            if keep_index {
                args.push("--keep-index".to_string());
            }
            if let Some(message) = message {
                args.push("-m".to_string());
                args.push(message);
            }
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            git_at(Some(&root), &[], &refs)?;
            ok_line(p, "改动收进暂存小口袋啦喵~");
            hint_line(p, "gxc stash list 查看小口袋，gxc stash pop 取回来喵~");
        }
        StashCmd::List { grep } => {
            let raw = git_at(Some(&root), &[], &["stash", "list"])?;
            let raw = match grep {
                Some(pattern) => raw
                    .lines()
                    .filter(|line| line.contains(&pattern))
                    .collect::<Vec<_>>()
                    .join("\n"),
                None => raw,
            };
            println!();
            println!("  {} {}", p.fg(paint::MAUVE, TAG_ICON), p.bold("暂存记录"));
            println!();
            if raw.trim().is_empty() {
                println!("  {}", p.dim("还没有暂存记录喵~"));
            } else {
                for line in raw.lines() {
                    if let Some((name, rest)) = line.split_once(':') {
                        println!(
                            "  {}  {}",
                            p.fg(paint::YELLOW, name),
                            p.fg(paint::TEXT, rest.trim())
                        );
                    } else {
                        println!("  {}", p.fg(paint::TEXT, line));
                    }
                }
            }
        }
        StashCmd::Pop { stash, index } => {
            let target = stash.as_deref().unwrap_or("stash@{0}");
            let mut args = vec!["stash", "pop"];
            if index {
                args.push("--index");
            }
            args.push(target);
            git_at(Some(&root), &[], &args)?;
            ok_line(p, "取回暂存改动啦喵~");
        }
        StashCmd::Apply { stash, index } => {
            let target = stash.as_deref().unwrap_or("stash@{0}");
            let mut args = vec!["stash", "apply"];
            if index {
                args.push("--index");
            }
            args.push(target);
            git_at(Some(&root), &[], &args)?;
            ok_line(p, "应用暂存改动啦喵~记录还留着哦喵~");
        }
        StashCmd::Drop { stash } => {
            let target = stash.as_deref().unwrap_or("stash@{0}");
            git_at(Some(&root), &[], &["stash", "drop", target])?;
            ok_line(p, "删掉这条暂存记录啦喵~");
        }
        StashCmd::Show { stash, patch, stat } => {
            let target = stash.as_deref().unwrap_or("stash@{0}");
            let mut args = vec!["stash", "show"];
            if patch {
                args.push("--patch");
            }
            if stat {
                args.push("--stat");
            }
            args.push(target);
            git_status_at(Some(&root), &[], &args)?;
        }
        StashCmd::Clear => {
            git_at(Some(&root), &[], &["stash", "clear"])?;
            ok_line(p, "暂存记录清空啦喵~");
        }
    }
    Ok(())
}

pub fn reset(
    soft: bool,
    mixed: bool,
    hard: bool,
    keep: bool,
    quiet: bool,
    paths: &[String],
    target: Option<&str>,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["reset".to_string()];
    if soft {
        args.push("--soft".to_string());
    } else if mixed {
        args.push("--mixed".to_string());
    } else if hard {
        args.push("--hard".to_string());
    } else if keep {
        args.push("--keep".to_string());
    }
    if quiet {
        args.push("-q".to_string());
    }
    args.push(target.unwrap_or("HEAD").to_string());
    if !paths.is_empty() {
        args.push("--".to_string());
        args.extend(paths.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold("gxc reset")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    ok_line(p, "重置好啦喵~");
    Ok(())
}

pub fn restore(
    paths: &[String],
    staged: bool,
    worktree: bool,
    source: Option<&str>,
    ours: bool,
    theirs: bool,
    merge: bool,
    patch: bool,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("要恢复哪些文件呀喵~写个路径嘛喵~".to_string());
    }
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["restore".to_string()];
    if staged {
        args.push("--staged".to_string());
    }
    if worktree {
        args.push("--worktree".to_string());
    }
    if let Some(source) = source {
        args.push(format!("--source={source}"));
    }
    if ours {
        args.push("--ours".to_string());
    }
    if theirs {
        args.push("--theirs".to_string());
    }
    if merge {
        args.push("--merge".to_string());
    }
    if patch {
        args.push("--patch".to_string());
    }
    args.push("--".to_string());
    args.extend(paths.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git_at(Some(&root), &[], &refs)?;
    ok_line(p, &format!("恢复了 {} 个路径喵~", paths.len()));
    Ok(())
}

#[derive(Subcommand)]
pub enum RemoteCmd {
    /// 添加远端喵~
    Add {
        /// 远端名字喵~
        name: String,
        /// 远端地址喵~
        url: String,
    },
    /// 删除远端喵~
    Remove {
        /// 远端名字喵~
        name: String,
    },
    /// 修改远端地址喵~
    SetUrl {
        /// 远端名字喵~
        name: String,
        /// 新地址喵~
        url: String,
    },
}

pub fn remote(command: Option<RemoteCmd>) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    match command {
        None => {
            let raw = git_at(Some(&root), &[], &["remote", "-v"])?;
            if output::json_mode() {
                let remotes: Vec<serde_json::Value> = raw
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .map(|line| {
                        let mut parts = line.split_whitespace();
                        json!({
                            "name": parts.next().unwrap_or(""),
                            "url": parts.next().unwrap_or(""),
                            "kind": parts.next().unwrap_or("").trim_matches(|ch| ch == '(' || ch == ')'),
                        })
                    })
                    .collect();
                output::success(json!({
                    "repository": root.display().to_string(),
                    "remotes": remotes,
                }));
                return Ok(());
            }
            println!();
            println!(
                "  {}  {} 的远端",
                p.fg(paint::MAUVE, REMOTE_ICON),
                p.bold(&display_path(&root))
            );
            println!();
            if raw.trim().is_empty() {
                println!(
                    "  {}",
                    p.dim("还没有配置远端喵~用 gxc remote add 加一个吧喵~")
                );
                return Ok(());
            }
            for line in raw.lines() {
                let mut parts = line.split_whitespace();
                let name = parts.next().unwrap_or("");
                let url = parts.next().unwrap_or("");
                let kind = parts.next().unwrap_or("");
                println!(
                    "  {}  {}  {}",
                    p.fg(paint::LAVENDER, name),
                    p.fg(paint::TEXT, url),
                    p.dim(&format!(
                        "({})",
                        kind.trim_matches(|ch| ch == '(' || ch == ')')
                    ))
                );
            }
        }
        Some(RemoteCmd::Add { name, url }) => {
            git_at(Some(&root), &[], &["remote", "add", &name, &url])?;
            if output::json_mode() {
                output::success(json!({ "action": "add", "name": name, "url": url }));
            } else {
                ok_line(p, &format!("添加远端 {name} 啦喵~"));
            }
        }
        Some(RemoteCmd::Remove { name }) => {
            git_at(Some(&root), &[], &["remote", "remove", &name])?;
            if output::json_mode() {
                output::success(json!({ "action": "remove", "name": name }));
            } else {
                ok_line(p, &format!("删掉远端 {name} 啦喵~"));
            }
        }
        Some(RemoteCmd::SetUrl { name, url }) => {
            git_at(Some(&root), &[], &["remote", "set-url", &name, &url])?;
            if output::json_mode() {
                output::success(json!({ "action": "set-url", "name": name, "url": url }));
            } else {
                ok_line(p, &format!("把远端 {name} 的地址换好啦喵~"));
            }
        }
    }
    Ok(())
}

pub fn show(
    object: Option<&str>,
    stat: bool,
    name_only: bool,
    name_status: bool,
    no_patch: bool,
    summary: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let mut args: Vec<String> = vec!["show".to_string()];
    if stat {
        args.push("--stat".to_string());
    }
    if name_only {
        args.push("--name-only".to_string());
    }
    if name_status {
        args.push("--name-status".to_string());
    }
    if no_patch {
        args.push("--no-patch".to_string());
    }
    if summary {
        args.push("--summary".to_string());
    }
    let object = object.unwrap_or("HEAD").to_string();
    args.push(object.clone());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if output::json_mode() {
        let raw = git_at(Some(&root), &[], &refs)?;
        output::success(json!({
            "repository": root.display().to_string(),
            "object": object,
            "text": raw,
        }));
        return Ok(());
    }
    git_status_at(Some(&root), &[], &refs)
}

pub fn revert(
    commit: Option<&str>,
    no_edit: bool,
    no_commit: bool,
    mainline: Option<u32>,
    continue_: bool,
    abort: bool,
    skip: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["revert".to_string()];
    if continue_ {
        args.push("--continue".to_string());
    } else if abort {
        args.push("--abort".to_string());
    } else if skip {
        args.push("--skip".to_string());
    } else {
        let Some(commit) = commit else {
            return Err("要撤销哪个提交呀喵~写个提交号嘛喵~".to_string());
        };
        if no_edit {
            args.push("--no-edit".to_string());
        }
        if no_commit {
            args.push("--no-commit".to_string());
        }
        if let Some(mainline) = mainline {
            args.push("-m".to_string());
            args.push(mainline.to_string());
        }
        args.push(commit.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold("gxc revert")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    ok_line(p, "撤销提交完成啦喵~");
    Ok(())
}

pub fn cherry_pick(
    commits: &[String],
    no_commit: bool,
    continue_: bool,
    abort: bool,
    skip: bool,
    edit: bool,
    signoff: bool,
    mainline: Option<u32>,
) -> Result<(), String> {
    if commits.is_empty() && !continue_ && !abort && !skip {
        return Err("要摘哪个提交呀喵~写个提交号嘛喵~".to_string());
    }
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["cherry-pick".to_string()];
    if no_commit {
        args.push("--no-commit".to_string());
    }
    if edit {
        args.push("--edit".to_string());
    }
    if signoff {
        args.push("--signoff".to_string());
    }
    if let Some(mainline) = mainline {
        args.push("-m".to_string());
        args.push(mainline.to_string());
    }
    if continue_ {
        args.push("--continue".to_string());
    } else if abort {
        args.push("--abort".to_string());
    } else if skip {
        args.push("--skip".to_string());
    } else {
        args.extend(commits.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold("gxc cherry-pick")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    ok_line(p, "摘樱桃完成啦喵~");
    Ok(())
}

pub fn remove(
    paths: &[String],
    cached: bool,
    force: bool,
    recursive: bool,
    ignore_unmatch: bool,
    dry_run: bool,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("要删哪些文件呀喵~写个路径嘛喵~".to_string());
    }
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["rm".to_string()];
    if cached {
        args.push("--cached".to_string());
    }
    if force {
        args.push("-f".to_string());
    }
    if recursive {
        args.push("-r".to_string());
    }
    if ignore_unmatch {
        args.push("--ignore-unmatch".to_string());
    }
    if dry_run {
        args.push("--dry-run".to_string());
    }
    args.push("--".to_string());
    args.extend(paths.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = git_at(Some(&root), &[], &refs)?;
    if dry_run {
        if !out.trim().is_empty() {
            println!("{}", out);
        }
        ok_line(p, &format!("演习删掉 {} 个路径喵~", paths.len()));
    } else {
        ok_line(p, &format!("删掉 {} 个路径啦喵~", paths.len()));
    }
    Ok(())
}

pub fn mv(source: &str, destination: &str, force: bool, dry_run: bool) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<&str> = vec!["mv"];
    if force {
        args.push("-f");
    }
    if dry_run {
        args.push("-n");
    }
    args.push("--");
    args.push(source);
    args.push(destination);
    let out = git_at(Some(&root), &[], &args)?;
    if dry_run && !out.trim().is_empty() {
        println!("{}", out);
    }
    if dry_run {
        ok_line(p, &format!("演习把 {source} 挪到 {destination} 喵~"));
    } else {
        ok_line(p, &format!("把 {source} 挪到 {destination} 啦喵~"));
    }
    Ok(())
}
