//! gxc 配置小管家喵~ 和 TUI 共用 ~/.config/gitx-tui/config.toml，
//! 新版按 [network] [tui] [cli] 等区块组织，旧版平铺配置也能自动搬家喵~
use crate::output;
use crate::paint::{self, Paint};
use serde_json::json;
use clap::Subcommand;
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

const CHECK_ICON: &str = "\u{f00c}";
const COGS_ICON: &str = "\u{f085}";
pub const DEFAULT_PROXY: &str = "https://v4.gh-proxy.org";
const DEFAULT_CONFIG: &str = include_str!("../../../config.toml");

#[derive(Subcommand)]
pub enum ConfigCmd {
    /// 显示配置文件路径喵~
    Path,
    /// 显示完整配置文件内容喵~
    Show,
    /// 列出所有配置项和当前值喵~
    List,
    /// 读取某个配置项喵~
    Get {
        /// 配置键，例如 network.proxy / cli.download.resume 喵~
        key: String,
    },
    /// 修改某个配置项喵~
    Set {
        /// 配置键，例如 network.proxy / cli.download.resume 喵~
        key: String,
        /// 新值；布尔值支持 true/false、on/off、1/0 喵~
        value: String,
    },
    /// 把配置文件恢复成默认内容喵~
    Reset,
    /// 用 $VISUAL / $EDITOR（默认 vi）打开配置文件喵~
    Edit,
}

#[derive(Clone, Copy)]
enum Kind {
    Str,
    PathNonEmpty,
    PathAllowEmpty,
    Theme,
    Page,
    Bool,
    Int { min: i64, max: i64 },
}

struct Spec {
    key: &'static str,
    kind: Kind,
}

const SPECS: &[Spec] = &[
    Spec {
        key: "network.proxy",
        kind: Kind::Str,
    },
    Spec {
        key: "cache.ttl.repos_secs",
        kind: Kind::Int {
            min: 60,
            max: 86_400,
        },
    },
    Spec {
        key: "cache.ttl.detail_secs",
        kind: Kind::Int {
            min: 60,
            max: 86_400,
        },
    },
    Spec {
        key: "cache.ttl.search_secs",
        kind: Kind::Int {
            min: 60,
            max: 86_400,
        },
    },
    Spec {
        key: "tui.theme",
        kind: Kind::Theme,
    },
    Spec {
        key: "tui.transparent",
        kind: Kind::Bool,
    },
    Spec {
        key: "tui.default_page",
        kind: Kind::Page,
    },
    Spec {
        key: "tui.show_file_tree",
        kind: Kind::Bool,
    },
    Spec {
        key: "tui.show_readme",
        kind: Kind::Bool,
    },
    Spec {
        key: "tui.language_icons",
        kind: Kind::Bool,
    },
    Spec {
        key: "tui.commit_limit",
        kind: Kind::Int { min: 10, max: 100 },
    },
    Spec {
        key: "search.include_forks",
        kind: Kind::Bool,
    },
    Spec {
        key: "release.defaults.draft",
        kind: Kind::Bool,
    },
    Spec {
        key: "release.defaults.prerelease",
        kind: Kind::Bool,
    },
    Spec {
        key: "release.defaults.generate_notes",
        kind: Kind::Bool,
    },
    Spec {
        key: "release.defaults.latest",
        kind: Kind::Bool,
    },
    Spec {
        key: "paths.download_dir",
        kind: Kind::PathNonEmpty,
    },
    Spec {
        key: "paths.clone_dir",
        kind: Kind::PathNonEmpty,
    },
    Spec {
        key: "paths.local_clone_dir",
        kind: Kind::PathNonEmpty,
    },
    Spec {
        key: "cli.download_dir",
        kind: Kind::PathAllowEmpty,
    },
    Spec {
        key: "cli.clone_dir",
        kind: Kind::PathAllowEmpty,
    },
    Spec {
        key: "cli.no_proxy",
        kind: Kind::Bool,
    },
    Spec {
        key: "cli.download.release_limit",
        kind: Kind::Int { min: 1, max: 100 },
    },
    Spec {
        key: "cli.download.resume",
        kind: Kind::Bool,
    },
];

/// 旧版平铺键名 -> 新版区块键名喵~
const LEGACY_KEYS: &[(&str, &str)] = &[
    ("theme", "tui.theme"),
    ("transparent", "tui.transparent"),
    ("proxy", "network.proxy"),
    ("repos_ttl_secs", "cache.ttl.repos_secs"),
    ("detail_ttl_secs", "cache.ttl.detail_secs"),
    ("search_ttl_secs", "cache.ttl.search_secs"),
    ("search_forks", "search.include_forks"),
    ("show_file_tree", "tui.show_file_tree"),
    ("show_readme", "tui.show_readme"),
    ("language_icons", "tui.language_icons"),
    ("release_default_draft", "release.defaults.draft"),
    ("release_default_prerelease", "release.defaults.prerelease"),
    (
        "release_default_generate_notes",
        "release.defaults.generate_notes",
    ),
    ("release_default_latest", "release.defaults.latest"),
    ("download_dir", "paths.download_dir"),
    ("clone_dir", "paths.clone_dir"),
    ("local_clone_dir", "paths.local_clone_dir"),
    ("commit_limit", "tui.commit_limit"),
    ("default_page", "tui.default_page"),
];

pub fn config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("gitx-tui");
    config_dir.join("config.toml")
}

fn state_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let cache_dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"))
        .join("gitx-tui");
    cache_dir.join("state.toml")
}

pub(crate) fn display_path(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

fn ensure_config() -> Result<PathBuf, String> {
    let path = config_path();
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("配置目录建不出来喵~：{err}"))?;
            secure_dir(parent);
        }
        fs::write(&path, DEFAULT_CONFIG).map_err(|err| format!("默认配置写不出来喵~：{err}"))?;
        secure_file(&path);
    }
    Ok(path)
}

fn default_table() -> Table {
    toml::from_str::<Table>(DEFAULT_CONFIG).expect("bundled config should be valid toml")
}

fn read_raw() -> Result<String, String> {
    let path = ensure_config()?;
    fs::read_to_string(&path).map_err(|err| format!("配置文件读不出来喵~：{err}"))
}

pub(crate) fn validate_config() -> Result<(), String> {
    let raw = read_raw()?;
    toml::from_str::<Table>(&raw)
        .map(|_| ())
        .map_err(|err| format!("配置文件格式不对喵~：{err}"))
}

fn read_table() -> Result<Table, String> {
    let raw = read_raw()?;
    let mut table =
        toml::from_str::<Table>(&raw).map_err(|err| format!("配置文件格式不对喵~：{err}"))?;
    migrate_legacy(&mut table);
    let migrated_state = migrate_runtime_state(&mut table);
    let defaults = default_table();
    merge_missing(&mut table, &defaults);
    if migrated_state {
        let _ = save_table(&table);
    }
    Ok(table)
}

/// 旧版塞在 config.toml 里的运行状态，第一次读取时搬到缓存目录喵~
fn migrate_runtime_state(table: &mut Table) -> bool {
    let mut removed = false;
    let mut state = Table::new();
    for key in ["pinned_repos", "recent_repos", "download_history"] {
        if let Some(value) = table.remove(key) {
            removed = true;
            state.insert(key.to_string(), value);
        }
    }
    if let Some(value) = table.remove("search_history") {
        removed = true;
        state.insert("search_history".to_string(), value);
    }
    if let Some(Value::Table(mut old_state)) = table.remove("state") {
        removed = true;
        for key in [
            "pinned_repos",
            "recent_repos",
            "download_history",
            "search_history",
        ] {
            if let Some(value) = old_state.remove(key) {
                state.entry(key.to_string()).or_insert(value);
            }
        }
    }
    if let Some(Value::Table(search)) = table.get_mut("search")
        && let Some(value) = search.remove("history")
    {
        removed = true;
        state.entry("search_history".to_string()).or_insert(value);
    }
    if !state.is_empty() {
        let path = state_path();
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let body = toml::to_string_pretty(&Value::Table(state)).unwrap_or_default();
            let _ = fs::write(path, format!("# gxc 运行状态喵~\n{body}"));
        }
    }
    removed
}

fn migrate_legacy(table: &mut Table) {
    for (old, new) in LEGACY_KEYS {
        if let Some(value) = table.remove(*old)
            && get_path(table, new).is_none()
        {
            insert_path(table, new, value);
        }
    }
}

fn merge_missing(target: &mut Table, defaults: &Table) {
    for (key, default) in defaults {
        match target.get_mut(key) {
            Some(Value::Table(current)) => {
                if let Value::Table(default_table) = default {
                    merge_missing(current, default_table);
                }
            }
            Some(_) => {}
            None => {
                target.insert(key.clone(), default.clone());
            }
        }
    }
}

fn ordered_like(defaults: &Table, current: &Table) -> Table {
    let mut out = Table::new();
    for (key, default) in defaults {
        if let Some(value) = current.get(key) {
            if let (Value::Table(default_child), Value::Table(current_child)) = (default, value) {
                out.insert(
                    key.clone(),
                    Value::Table(ordered_like(default_child, current_child)),
                );
            } else {
                out.insert(key.clone(), value.clone());
            }
        } else {
            out.insert(key.clone(), default.clone());
        }
    }
    for (key, value) in current {
        if !out.contains_key(key) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

fn save_table(table: &Table) -> Result<(), String> {
    let path = ensure_config()?;
    let ordered = ordered_like(&default_table(), table);
    let body = toml::to_string_pretty(&ordered).map_err(|err| format!("配置写不出来喵~：{err}"))?;
    let raw = format!(
        "# gitx-tui / gxc 配置文件喵~\n# 可以用 `gxc config set <键> <值>` 或 TUI 设置页修改喵~\n\n{body}"
    );
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, raw).map_err(|err| format!("配置没存上喵~：{err}"))?;
    secure_file(&tmp);
    fs::rename(&tmp, &path).map_err(|err| format!("配置没存上喵~：{err}"))
}

fn get_path<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let first = parts.next()?;
    let mut value = table.get(first)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    Some(value)
}

fn insert_path(table: &mut Table, key: &str, value: Value) {
    let parts: Vec<&str> = key.split('.').collect();
    insert_parts(table, &parts, value);
}

fn insert_parts(table: &mut Table, parts: &[&str], value: Value) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    if rest.is_empty() {
        table.insert((*first).to_string(), value);
        return;
    }
    let entry = table
        .entry((*first).to_string())
        .or_insert_with(|| Value::Table(Table::new()));
    if !entry.is_table() {
        *entry = Value::Table(Table::new());
    }
    if let Some(child) = entry.as_table_mut() {
        insert_parts(child, rest, value);
    }
}

fn normalize_key(raw: &str) -> Result<String, String> {
    let key = raw.trim().to_ascii_lowercase();
    for (old, new) in LEGACY_KEYS {
        if key == *old {
            return Ok((*new).to_string());
        }
    }
    if SPECS.iter().any(|spec| spec.key == key) {
        return Ok(key);
    }
    Err(format!(
        "不认识这个配置键喵~：{raw}\n可用键：\n  {}",
        SPECS
            .iter()
            .map(|spec| spec.key)
            .collect::<Vec<_>>()
            .join("\n  ")
    ))
}

fn spec_for(key: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.key == key)
}

fn theme_exists(theme: &str) -> bool {
    if ["latte", "frappe", "macchiato", "mocha", "violet"].contains(&theme) {
        return true;
    }
    let valid_name = !theme.is_empty()
        && theme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if !valid_name {
        return false;
    }
    let path = config_path()
        .parent()
        .map(|dir| dir.join("themes").join(format!("{theme}.toml")));
    path.is_some_and(|path| path.exists())
}

fn parse_bool(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" => Ok(true),
        "false" | "0" | "off" | "no" => Ok(false),
        _ => Err(format!("这个键要写 true 或 false 喵~：{raw}")),
    }
}

fn parse_value(spec: &Spec, raw: &str) -> Result<Value, String> {
    let key = spec.key;
    match spec.kind {
        Kind::Str => {
            let value = raw.trim();
            if key == "network.proxy" {
                if value.is_empty() {
                    return Err("代理地址不能空着喵~".to_string());
                }
                return Ok(Value::String(value.trim_end_matches('/').to_string()));
            }
            Ok(Value::String(value.to_string()))
        }
        Kind::PathNonEmpty => {
            let value = raw.trim();
            if value.is_empty() {
                return Err(format!("{key} 不能空着喵~"));
            }
            Ok(Value::String(value.to_string()))
        }
        Kind::PathAllowEmpty => Ok(Value::String(raw.trim().to_string())),
        Kind::Theme => {
            let value = raw.trim().to_ascii_lowercase();
            if !theme_exists(&value) {
                return Err(format!(
                    "主题 {value} 还没装喵~内置主题：latte / frappe / macchiato / mocha / violet，\n自定义主题放到 ~/.config/gitx-tui/themes/{value}.toml 再用喵~"
                ));
            }
            Ok(Value::String(value))
        }
        Kind::Page => {
            let raw_page = raw.trim().to_ascii_lowercase();
            let page = match raw_page.as_str() {
                "home" => "home",
                "repositories" | "repos" => "repositories",
                "starred" => "starred",
                "search" => "search",
                "trending" => "trending",
                "account" => "account",
                "notifications" => "notifications",
                "gists" => "gists",
                "local" | "local_clones" | "clones" => "local",
                "insights" => "insights",
                _ => {
                    return Err(format!(
                        "default_page 只支持 home / repositories / starred / search / trending / account / notifications / gists / local / insights 喵~：{raw}"
                    ));
                }
            };
            Ok(Value::String(page.to_string()))
        }
        Kind::Bool => Ok(Value::Boolean(parse_bool(raw)?)),
        Kind::Int { min, max } => {
            let number = raw
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("{key} 要写整数喵~：{raw}"))?;
            if number < min || number > max {
                return Err(format!("{key} 要在 {min} 到 {max} 之间喵~：{raw}"));
            }
            Ok(Value::Integer(number))
        }
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Boolean(flag) => flag.to_string(),
        Value::Datetime(datetime) => datetime.to_string(),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| match item {
                    Value::String(text) => format!("\"{text}\""),
                    other => value_text(other),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Table(_) => "（表）".to_string(),
    }
}

pub fn run(command: Option<ConfigCmd>) -> Result<(), String> {
    let p = Paint::auto();
    match command.unwrap_or(ConfigCmd::List) {
        ConfigCmd::Path => {
            let path = ensure_config()?;
            if output::json_mode() {
                output::success(json!({ "path": display_path(&path) }));
            } else {
                println!("{}", display_path(&path));
            }
            Ok(())
        }
        ConfigCmd::Show => {
            let raw = read_raw()?;
            if output::json_mode() {
                output::success(json!({
                    "path": display_path(&config_path()),
                    "content": raw,
                }));
            } else {
                print!("{raw}");
            }
            Ok(())
        }
        ConfigCmd::List => {
            let path = ensure_config()?;
            let table = read_table()?;
            if output::json_mode() {
                let items: Vec<serde_json::Value> = SPECS
                    .iter()
                    .map(|spec| {
                        json!({
                            "key": spec.key,
                            "value": get_path(&table, spec.key)
                                .map(value_text)
                                .unwrap_or_default(),
                        })
                    })
                    .collect();
                output::success(json!({
                    "path": display_path(&path),
                    "state_path": display_path(&state_path()),
                    "items": items,
                }));
                return Ok(());
            }
            println!();
            println!(
                "  {}  {}  {}",
                p.fg(paint::MAUVE, COGS_ICON),
                p.bold("gxc 配置"),
                p.dim(&display_path(&path))
            );
            let mut section = "";
            for spec in SPECS {
                let (this_section, leaf) = spec.key.rsplit_once('.').unwrap_or(("", spec.key));
                if this_section != section {
                    section = this_section;
                    println!();
                    println!("  {}", p.fg(paint::LAVENDER, &format!("[{section}]")));
                }
                let value = get_path(&table, spec.key)
                    .map(value_text)
                    .unwrap_or_else(|| "（未设置）".to_string());
                println!(
                    "    {} = {}",
                    p.fg(paint::TEXT, leaf),
                    p.fg(paint::GREEN, &value)
                );
            }
            println!();
            println!(
                "  {}  {}",
                p.fg(paint::OVERLAY, "运行状态"),
                p.fg(
                    paint::SUBTEXT,
                    &format!(
                        "{}（置顶 / 最近仓库 / 下载记录 / 搜索历史）",
                        display_path(&state_path())
                    )
                )
            );
            println!();
            Ok(())
        }
        ConfigCmd::Get { key } => {
            let key = normalize_key(&key)?;
            let table = read_table()?;
            let value = get_path(&table, &key).map(value_text).unwrap_or_default();
            if output::json_mode() {
                output::success(json!({ "key": key, "value": value }));
            } else {
                println!("{value}");
            }
            Ok(())
        }
        ConfigCmd::Set { key, value } => {
            let key = normalize_key(&key)?;
            let spec = spec_for(&key).ok_or_else(|| format!("不支持设置 {key} 喵~"))?;
            let parsed = parse_value(spec, &value)?;
            let mut table = read_table()?;
            insert_path(&mut table, &key, parsed);
            save_table(&table)?;
            let display_value = get_path(&table, &key).map(value_text).unwrap_or_default();
            if output::json_mode() {
                output::success(json!({
                    "key": key,
                    "value": display_value,
                    "path": display_path(&config_path()),
                }));
            } else {
                println!();
                println!(
                    "  {} {} = {}",
                    p.fg(paint::GREEN, CHECK_ICON),
                    p.fg(paint::LAVENDER, &key),
                    p.fg(paint::TEXT, &display_value)
                );
                println!(
                    "  {}  已保存到 {}",
                    p.fg(paint::OVERLAY, "配置"),
                    p.fg(paint::SUBTEXT, &display_path(&config_path()))
                );
            }
            Ok(())
        }
        ConfigCmd::Reset => {
            // 重置配置前先把旧状态搬到缓存里喵~
            if let Ok(raw) = read_raw()
                && let Ok(mut table) = toml::from_str::<Table>(&raw)
            {
                migrate_runtime_state(&mut table);
            }
            let path = config_path();
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|err| format!("配置目录建不出来喵~：{err}"))?;
                secure_dir(parent);
            }
            fs::write(&path, DEFAULT_CONFIG)
                .map_err(|err| format!("默认配置写不出来喵~：{err}"))?;
            secure_file(&path);
            if output::json_mode() {
                output::success(json!({
                    "action": "reset",
                    "path": display_path(&path),
                }));
            } else {
                println!();
                println!(
                    "  {} 配置恢复成默认啦喵~ {}",
                    p.fg(paint::GREEN, CHECK_ICON),
                    p.fg(paint::SUBTEXT, &display_path(&path))
                );
            }
            Ok(())
        }
        ConfigCmd::Edit => {
            let path = ensure_config()?;
            let editor = std::env::var("VISUAL")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    std::env::var("EDITOR")
                        .ok()
                        .filter(|value| !value.trim().is_empty())
                })
                .unwrap_or_else(|| "vi".to_string());
            let mut parts = editor.split_whitespace();
            let program = parts.next().unwrap_or("vi");
            let status = std::process::Command::new(program)
                .args(parts)
                .arg(&path)
                .status()
                .map_err(|err| {
                    format!(
                        "打不开编辑器 {editor} 喵~可以设置 EDITOR 环境变量，或者直接运行 gxc config set 喵~：{err}"
                    )
                })?;
            if !status.success() {
                return Err(format!(
                    "编辑器 {editor} 退出码不对喵~配置不一定保存成功哦喵~"
                ));
            }
            if output::json_mode() {
                output::success(json!({
                    "action": "edit",
                    "path": display_path(&path),
                }));
            } else {
                println!();
                println!(
                    "  {} 配置编辑完啦喵~ {}",
                    p.fg(paint::GREEN, CHECK_ICON),
                    p.fg(paint::SUBTEXT, &display_path(&path))
                );
            }
            Ok(())
        }
    }
}

/// gxc 运行时实际会用到的那部分配置喵~
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub proxy: String,
    pub download_dir: String,
    pub clone_dir: String,
    pub no_proxy: bool,
    pub release_limit: usize,
    pub resume: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            proxy: DEFAULT_PROXY.to_string(),
            download_dir: String::new(),
            clone_dir: String::new(),
            no_proxy: false,
            release_limit: 30,
            resume: true,
        }
    }
}

impl RuntimeConfig {
    pub fn load() -> Self {
        let table = read_table().unwrap_or_else(|_| {
            let mut table = default_table();
            migrate_legacy(&mut table);
            table
        });
        let defaults = RuntimeConfig::default();
        let env_proxy = std::env::var("GXC_PROXY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let proxy = env_proxy
            .or_else(|| {
                get_path(&table, "network.proxy")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or(defaults.proxy);
        let release_limit = get_path(&table, "cli.download.release_limit")
            .and_then(Value::as_integer)
            .map(|value| value.clamp(1, 100) as usize)
            .unwrap_or(defaults.release_limit);
        Self {
            proxy,
            download_dir: get_path(&table, "cli.download_dir")
                .and_then(Value::as_str)
                .map(|value| value.trim().to_string())
                .unwrap_or(defaults.download_dir),
            clone_dir: get_path(&table, "cli.clone_dir")
                .and_then(Value::as_str)
                .map(|value| value.trim().to_string())
                .unwrap_or(defaults.clone_dir),
            no_proxy: get_path(&table, "cli.no_proxy")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.no_proxy),
            release_limit,
            resume: get_path(&table, "cli.download.resume")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.resume),
        }
    }
}

pub fn load_proxy() -> String {
    RuntimeConfig::load().proxy
}

#[cfg(unix)]
fn secure_dir(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn secure_dir(path: &Path) {
    let _ = path;
}

#[cfg(unix)]
fn secure_file(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn secure_file(path: &Path) {
    let _ = path;
}
