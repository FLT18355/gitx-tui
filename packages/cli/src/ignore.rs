//! .gitignore 小管家喵~ 内置模板 + ~/.config/gitx-tui/gitignores 自定义模板，
//! 追加的时候会带小标记，不会覆盖原来的内容喵~
use crate::git::{display_path, repo_root};
use crate::output;
use crate::paint::{self, Paint};
use clap::Subcommand;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const CHECK_ICON: &str = "\u{f00c}";
const FILE_ICON: &str = "\u{f0219}";
const FOLDER_ICON: &str = "\u{f07b}";
const WARN_ICON: &str = "\u{f071}";

struct Builtin {
    name: &'static str,
    description: &'static str,
    content: &'static str,
}

const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "rust",
        description: "Rust 构建产物",
        content: include_str!("../assets/gitignores/rust.gitignore"),
    },
    Builtin {
        name: "node",
        description: "Node.js / 前端依赖与构建产物",
        content: include_str!("../assets/gitignores/node.gitignore"),
    },
    Builtin {
        name: "python",
        description: "Python 缓存、虚拟环境与构建产物",
        content: include_str!("../assets/gitignores/python.gitignore"),
    },
    Builtin {
        name: "go",
        description: "Go 可执行文件、测试与 vendor",
        content: include_str!("../assets/gitignores/go.gitignore"),
    },
    Builtin {
        name: "java",
        description: "Java / Gradle / Maven 构建产物",
        content: include_str!("../assets/gitignores/java.gitignore"),
    },
    Builtin {
        name: "macos",
        description: "macOS 的 .DS_Store 等小文件",
        content: include_str!("../assets/gitignores/macos.gitignore"),
    },
    Builtin {
        name: "windows",
        description: "Windows 的 Thumbs.db 等小文件",
        content: include_str!("../assets/gitignores/windows.gitignore"),
    },
    Builtin {
        name: "linux",
        description: "Linux 的编辑器备份与回收站",
        content: include_str!("../assets/gitignores/linux.gitignore"),
    },
    Builtin {
        name: "vscode",
        description: "VS Code 本地设置（保留可共享配置）",
        content: include_str!("../assets/gitignores/vscode.gitignore"),
    },
    Builtin {
        name: "jetbrains",
        description: "JetBrains IDE 的 .idea 与模块文件",
        content: include_str!("../assets/gitignores/jetbrains.gitignore"),
    },
];

struct Template {
    name: String,
    content: String,
}

#[derive(Subcommand)]
pub enum IgnoreCmd {
    /// 列出内置模板和我的模板喵~
    #[command(alias = "ls")]
    List,
    /// 把模板追加到 .gitignore，不会覆盖原来内容喵~
    #[command(alias = "a")]
    Add {
        /// 模板名字，可以一次写多个喵~
        templates: Vec<String>,
        /// 已经加过也再追加一份喵~
        #[arg(short, long)]
        force: bool,
        /// 写到别的文件喵~
        #[arg(long, value_name = "FILE")]
        file: Option<PathBuf>,
    },
    /// 看看现在的 .gitignore 喵~
    #[command(alias = "cat")]
    Show {
        /// 看别的文件喵~
        #[arg(long, value_name = "FILE")]
        file: Option<PathBuf>,
    },
    /// 删掉 gxc 追加过的模板块喵~
    #[command(alias = "rm")]
    Remove {
        /// 模板名字；不写就清掉所有 gxc 模板块喵~
        templates: Vec<String>,
        /// 改别的文件喵~
        #[arg(long, value_name = "FILE")]
        file: Option<PathBuf>,
    },
    /// 显示模板目录和 .gitignore 路径喵~
    Path,
    /// 新建一个自己的模板喵~
    #[command(alias = "create")]
    New {
        /// 模板名字，会放到 ~/.config/gitx-tui/gitignores/<名字> 喵~
        name: String,
    },
    /// 没写子命令时直接当成 add 喵~
    #[command(external_subcommand)]
    Template(Vec<String>),
}

pub fn run(command: Option<IgnoreCmd>) -> Result<(), String> {
    match command {
        None | Some(IgnoreCmd::List) => list(),
        Some(IgnoreCmd::Add {
            templates,
            force,
            file,
        }) => add(&templates, force, file.as_deref()),
        Some(IgnoreCmd::Show { file }) => show(file.as_deref()),
        Some(IgnoreCmd::Remove { templates, file }) => remove(&templates, file.as_deref()),
        Some(IgnoreCmd::Path) => path(),
        Some(IgnoreCmd::New { name }) => new_template(&name),
        Some(IgnoreCmd::Template(args)) => add_from_loose_args(args),
    }
}

fn add_from_loose_args(args: Vec<String>) -> Result<(), String> {
    let mut names = Vec::new();
    let mut force = false;
    let mut file = None;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-f" | "--force" => force = true,
            "--file" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--file 后面要写路径喵~".to_string())?;
                file = Some(PathBuf::from(value));
            }
            _ if arg.starts_with('-') => {
                return Err(format!(
                    "直接追加只认识 --force / --file 喵~不认识这个参数：{arg}"
                ));
            }
            _ => names.push(arg),
        }
    }
    add(&names, force, file.as_deref())
}

fn templates_dir() -> PathBuf {
    crate::config::config_path()
        .parent()
        .map(|dir| dir.join("gitignores"))
        .unwrap_or_else(|| PathBuf::from("gitignores"))
}

fn canonical(name: &str) -> String {
    match name.trim().to_ascii_lowercase().as_str() {
        "nodejs" | "javascript" | "js" => "node".to_string(),
        "py" => "python".to_string(),
        "golang" => "go".to_string(),
        "mac" | "osx" => "macos".to_string(),
        "win" => "windows".to_string(),
        "code" | "visualstudio" => "vscode".to_string(),
        "idea" => "jetbrains".to_string(),
        other => other.to_string(),
    }
}

fn user_templates() -> Vec<(String, PathBuf)> {
    let dir = templates_dir();
    let mut list = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let display = name.trim_end_matches(".gitignore").to_string();
            list.push((display, path));
        }
    }
    list.sort_by(|left, right| left.0.cmp(&right.0));
    list
}

fn resolve(name: &str) -> Result<Template, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("要加哪个模板呀喵~先 gxc ignore list 看看有哪些吧喵~".to_string());
    }
    let wanted = name.trim_end_matches(".gitignore");
    if let Some((display, path)) = user_templates()
        .into_iter()
        .find(|(display, _)| display.eq_ignore_ascii_case(wanted))
    {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("我的模板 {} 读不出来喵~：{err}", display_path(&path)))?;
        return Ok(Template {
            name: display,
            content,
        });
    }
    let key = canonical(name);
    if let Some(builtin) = BUILTINS.iter().find(|template| template.name == key) {
        return Ok(Template {
            name: builtin.name.to_string(),
            content: builtin.content.to_string(),
        });
    }
    let names = BUILTINS
        .iter()
        .map(|template| template.name)
        .collect::<Vec<_>>()
        .join(" / ");
    Err(format!(
        "没有叫 {name} 的模板喵~内置有：{names}；也可以把自己的模板放到 {} 哦喵~",
        display_path(&templates_dir())
    ))
}

fn target_path(file: Option<&Path>) -> Result<PathBuf, String> {
    match file {
        Some(path) => Ok(crate::expand_tilde(path)),
        None => Ok(repo_root()?.join(".gitignore")),
    }
}

fn list() -> Result<(), String> {
    let p = Paint::auto();
    let dir = templates_dir();
    let users = user_templates();
    let repo_file = repo_root().ok().map(|root| root.join(".gitignore"));
    if output::json_mode() {
        output::success(json!({
            "templates_dir": display_path(&dir),
            "builtin": BUILTINS
                .iter()
                .map(|template| json!({
                    "name": template.name,
                    "description": template.description,
                }))
                .collect::<Vec<_>>(),
            "user": users
                .iter()
                .map(|(name, path)| json!({
                    "name": name,
                    "path": display_path(path),
                    "overrides_builtin": BUILTINS.iter().any(|builtin| builtin.name == canonical(name)),
                }))
                .collect::<Vec<_>>(),
            "gitignore": repo_file.as_ref().map(|path| display_path(path)),
        }));
        return Ok(());
    }
    let name_width = BUILTINS
        .iter()
        .map(|template| template.name.len())
        .chain(users.iter().map(|(name, _)| name.len()))
        .max()
        .unwrap_or(8)
        .max(8);
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, FILE_ICON),
        p.bold("gxc ignore")
    );
    println!();
    println!("  {}", p.fg(paint::MAUVE, "▎内置模板"));
    for template in BUILTINS {
        println!(
            "    {}  {}",
            p.fg(
                paint::LAVENDER,
                &format!("{:<width$}", template.name, width = name_width)
            ),
            p.fg(paint::SUBTEXT, template.description)
        );
    }
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::MAUVE, "▎我的模板"),
        p.fg(paint::OVERLAY, &display_path(&dir))
    );
    if users.is_empty() {
        println!(
            "    {}",
            p.dim("还没有喵~用 gxc ignore new <名字> 建一个，或者直接把文件放进去喵~")
        );
    } else {
        for (name, _) in &users {
            let note = if BUILTINS
                .iter()
                .any(|builtin| builtin.name == canonical(name))
            {
                "覆盖同名内置模板喵~"
            } else {
                "我的自定义模板喵~"
            };
            println!(
                "    {}  {}",
                p.fg(
                    paint::LAVENDER,
                    &format!("{:<width$}", name, width = name_width)
                ),
                p.fg(paint::SUBTEXT, note)
            );
        }
    }
    println!();
    if let Some(path) = &repo_file {
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "当前 .gitignore"),
            p.fg(paint::TEXT, &display_path(path))
        );
    }
    println!();
    println!("  {}", p.fg(paint::MAUVE, "▎用法"));
    println!(
        "    {}  {}",
        p.fg(paint::BLUE, "gxc ignore add rust node"),
        p.fg(paint::SUBTEXT, "把模板追加到 .gitignore 喵~")
    );
    println!(
        "    {}  {}",
        p.fg(paint::BLUE, "gxc ignore new my-rules"),
        p.fg(paint::SUBTEXT, "新建自己的模板喵~")
    );
    println!(
        "    {}  {}",
        p.fg(paint::BLUE, "gxc ignore show"),
        p.fg(paint::SUBTEXT, "看看现在忽略了些啥喵~")
    );
    println!();
    Ok(())
}

fn add(names: &[String], force: bool, file: Option<&Path>) -> Result<(), String> {
    if names.is_empty() {
        return Err("要加哪个模板呀喵~先 gxc ignore list 看看有哪些吧喵~".to_string());
    }
    let target = target_path(file)?;
    let mut content = if target.exists() {
        fs::read_to_string(&target)
            .map_err(|err| format!("{} 读不出来喵~：{err}", display_path(&target)))?
    } else {
        String::new()
    };
    let mut added = Vec::new();
    let mut skipped = Vec::new();
    for name in names {
        let template = resolve(name)?;
        let marker = format!("# >>> gxc ignore: {}", template.name);
        if content.contains(&marker) && !force {
            skipped.push(template.name.clone());
            continue;
        }
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        if !content.trim().is_empty() {
            content.push('\n');
        }
        content.push_str(&marker);
        content.push('\n');
        content.push_str(template.content.trim_end_matches(['\r', '\n']));
        content.push('\n');
        content.push_str(&format!("# <<< gxc ignore: {}", template.name));
        content.push('\n');
        added.push(template.name.clone());
    }
    if !added.is_empty() {
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|err| format!("目录建不出来喵~：{err}"))?;
        }
        fs::write(&target, &content)
            .map_err(|err| format!("{} 写不进去喵~：{err}", display_path(&target)))?;
    }
    if output::json_mode() {
        output::success(json!({
            "action": "ignore-add",
            "path": display_path(&target),
            "added": added,
            "skipped": skipped,
            "templates_dir": display_path(&templates_dir()),
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, FILE_ICON),
        p.bold("gxc ignore add")
    );
    println!();
    for name in &added {
        println!(
            "  {} {} {}",
            p.fg(paint::GREEN, CHECK_ICON),
            p.fg(paint::LAVENDER, name),
            p.fg(paint::SUBTEXT, "追加好啦喵~")
        );
    }
    for name in &skipped {
        println!(
            "  {} {} {}",
            p.fg(paint::YELLOW, WARN_ICON),
            p.fg(paint::LAVENDER, name),
            p.fg(paint::SUBTEXT, "已经加过了喵~想再追加一份加 --force 喵~")
        );
    }
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "文件"),
        p.fg(paint::TEXT, &display_path(&target))
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "下一步"),
        p.fg(
            paint::SUBTEXT,
            "gxc status / gxc commit -m \"chore: 更新 .gitignore\" 喵~"
        )
    );
    println!();
    Ok(())
}

fn show(file: Option<&Path>) -> Result<(), String> {
    let target = target_path(file)?;
    if !target.exists() {
        return Err(format!(
            "{} 还不存在喵~用 gxc ignore add rust 建一个吧喵~",
            display_path(&target)
        ));
    }
    let content = fs::read_to_string(&target)
        .map_err(|err| format!("{} 读不出来喵~：{err}", display_path(&target)))?;
    if output::json_mode() {
        output::success(json!({
            "path": display_path(&target),
            "lines": content.lines().collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}  {}",
        p.fg(paint::MAUVE, FILE_ICON),
        p.bold(".gitignore"),
        p.fg(paint::OVERLAY, &display_path(&target))
    );
    println!();
    for (index, line) in content.lines().enumerate() {
        let color = if line.trim_start().starts_with('#') {
            paint::OVERLAY
        } else if line.trim().is_empty() {
            paint::OVERLAY
        } else {
            paint::TEXT
        };
        println!(
            "  {}  {}",
            p.dim(&format!("{:>4}", index + 1)),
            p.fg(color, line)
        );
    }
    println!();
    Ok(())
}

fn remove(names: &[String], file: Option<&Path>) -> Result<(), String> {
    let target = target_path(file)?;
    if !target.exists() {
        return Err(format!(
            "{} 还不存在喵~没有能删的模板块哦喵~",
            display_path(&target)
        ));
    }
    let content = fs::read_to_string(&target)
        .map_err(|err| format!("{} 读不出来喵~：{err}", display_path(&target)))?;
    let mut removed = Vec::new();
    let mut skipped = Vec::new();
    let mut updated = content.clone();
    if names.is_empty() {
        let (next, count) = remove_all_blocks(&updated);
        if count > 0 {
            removed.push(format!("{count} 个模板块"));
        }
        updated = next;
    } else {
        for name in names {
            let marker_name = resolve(name)
                .map(|template| template.name)
                .unwrap_or_else(|_| name.trim_end_matches(".gitignore").to_string());
            let (next, found) = remove_named_block(&updated, &marker_name);
            if found {
                removed.push(marker_name);
                updated = next;
            } else {
                skipped.push(name.clone());
            }
        }
    }
    if removed.is_empty() {
        if output::json_mode() {
            output::success(json!({
                "action": "ignore-remove",
                "path": display_path(&target),
                "removed": removed,
                "skipped": skipped,
            }));
            return Ok(());
        }
        let p = Paint::auto();
        println!();
        println!(
            "  {} 没有找到 gxc 追加的模板块喵~",
            p.fg(paint::YELLOW, WARN_ICON)
        );
        for name in &skipped {
            println!(
                "  {} {}",
                p.fg(paint::OVERLAY, "跳过"),
                p.fg(paint::TEXT, name)
            );
        }
        println!();
        return Ok(());
    }
    fs::write(&target, &updated)
        .map_err(|err| format!("{} 写不进去喵~：{err}", display_path(&target)))?;
    if output::json_mode() {
        output::success(json!({
            "action": "ignore-remove",
            "path": display_path(&target),
            "removed": removed,
            "skipped": skipped,
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {} 从 {} 删掉了 {} 喵~",
        p.fg(paint::GREEN, CHECK_ICON),
        p.fg(paint::TEXT, &display_path(&target)),
        p.fg(paint::LAVENDER, &removed.join(" / "))
    );
    for name in &skipped {
        println!(
            "  {} {} {}",
            p.fg(paint::YELLOW, WARN_ICON),
            p.fg(paint::LAVENDER, name),
            p.fg(paint::SUBTEXT, "没找到对应的 gxc 模板块喵~")
        );
    }
    println!();
    Ok(())
}

fn remove_named_block(content: &str, name: &str) -> (String, bool) {
    let start = format!("# >>> gxc ignore: {name}");
    let end = format!("# <<< gxc ignore: {name}");
    let mut out = String::new();
    let mut inside = false;
    let mut found = false;
    for line in content.lines() {
        let trimmed = line.trim_end();
        if trimmed == start {
            inside = true;
            found = true;
            continue;
        }
        if inside && trimmed == end {
            inside = false;
            continue;
        }
        if !inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    (out, found)
}

fn remove_all_blocks(content: &str) -> (String, usize) {
    let mut out = String::new();
    let mut inside = false;
    let mut count = 0usize;
    for line in content.lines() {
        let trimmed = line.trim_end();
        if !inside && trimmed.starts_with("# >>> gxc ignore: ") {
            inside = true;
            count += 1;
            continue;
        }
        if inside {
            if trimmed.starts_with("# <<< gxc ignore: ") {
                inside = false;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    (out, count)
}

fn path() -> Result<(), String> {
    let dir = templates_dir();
    let gitignore = repo_root().ok().map(|root| root.join(".gitignore"));
    if output::json_mode() {
        output::success(json!({
            "templates_dir": display_path(&dir),
            "gitignore": gitignore.as_ref().map(|path| display_path(path)),
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, FOLDER_ICON),
        p.bold("gxc ignore path")
    );
    println!();
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "模板目录"),
        p.fg(paint::TEXT, &display_path(&dir))
    );
    if let Some(path) = &gitignore {
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "当前文件"),
            p.fg(paint::TEXT, &display_path(path))
        );
    } else {
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "当前文件"),
            p.fg(paint::SUBTEXT, "当前目录不在 git 仓库里喵~")
        );
    }
    println!();
    Ok(())
}

fn new_template(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty()
        || name.contains(['/', '\\'])
        || name.starts_with('.')
        || name.chars().any(char::is_whitespace)
    {
        return Err("模板名字不能为空、不能带路径或空格、也不能以 . 开头喵~".to_string());
    }
    let dir = templates_dir();
    fs::create_dir_all(&dir).map_err(|err| format!("模板目录建不出来喵~：{err}"))?;
    let path = dir.join(name);
    if path.exists() {
        return Err(format!(
            "{} 已经有啦喵~直接编辑它，或者用 gxc ignore add {name} 追加到仓库喵~",
            display_path(&path)
        ));
    }
    let skeleton = format!(
        "# gxc 自定义忽略模板：{name}\n# 一行写一个匹配规则喵~ 例如：\n# *.log\n# .idea/\n"
    );
    fs::write(&path, skeleton)
        .map_err(|err| format!("{} 写不进去喵~：{err}", display_path(&path)))?;
    if output::json_mode() {
        output::success(json!({
            "action": "ignore-new",
            "name": name,
            "path": display_path(&path),
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {} 建好自己的模板啦喵~ {}",
        p.fg(paint::GREEN, CHECK_ICON),
        p.fg(paint::LAVENDER, &display_path(&path))
    );
    println!(
        "  {} {}",
        p.fg(paint::OVERLAY, "下一步"),
        p.fg(
            paint::SUBTEXT,
            &format!("编辑它，然后 gxc ignore add {name} 追加到仓库喵~")
        )
    );
    println!();
    Ok(())
}
