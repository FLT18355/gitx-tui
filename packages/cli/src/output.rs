//! 给 AI 和小脚本用的机器输出小开关喵~
//! 统一 `{"ok": true, "data": ...}` 信封，出错时输出 `{"ok": false, "error": ...}` 喵~
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

static JSON_MODE: AtomicBool = AtomicBool::new(false);
static NO_INPUT: AtomicBool = AtomicBool::new(false);
static NO_COLOR: AtomicBool = AtomicBool::new(false);

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

pub fn configure(json: bool, no_input: bool, no_color: bool) {
    JSON_MODE.store(json || env_flag("GXC_JSON"), Ordering::Relaxed);
    NO_INPUT.store(no_input || env_flag("GXC_NO_INPUT"), Ordering::Relaxed);
    NO_COLOR.store(
        no_color || env_flag("GXC_NO_COLOR") || std::env::var_os("NO_COLOR").is_some(),
        Ordering::Relaxed,
    );
}

pub fn json_mode() -> bool {
    JSON_MODE.load(Ordering::Relaxed)
}

pub fn no_input() -> bool {
    NO_INPUT.load(Ordering::Relaxed)
}

pub fn no_color() -> bool {
    NO_COLOR.load(Ordering::Relaxed)
}

/// 成功时只往 stdout 写一个 JSON，方便 AI 直接解析喵~
pub fn success(data: Value) {
    println!("{}", json!({ "ok": true, "data": data }));
}

/// 失败时往 stderr 写 JSON，stdout 保持干净喵~
pub fn error(message: &str) {
    eprintln!("{}", json!({ "ok": false, "error": message }));
}
