//! TUI 的小工具子命令喵~git / GitHub 操作已经搬到 gxc 啦~

use crate::app::Page;
use crate::cache::{Cache, STALE_CACHE_SECS};
use crate::cli::{CacheAction, ConfigAction};
use crate::config::{Config, Paths};
use crate::format;
use crate::icons;
use crate::paint::{self, Paint};
use crate::theme::Theme;
use std::process::Command;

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
    row(p, "默认页", &p.fg(paint::TEXT, &config.default_page));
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
