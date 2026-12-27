//! 包一层 git 命令，出错的时候换成软软的中文提示喵~
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn apply_noninteractive(command: &mut Command) {
    if crate::output::no_input() {
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("GIT_PAGER", "cat")
            .env("GIT_ASKPASS", "true");
    }
}

/// 跑一条 git 并抓输出喵~
pub fn git(args: &[&str]) -> Result<String, String> {
    git_at(None, &[], args)
}

pub fn git_at(
    root: Option<&Path>,
    configs: &[String],
    args: &[&str],
) -> Result<String, String> {
    let mut command = Command::new("git");
    if let Some(root) = root {
        command.arg("-C").arg(root);
    }
    for config in configs {
        command.arg("-c").arg(config);
    }
    command.args(args);
    apply_noninteractive(&mut command);
    let output = command
        .output()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if detail.is_empty() {
            format!("git {} 没有成功喵~", args.join(" "))
        } else {
            detail
        })
    }
}

/// 需要显示进度或者打开编辑器的命令，直接继承终端喵~
pub fn git_status_at(
    root: Option<&Path>,
    configs: &[String],
    args: &[&str],
) -> Result<(), String> {
    let mut command = Command::new("git");
    if let Some(root) = root {
        command.arg("-C").arg(root);
    }
    for config in configs {
        command.arg("-c").arg(config);
    }
    command.args(args);
    apply_noninteractive(&mut command);
    if crate::output::no_input() {
        command.stdin(Stdio::null());
    } else {
        command.stdin(Stdio::inherit());
    }
    let status = command
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(match status.code() {
            Some(code) => format!("git {} 没成功喵~（退出码 {code}）", args.join(" ")),
            None => "git 被信号中断了喵~".to_string(),
        })
    }
}

pub fn repo_root() -> Result<PathBuf, String> {
    let text = git(&["rev-parse", "--show-toplevel"])
        .map_err(|_| "这里不是 git 仓库喵~先 cd 进去或者用 gxc clone 吧喵~".to_string())?;
    let root = text.trim();
    if root.is_empty() {
        Err("找不到仓库根目录喵~".to_string())
    } else {
        Ok(PathBuf::from(root))
    }
}

pub fn current_branch(root: &Path) -> Result<String, String> {
    let branch = git_at(Some(root), &[], &["symbolic-ref", "--short", "HEAD"])
        .or_else(|_| git_at(Some(root), &[], &["rev-parse", "--short", "HEAD"]))?;
    let branch = branch.trim().to_string();
    if branch.is_empty() {
        Err("现在好像不在任何分支上喵~".to_string())
    } else {
        Ok(branch)
    }
}

pub fn has_upstream(root: &Path) -> bool {
    git_at(
        Some(root),
        &[],
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .is_ok()
}

/// 当前分支的远端是不是 GitHub 的 https 地址喵~
pub fn remote_is_github(root: &Path) -> bool {
    let branch = current_branch(root).unwrap_or_default();
    let remote = git_at(
        Some(root),
        &[],
        &["config", "--get", &format!("branch.{branch}.remote")],
    )
    .ok()
    .map(|value| value.trim().to_string())
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| "origin".to_string());
    git_at(Some(root), &[], &["remote", "get-url", &remote])
        .map(|url| url.trim().starts_with("https://github.com/"))
        .unwrap_or(false)
}

pub fn has_conflicts(root: &Path) -> bool {
    git_at(
        Some(root),
        &[],
        &["diff", "--name-only", "--diff-filter=U"],
    )
    .map(|text| !text.trim().is_empty())
    .unwrap_or(false)
}

/// 把 https://github.com/ 开头的地址套上加速前缀喵~
pub fn accelerate(proxy: &str, direct: &str) -> String {
    let proxy = proxy.trim().trim_end_matches('/');
    if proxy.is_empty() {
        direct.to_string()
    } else if direct.starts_with(&format!("{proxy}/")) {
        direct.to_string()
    } else {
        format!("{proxy}/{direct}")
    }
}

/// git -c 的 url 重写配置，给 pull 等 fetch 操作加速用喵~
pub fn url_rewrite_config(proxy: &str) -> Vec<String> {
    let proxy = proxy.trim().trim_end_matches('/');
    if proxy.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "url.{proxy}/https://github.com/.insteadOf=https://github.com/"
        )]
    }
}

/// 支持 owner/repo、GitHub 链接，顺手补全成 https://github.com/owner/repo.git 喵~
pub fn normalize_clone_source(raw: &str) -> Result<(String, String), String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("要告诉人家仓库地址喵~".to_string());
    }
    let (full_name, direct) = if let Some(rest) = raw
        .strip_prefix("https://github.com/")
        .or_else(|| raw.strip_prefix("http://github.com/"))
    {
        let rest = rest.trim_end_matches('/');
        let path = rest.strip_suffix(".git").unwrap_or(rest);
        (path.to_string(), format!("https://github.com/{path}.git"))
    } else if let Some(rest) = raw.strip_prefix("git@github.com:") {
        let rest = rest.trim_end_matches('/');
        let path = rest.strip_suffix(".git").unwrap_or(rest);
        (path.to_string(), format!("https://github.com/{path}.git"))
    } else if raw.starts_with("git@")
        && !raw.starts_with("git@github.com:")
    {
        let name = raw
            .trim_end_matches('/')
            .rsplit(['/', ':'])
            .next()
            .unwrap_or("repo")
            .trim_end_matches(".git")
            .to_string();
        return Ok((name, raw.to_string()));
    } else if raw.contains("://")
        || raw.starts_with('/')
        || raw.starts_with("./")
        || raw.starts_with("../")
        || raw.starts_with("~/")
    {
        let name = raw
            .trim_end_matches('/')
            .rsplit(['/', ':'])
            .next()
            .unwrap_or("repo")
            .trim_end_matches(".git")
            .to_string();
        return Ok((name, raw.to_string()));
    } else {
        let cleaned = raw.trim_end_matches('/');
        let cleaned = cleaned.strip_suffix(".git").unwrap_or(cleaned);
        let parts: Vec<&str> = cleaned.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() != 2 {
            return Err(format!(
                "仓库要写成 owner/repo 或者 GitHub 链接喵~：{raw}"
            ));
        }
        let path = format!("{}/{}", parts[0], parts[1]);
        (path.clone(), format!("https://github.com/{path}.git"))
    };
    let parts: Vec<&str> = full_name.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() != 2 {
        return Err(format!(
            "仓库名看起来不太对喵~要写成 owner/repo 哦：{raw}"
        ));
    }
    Ok((full_name, direct))
}

pub fn display_path(path: &Path) -> String {
    let text = path.display().to_string();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    text
}
