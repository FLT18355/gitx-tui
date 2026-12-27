use crate::paint::{self, Paint};
use crate::theme::{FLAVORS, is_valid_name};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheAction {
    Stats,
    Path,
    Clear,
    Prune,
}

pub enum ConfigAction {
    Summary,
    Show,
    Path,
    Get(String),
    Set(String, String),
}

/// TUI 自己的入口参数喵~git 和 GitHub 操作都搬去 gxc 啦喵~
pub enum Command {
    Github {
        theme: Option<String>,
    },
    Settings {
        theme: Option<String>,
    },
    Open {
        repo: String,
        theme: Option<String>,
    },
    Search {
        query: Option<String>,
        theme: Option<String>,
    },
    Config {
        action: ConfigAction,
    },
    Cache {
        action: CacheAction,
    },
    Doctor,
    Help {
        topic: Option<String>,
    },
    Version,
}

struct HelpTopic {
    name: &'static str,
    summary: &'static str,
    usage: &'static [&'static str],
    notes: &'static [&'static str],
    examples: &'static [&'static str],
}

const HELP_TOPICS: &[HelpTopic] = &[
    HelpTopic {
        name: "github",
        summary: "打开 GitHub 工作台 TUI 喵~",
        usage: &["gxt", "gxt [--theme <主题>]", "gxt github [--theme <主题>]"],
        notes: &[
            "不写参数就直接打开 GitHub 工作台喵~",
            "支持 --theme 临时换 Catppuccin 风味喵~",
        ],
        examples: &["gxt", "gxt --theme violet"],
    },
    HelpTopic {
        name: "open",
        summary: "直接打开一个 GitHub 仓库喵~",
        usage: &["gxt <owner/repo>", "gxt open <owner/repo>"],
        notes: &[
            "支持 owner/repo、GitHub HTTPS 链接和 .git 后缀喵~",
            "打开后继续用 TUI 键位操作喵~",
        ],
        examples: &[
            "gxt ratatui/ratatui",
            "gxt open https://github.com/ratatui/ratatui",
        ],
    },
    HelpTopic {
        name: "search",
        summary: "打开 GitHub 搜索页喵~",
        usage: &["gxt search [关键词]", "gxt search --theme <主题> [关键词]"],
        notes: &[
            "不写关键词就打开空搜索页，输入后回车搜索喵~",
            "搜索请求走配置里的 proxy 加速喵~",
        ],
        examples: &["gxt search", "gxt search ratatui"],
    },
    HelpTopic {
        name: "settings",
        summary: "打开全局设置 TUI 喵~",
        usage: &["gxt settings [--theme <主题>]"],
        notes: &["设置保存到 ~/.config/gitx-tui/config.toml 喵~"],
        examples: &["gxt settings", "gxt settings --theme violet"],
    },
    HelpTopic {
        name: "config",
        summary: "读写 TUI 配置文件喵~",
        usage: &[
            "gxt config",
            "gxt config show",
            "gxt config path",
            "gxt config get <键>",
            "gxt config set <键> <值>",
        ],
        notes: &[
            "show 直接打印配置文件原文喵~",
            "get/set 支持 theme、proxy、transparent、各 TTL、路径、搜索 Fork、发行版默认值和默认页喵~",
        ],
        examples: &[
            "gxt config show",
            "gxt config get theme",
            "gxt config set theme violet",
        ],
    },
    HelpTopic {
        name: "cache",
        summary: "查看或清理 TUI 缓存喵~",
        usage: &["gxt cache [stats|path|clear|prune]"],
        notes: &[
            "stats 看文件数和占用喵~",
            "path 打印缓存目录喵~",
            "clear 全清，prune 只清 7 天前的旧缓存喵~",
        ],
        examples: &["gxt cache stats", "gxt cache prune"],
    },
    HelpTopic {
        name: "doctor",
        summary: "环境自检喵~",
        usage: &["gxt doctor"],
        notes: &["检查 git、GitHub 登录、主题、代理、配置文件与缓存喵~"],
        examples: &["gxt doctor"],
    },
];

pub fn parse<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let mut theme = None;
    let mut positional: Vec<String> = Vec::new();
    let mut help = false;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => help = true,
            "help" if positional.is_empty() => help = true,
            "-V" | "--version" | "version" => return Ok(Command::Version),
            "--theme" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--theme 后面要写主题名喵~".to_string())?;
                theme = Some(validate_theme(value)?);
            }
            _ if arg.starts_with("--theme=") => {
                let value = arg.trim_start_matches("--theme=").to_string();
                theme = Some(validate_theme(value)?);
            }
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(format!("不认识的参数：{arg}喵~敲 gxt --help 看看用法吧喵~"));
            }
            _ => positional.push(arg),
        }
    }
    if help {
        let topic = match positional.as_slice() {
            [] => None,
            [topic] => {
                let topic = topic.trim().to_ascii_lowercase();
                if !HELP_TOPICS.iter().any(|item| item.name == topic) {
                    let names = HELP_TOPICS
                        .iter()
                        .map(|item| item.name)
                        .collect::<Vec<_>>()
                        .join(" / ");
                    return Err(format!("没有这个帮助主题喵~可用：{names}"));
                }
                Some(topic)
            }
            _ => return Err("help 后面只能带一个命令名喵~".to_string()),
        };
        return Ok(Command::Help { topic });
    }
    match positional.as_slice() {
        [] => Ok(Command::Github { theme }),
        [one] if one == "github" => Ok(Command::Github { theme }),
        [one] if one == "settings" => Ok(Command::Settings { theme }),
        [one, ..] if one == "settings" => Err("settings 后面不用带参数喵~".to_string()),
        [one] if one == "open" => Err("open 后面要写 owner/repo 喵~".to_string()),
        [one, rest @ ..] if one == "open" => match rest {
            [repo] => Ok(Command::Open {
                repo: repo_name(repo)?,
                theme,
            }),
            _ => Err("open 只要一个 owner/repo 喵~".to_string()),
        },
        [one, rest @ ..] if one == "search" => Ok(Command::Search {
            query: (!rest.is_empty()).then(|| rest.join(" ")),
            theme,
        }),
        [one, rest @ ..] if one == "config" => parse_config(rest),
        [one] if one == "cache" => Ok(Command::Cache {
            action: CacheAction::Stats,
        }),
        [one, two] if one == "cache" => match two.as_str() {
            "clear" => Ok(Command::Cache {
                action: CacheAction::Clear,
            }),
            "prune" => Ok(Command::Cache {
                action: CacheAction::Prune,
            }),
            "path" => Ok(Command::Cache {
                action: CacheAction::Path,
            }),
            "stats" => Ok(Command::Cache {
                action: CacheAction::Stats,
            }),
            _ => Err(format!(
                "cache 只支持 stats / path / clear / prune 喵~：{two}"
            )),
        },
        [one, ..] if one == "cache" => Err("cache 最多带一个动作喵~".to_string()),
        [one] if one == "doctor" => Ok(Command::Doctor),
        [one, ..] if one == "doctor" => Err("doctor 不用带参数喵~".to_string()),
        [one] => Ok(Command::Open {
            repo: repo_name(one)?,
            theme,
        }),
        _ => Err("不认识这个参数喵~敲 gxt --help 看看用法吧喵~".to_string()),
    }
}

fn parse_config(rest: &[String]) -> Result<Command, String> {
    match rest {
        [] => Ok(Command::Config {
            action: ConfigAction::Summary,
        }),
        [two] => match two.as_str() {
            "show" => Ok(Command::Config {
                action: ConfigAction::Show,
            }),
            "path" => Ok(Command::Config {
                action: ConfigAction::Path,
            }),
            _ => Err(format!(
                "config 支持 show / path / get <键> / set <键> <值> 喵~：{two}"
            )),
        },
        [two, three] if two == "get" => Ok(Command::Config {
            action: ConfigAction::Get(three.to_string()),
        }),
        [two, three, four] if two == "set" => Ok(Command::Config {
            action: ConfigAction::Set(three.to_string(), four.to_string()),
        }),
        _ => Err("config 用法：show / path / get <键> / set <键> <值> 喵~".to_string()),
    }
}

fn repo_name(value: &str) -> Result<String, String> {
    crate::local::parse_repo_ref(value).map(|(full_name, _)| full_name)
}

fn validate_theme(value: String) -> Result<String, String> {
    let theme = value.trim().to_ascii_lowercase();
    if FLAVORS.contains(&theme.as_str()) || is_valid_name(&theme) {
        Ok(theme)
    } else {
        Err(format!(
            "主题名只能用字母、数字、- 和 _ 喵~内置主题：{}，自定义主题放到 ~/.config/gitx-tui/themes/<名字>.toml 喵~",
            FLAVORS.join(" / ")
        ))
    }
}

pub fn print_help(topic: Option<&str>) {
    let p = Paint::auto();
    if let Some(topic) = topic
        && let Some(topic) = HELP_TOPICS.iter().find(|item| item.name == topic)
    {
        print_topic_help(p, topic);
        return;
    }
    print_global_help(p);
}

fn print_topic_help(p: Paint, topic: &HelpTopic) {
    println!(
        "{}  {}",
        p.bold(&p.fg(paint::LAVENDER, &format!("gxt {}", topic.name))),
        p.dim(topic.summary)
    );
    println!();
    println!("{}", p.fg(paint::MAUVE, "用法"));
    for usage in topic.usage {
        println!("  {}", p.fg(paint::BLUE, usage));
    }
    println!();
    println!("{}", p.fg(paint::MAUVE, "说明"));
    for note in topic.notes {
        println!("  {}", p.fg(paint::TEXT, note));
    }
    println!();
    println!("{}", p.fg(paint::MAUVE, "示例"));
    for example in topic.examples {
        println!("  {}", p.fg(paint::SUBTEXT, example));
    }
    println!();
    println!(
        "{}",
        p.dim("git 操作请用 gxc 喵~ gxt help <命令> 看别的命令喵~")
    );
}

fn print_global_help(p: Paint) {
    println!(
        "{}  {}",
        p.bold(&p.fg(
            paint::LAVENDER,
            &format!("gxt {}", env!("CARGO_PKG_VERSION")),
        )),
        p.dim("终端 GitHub 工作台 TUI 喵~")
    );
    println!();
    let section = |title: &str| println!("{}", p.fg(paint::MAUVE, title));
    let row = |command: &str, description: &str| {
        let pad = " ".repeat(36usize.saturating_sub(crate::format::text_width(command)));
        println!(
            "  {}  {}",
            p.fg(paint::BLUE, &format!("{command}{pad}")),
            p.dim(description)
        );
    };

    section("打开 TUI");
    row("gxt [--theme <主题>]", "打开 GitHub 工作台喵~");
    row("gxt <owner/repo>", "直接打开这个仓库喵~");
    row("gxt open <owner/repo>", "同上，写全一点更清楚喵~");
    row("gxt search [关键词]", "打开搜索页，带关键词就直接搜喵~");
    row("gxt settings [--theme <主题>]", "打开全局设置 TUI 喵~");

    println!();
    section("小工具");
    row("gxt help <命令>", "查看某个子命令的详细用法喵~");
    row("gxt config show", "查看配置文件喵~");
    row("gxt config path", "配置文件在哪喵~");
    row("gxt config get <键>", "读取一项配置喵~");
    row("gxt config set <键> <值>", "修改一项配置喵~");
    row("gxt cache [stats|path|clear|prune]", "查看或清理 TUI 缓存喵~");
    row("gxt doctor", "环境自检喵~");

    println!();
    section("选项");
    row(
        "--theme <主题>",
        "latte / frappe / macchiato / mocha / violet 或自定义名喵~",
    );
    row("-h, --help", "显示帮助；gxt <命令> -h 看子命令喵~");
    row("-V, --version", "显示版本喵~");

    println!();
    println!(
        "{}",
        p.dim("git 操作搬到 gxc 啦喵~ clone / add / commit / push / pull / status / log")
    );
    println!(
        "{}",
        p.dim("配置 ~/.config/gitx-tui/config.toml · 缓存 ~/.cache/gitx-tui")
    );
}

pub fn print_version() {
    println!("gxt {}", env!("CARGO_PKG_VERSION"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_tui_modes() {
        assert!(matches!(
            parse(args(&[])).unwrap(),
            Command::Github { theme: None }
        ));
        assert!(matches!(
            parse(args(&["--theme", "violet"])).unwrap(),
            Command::Github { theme: Some(theme) } if theme == "violet"
        ));
        assert!(matches!(
            parse(args(&["github"])).unwrap(),
            Command::Github { theme: None }
        ));
        assert!(matches!(
            parse(args(&["settings"])).unwrap(),
            Command::Settings { theme: None }
        ));
        assert!(matches!(
            parse(args(&["settings", "--theme=mocha"])).unwrap(),
            Command::Settings { theme: Some(theme) } if theme == "mocha"
        ));
        assert!(parse(args(&["settings", "extra"])).is_err());
    }

    #[test]
    fn parses_help_and_version() {
        assert!(matches!(
            parse(args(&["--help"])).unwrap(),
            Command::Help { topic: None }
        ));
        assert!(matches!(
            parse(args(&["help", "open"])).unwrap(),
            Command::Help { topic: Some(topic) } if topic == "open"
        ));
        assert!(parse(args(&["help", "status"])).is_err());
        assert!(matches!(
            parse(args(&["--version"])).unwrap(),
            Command::Version
        ));
        assert!(matches!(
            parse(args(&["version"])).unwrap(),
            Command::Version
        ));
    }

    #[test]
    fn parses_open_and_search() {
        assert!(matches!(
            parse(args(&["ratatui/ratatui"])).unwrap(),
            Command::Open { repo, .. } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["https://github.com/ratatui/ratatui.git"])).unwrap(),
            Command::Open { repo, .. } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["open", "ratatui/ratatui"])).unwrap(),
            Command::Open { repo, theme: None } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["search", "ratatui", "tui"])).unwrap(),
            Command::Search {
                query: Some(query),
                theme: None
            } if query == "ratatui tui"
        ));
        assert!(matches!(
            parse(args(&["search"])).unwrap(),
            Command::Search { query: None, .. }
        ));
        assert!(parse(args(&["open"])).is_err());
    }

    #[test]
    fn parses_utility_commands() {
        assert!(matches!(
            parse(args(&["cache", "clear"])).unwrap(),
            Command::Cache {
                action: CacheAction::Clear
            }
        ));
        assert!(matches!(
            parse(args(&["cache", "prune"])).unwrap(),
            Command::Cache {
                action: CacheAction::Prune
            }
        ));
        assert!(matches!(
            parse(args(&["config", "show"])).unwrap(),
            Command::Config {
                action: ConfigAction::Show
            }
        ));
        assert!(matches!(
            parse(args(&["config", "path"])).unwrap(),
            Command::Config {
                action: ConfigAction::Path
            }
        ));
        assert!(matches!(
            parse(args(&["config", "get", "theme"])).unwrap(),
            Command::Config {
                action: ConfigAction::Get(key)
            } if key == "theme"
        ));
        assert!(matches!(
            parse(args(&["config", "set", "commit_limit", "80"])).unwrap(),
            Command::Config {
                action: ConfigAction::Set(key, value)
            } if key == "commit_limit" && value == "80"
        ));
        assert!(matches!(
            parse(args(&["doctor"])).unwrap(),
            Command::Doctor
        ));
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse(args(&["--theme", "../bad"])).is_err());
        assert!(parse(args(&["--wat"])).is_err());
        assert!(parse(args(&["a", "b"])).is_err());
        assert!(parse(args(&["status"])).is_err());
    }
}
