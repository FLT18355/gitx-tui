use crate::local_git::git;
use std::path::{Path, PathBuf};

pub fn checkout(root: &Path, branch: &str) -> Result<(), String> {
    git(root, &["switch", branch]).map(|_| ())
}

pub fn add(root: &Path, paths: &[PathBuf]) -> Result<String, String> {
    let mut args = vec!["add".to_string(), "--".to_string()];
    args.extend(paths.iter().map(|path| path.to_string_lossy().into_owned()));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git(root, &refs)?;
    Ok(format!("暂存了 {} 个路径喵~", paths.len()))
}

pub fn commit(
    root: &Path,
    message: Option<&str>,
    all: bool,
    amend: bool,
    allow_empty: bool,
    paths: &[String],
) -> Result<String, String> {
    let mut args = vec!["commit".to_string()];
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
    let output = git(root, &refs)?;
    Ok(if output.trim().is_empty() {
        "提交好啦喵~".to_string()
    } else {
        output.trim().to_string()
    })
}

pub fn pull(root: &Path, rebase: bool) -> Result<String, String> {
    let mut args = vec!["pull"];
    if rebase {
        args.push("--rebase");
    }
    let output = git(root, &args)?;
    Ok(if output.trim().is_empty() {
        "已经是最新的喵~".to_string()
    } else {
        output.trim().to_string()
    })
}

pub fn fetch(root: &Path, prune: bool) -> Result<String, String> {
    let mut args = vec!["fetch"];
    if prune {
        args.push("--prune");
    }
    let output = git(root, &args)?;
    Ok(if output.trim().is_empty() {
        "远端引用已经是最新的喵~".to_string()
    } else {
        output.trim().to_string()
    })
}

pub fn tag_new(root: &Path, name: &str, message: Option<&str>) -> Result<String, String> {
    match message {
        Some(message) => git(root, &["tag", "-a", name, "-m", message])?,
        None => git(root, &["tag", name])?,
    };
    Ok(if message.is_some() {
        format!("建好标签 {name} 喵~")
    } else {
        format!("建好轻量标签 {name} 喵~")
    })
}

pub fn tag_delete(root: &Path, name: &str) -> Result<String, String> {
    git(root, &["tag", "-d", name])?;
    Ok(format!("删掉标签 {name} 喵~"))
}

pub fn tag_push(root: &Path, name: Option<&str>) -> Result<String, String> {
    match name {
        Some(name) => {
            git(root, &["push", "origin", name])?;
            Ok(format!("标签 {name} 推到 origin 啦喵~"))
        }
        None => {
            git(root, &["push", "origin", "--tags"])?;
            Ok("所有标签推到 origin 啦喵~".to_string())
        }
    }
}

fn has_upstream(root: &Path) -> bool {
    git(
        root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .is_ok()
}

pub fn push(root: &Path, branch: &str) -> Result<String, String> {
    if has_upstream(root) {
        git(root, &["push"])?;
    } else {
        git(root, &["push", "-u", "origin", branch])?;
    }
    Ok("推送好啦喵~".to_string())
}
