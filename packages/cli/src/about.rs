//! gxc 的小名片喵~ 展示项目信息、超能力，还有紫紫的 works with pi 徽章~
use crate::output;
use crate::paint::{self, Paint};
use serde_json::json;
use unicode_width::UnicodeWidthStr;

const SPARK: &str = "\u{2726}";
const REPO_URL: &str = "https://github.com/FLT18355/gitx-tui";
const AUTHOR: &str = "FLT18355";
const LICENSE: &str = "MIT";

pub fn run() -> Result<(), String> {
    if output::json_mode() {
        output::success(json!({
            "name": "gitx-tui",
            "binary": "gxc",
            "version": crate::CLI_VERSION,
            "description": "带加速的 git & GitHub 命令行小帮手",
            "author": AUTHOR,
            "license": LICENSE,
            "repository": REPO_URL,
            "works_with": ["pi"],
            "works_with_label": "works with pi",
            "features": [
                "clone / pull / fetch 自动走加速镜像",
                "commit / undo / discard / squash 管理提交历史",
                "ignore 管理 .gitignore，内置模板 + 自定义模板",
                "workflow / runs / pr / issue / release 查 GitHub",
                "download 断点续传、Release 列表 / 最新版 / 自动解压 / --json",
            ],
        }));
        return Ok(());
    }

    let p = Paint::auto();
    println!();
    print_banner(p);
    println!();
    println!(
        "  {}  {}",
        p.bold(&p.fg(paint::LAVENDER, "gxc · gitx-tui CLI")),
        p.fg(paint::OVERLAY, crate::CLI_VERSION)
    );
    println!(
        "  {}",
        p.fg(paint::TEXT, "带加速的 git & GitHub 命令行小帮手喵~")
    );
    println!();

    section(p, "项目");
    card(
        p,
        &[
            ("名字", "gitx-tui".to_string()),
            ("二进制", "gxc".to_string()),
            ("版本", format!("gxc {}", crate::CLI_VERSION)),
            ("作者", AUTHOR.to_string()),
            ("许可", LICENSE.to_string()),
            ("仓库", REPO_URL.to_string()),
            ("搭档", "gxt（GitHub 工作台 TUI）".to_string()),
        ],
    );

    println!();
    section(p, "会什么");
    for feature in [
        "clone / pull / fetch 自动走加速镜像，失败自动回退直连",
        "commit / undo / discard / squash 管理提交历史",
        "ignore 管理 .gitignore，内置模板 + 自定义模板",
        "workflow / runs / pr / issue / release 查 GitHub",
        "download 断点续传，Release 列表 / 最新版 / 自动解压都能干",
    ] {
        println!(
            "    {}  {}",
            p.fg(paint::LAVENDER, SPARK),
            p.fg(paint::TEXT, feature)
        );
    }

    println!();
    section(p, "给 AI 与脚本");
    for (flag, description) in [
        ("--json", "输出 {\"ok\":true,\"data\":...} 机器可读结果"),
        ("--no-input", "禁止交互提问，适合无人值守"),
        ("--no-color", "强制纯文本输出"),
    ] {
        println!(
            "    {}  {}",
            p.fg(paint::BLUE, &format!("{flag:<10}")),
            p.fg(paint::SUBTEXT, description)
        );
    }

    println!();
    print_pi_badge(p);
    println!();
    println!(
        "  {}",
        p.dim("敲 gxc -h 看全部命令 · gxc doctor 做个环境小体检喵~")
    );
    println!();
    Ok(())
}

fn section(p: Paint, title: &str) {
    println!("  {}", p.fg(paint::MAUVE, &format!("▎{title}")));
    println!();
}

fn print_banner(p: Paint) {
    const BANNER: &str = include_str!("../assets/banner.txt");
    const BANNER_COLORS: [&str; 6] = [
        paint::PURPLE,
        paint::LAVENDER,
        paint::MAUVE,
        paint::MAUVE,
        paint::PEACH,
        paint::PEACH,
    ];
    for (index, line) in BANNER.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let color = BANNER_COLORS.get(index).copied().unwrap_or(paint::MAUVE);
        println!("  {}", p.fg(color, line));
    }
}

fn card(p: Paint, rows: &[(&str, String)]) {
    let label_width = rows
        .iter()
        .map(|(label, _)| label.width())
        .max()
        .unwrap_or(0);
    let value_width = rows
        .iter()
        .map(|(_, value)| value.width())
        .max()
        .unwrap_or(0);
    let inner = 1 + label_width + 2 + value_width + 1;
    println!(
        "  {}",
        p.fg(paint::LAVENDER, &format!("╭{}╮", "─".repeat(inner)))
    );
    for (label, value) in rows {
        let label_pad = " ".repeat(label_width.saturating_sub(label.width()));
        let value_pad = " ".repeat(value_width.saturating_sub(value.width()));
        println!(
            "  {} {}{}  {}{} {}",
            p.fg(paint::LAVENDER, "│"),
            p.fg(paint::OVERLAY, label),
            label_pad,
            p.fg(paint::TEXT, value),
            value_pad,
            p.fg(paint::LAVENDER, "│"),
        );
    }
    println!(
        "  {}",
        p.fg(paint::LAVENDER, &format!("╰{}╯", "─".repeat(inner)))
    );
}

fn print_pi_badge(p: Paint) {
    let text = format!("{SPARK} works with pi {SPARK}");
    let inner = text.width() + 2;
    println!(
        "  {}",
        p.bold(&p.fg(paint::PURPLE, &format!("╭{}╮", "─".repeat(inner))))
    );
    println!("  {}", p.bold(&p.fg(paint::PURPLE, &format!("│ {text} │"))));
    println!(
        "  {}",
        p.bold(&p.fg(paint::PURPLE, &format!("╰{}╯", "─".repeat(inner))))
    );
    println!(
        "  {}",
        p.fg(paint::PURPLE, "    pi 编码代理的顺手指令行搭子喵~")
    );
}
