//! gxc 环境自检小助手喵~ 检查 git、gh、配置和当前仓库，给出小提示喵~
use crate::config::{self, RuntimeConfig};
use crate::output;
use crate::paint::{self, Paint};
use serde_json::json;
use std::process::Command;

const CHECK_ICON: &str = "\u{f00c}";
const CROSS_ICON: &str = "\u{f00d}";
const WARN_ICON: &str = "\u{f071}";
const STETH_ICON: &str = "\u{f0f1}";

fn row(p: Paint, label: &str, value: &str) {
    println!("  {}  {}", p.fg(paint::OVERLAY, label), value);
}

fn command_text(args: &[&str]) -> Result<String, String> {
    let output = Command::new(args[0])
        .args(&args[1..])
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if detail.is_empty() {
            format!("{} 返回失败状态喵~", args.join(" "))
        } else {
            detail
        })
    }
}

pub fn run() -> Result<(), String> {
    if crate::output::json_mode() {
        let git = command_text(&["git", "--version"]).ok();
        let gh = command_text(&["gh", "--version"])
            .ok()
            .and_then(|version| version.lines().next().map(str::to_string));
        let gh_login = gh
            .as_ref()
            .is_some_and(|_| command_text(&["gh", "auth", "status"]).is_ok());
        let path = config::config_path();
        let config_error = config::validate_config().err();
        let cfg = RuntimeConfig::load();
        let repository = command_text(&["git", "rev-parse", "--show-toplevel"])
            .ok()
            .map(|root| {
                let branch = command_text(&["git", "branch", "--show-current"])
                    .ok()
                    .filter(|branch| !branch.is_empty())
                    .unwrap_or_else(|| "HEAD".to_string());
                json!({ "root": root, "branch": branch })
            });
        output::success(json!({
            "version": crate::CLI_VERSION,
            "git": { "available": git.is_some(), "version": git },
            "gh": { "available": gh.is_some(), "version": gh, "logged_in": gh_login },
            "config": {
                "path": config::display_path(&path),
                "valid": config_error.is_none(),
                "error": config_error,
            },
            "runtime": {
                "proxy": cfg.proxy,
                "download_dir": cfg.download_dir,
                "clone_dir": cfg.clone_dir,
                "no_proxy": cfg.no_proxy,
                "resume": cfg.resume,
            },
            "repository": repository,
        }));
        return Ok(());
    }
    let p = Paint::auto();
    let mut warnings: Vec<String> = Vec::new();

    println!();
    println!(
        "  {}  {}  {}",
        p.fg(paint::MAUVE, STETH_ICON),
        p.bold("gxc doctor"),
        p.dim(format!("v{}", crate::CLI_VERSION.trim_start_matches('v')).as_str())
    );
    println!();

    // git 喵~
    match command_text(&["git", "--version"]) {
        Ok(version) => row(
            p,
            "git",
            &p.fg(paint::GREEN, format!("{CHECK_ICON} {version}").as_str()),
        ),
        Err(err) => {
            row(
                p,
                "git",
                &p.fg(
                    paint::RED,
                    format!("{CROSS_ICON} 没找到或跑不了：{err}").as_str(),
                ),
            );
            warnings.push("先安装 git 喵~不然 git 操作都跑不动哦喵~".to_string());
        }
    }

    // gh 喵~
    match command_text(&["gh", "--version"]) {
        Ok(version) => {
            let first = version.lines().next().unwrap_or("gh");
            row(
                p,
                "gh",
                &p.fg(paint::GREEN, format!("{CHECK_ICON} {first}").as_str()),
            );
            match command_text(&["gh", "auth", "status"]) {
                Ok(_) => row(
                    p,
                    "gh 登录",
                    &p.fg(paint::GREEN, &format!("{CHECK_ICON} 已登录喵~")),
                ),
                Err(_) => {
                    row(
                        p,
                        "gh 登录",
                        &p.fg(
                            paint::YELLOW,
                            &format!("{WARN_ICON} 还没登录喵~运行 gh auth login 登录一下"),
                        ),
                    );
                    warnings.push(
                        "GitHub 功能需要 gh 登录喵~运行 gh auth login 登录一下就好啦喵~".to_string(),
                    );
                }
            }
        }
        Err(_) => {
            row(
                p,
                "gh",
                &p.fg(
                    paint::YELLOW,
                    &format!("{WARN_ICON} 没找到 gh，GitHub 工作流 / PR / Release 功能需要它喵~"),
                ),
            );
            warnings.push(
                "想用 workflow / runs / pr / issue / release 功能的话，先安装 GitHub CLI（gh）喵~"
                    .to_string(),
            );
        }
    }

    // 配置喵~
    let path = config::config_path();
    match config::validate_config() {
        Ok(()) => row(
            p,
            "配置",
            &p.fg(
                paint::GREEN,
                format!("{CHECK_ICON} {} 格式正常喵~", config::display_path(&path)).as_str(),
            ),
        ),
        Err(err) => {
            row(
                p,
                "配置",
                &p.fg(
                    paint::RED,
                    format!("{CROSS_ICON} {} 读不了：{err}", config::display_path(&path)).as_str(),
                ),
            );
            warnings.push("配置文件格式好像不对喵~可以运行 gxc config reset 恢复默认喵~".to_string());
        }
    }
    let cfg = RuntimeConfig::load();
    row(p, "代理", &p.fg(paint::TEXT, &cfg.proxy));
    row(
        p,
        "默认下载",
        &p.fg(
            paint::TEXT,
            if cfg.download_dir.trim().is_empty() {
                "当前目录（未设置 cli.download_dir）"
            } else {
                &cfg.download_dir
            },
        ),
    );
    row(
        p,
        "默认克隆",
        &p.fg(
            paint::TEXT,
            if cfg.clone_dir.trim().is_empty() {
                "当前目录（未设置 cli.clone_dir）"
            } else {
                &cfg.clone_dir
            },
        ),
    );
    row(
        p,
        "CLI 习惯",
        &p.fg(
            paint::TEXT,
            format!(
                "{} · {}",
                if cfg.no_proxy { "默认直连" } else { "默认加速" },
                if cfg.resume { "断点续传开启" } else { "每次都重新下载" }
            )
            .as_str(),
        ),
    );

    // 当前仓库喵~
    match command_text(&["git", "rev-parse", "--show-toplevel"]) {
        Ok(root) => {
            let branch = command_text(&["git", "branch", "--show-current"])
                .ok()
                .filter(|branch| !branch.is_empty())
                .unwrap_or_else(|| "游离 HEAD".to_string());
            row(
                p,
                "当前仓库",
                &p.fg(
                    paint::TEXT,
                    format!("{root} · {} {branch}", "\u{e0a0}").as_str(),
                ),
            );
        }
        Err(_) => {
            row(
                p,
                "当前仓库",
                &p.fg(paint::SUBTEXT, "当前目录不在 git 仓库里（正常喵~）"),
            );
        }
    }

    println!();
    if warnings.is_empty() {
        println!(
            "  {} 检查都通过啦喵~可以安心使用 gxc 啦喵~",
            p.fg(paint::GREEN, CHECK_ICON)
        );
    } else {
        for warning in &warnings {
            println!(
                "  {} {}",
                p.fg(paint::YELLOW, WARN_ICON),
                p.fg(paint::TEXT, warning)
            );
        }
    }
    Ok(())
}
