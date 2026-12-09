use crate::paint::{self, Paint};
use crate::theme::{FLAVORS, is_valid_name};
use std::path::PathBuf;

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
    Clone {
        repo: String,
        dir: Option<PathBuf>,
    },
    Info {
        repo: String,
    },
    Releases {
        repo: String,
        limit: usize,
    },
    Issues {
        repo: String,
        limit: usize,
    },
    Pulls {
        repo: String,
        limit: usize,
    },
    Readme {
        repo: String,
    },
    Status {
        path: PathBuf,
    },
    Log {
        path: PathBuf,
        limit: usize,
    },
    Tags {
        path: PathBuf,
    },
    Push {
        path: PathBuf,
    },
    Config {
        action: ConfigAction,
    },
    Commits {
        repo: String,
        limit: usize,
    },
    Branches {
        repo: String,
    },
    Switch {
        branch: String,
        path: PathBuf,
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
        name: "clone",
        summary: "走加速镜像克隆仓库喵~",
        usage: &["gxt clone <owner/repo> [目录]"],
        notes: &[
            "默认克隆到当前目录下的仓库名目录喵~",
            "初始克隆走 proxy 镜像，完成后 origin 指回 GitHub 喵~",
        ],
        examples: &[
            "gxt clone ratatui/ratatui",
            "gxt clone ratatui/ratatui ~/code/ratatui",
        ],
    },
    HelpTopic {
        name: "info",
        summary: "看仓库概览喵~",
        usage: &["gxt info <owner/repo>"],
        notes: &["显示简介、星标、Fork、议题数、语言、分支、许可、更新时间和地址喵~"],
        examples: &["gxt info ratatui/ratatui"],
    },
    HelpTopic {
        name: "releases",
        summary: "列出发行版喵~",
        usage: &["gxt releases <owner/repo> [-n <条数>]"],
        notes: &["默认 20 条，最多 100 条喵~", "草稿和预发布会带彩色徽章喵~"],
        examples: &[
            "gxt releases ratatui/ratatui",
            "gxt releases ratatui/ratatui -n 5",
        ],
    },
    HelpTopic {
        name: "issues",
        summary: "列出打开的议题喵~",
        usage: &["gxt issues <owner/repo> [-n <条数>]"],
        notes: &["只列打开的议题，不含合并请求喵~"],
        examples: &["gxt issues ratatui/ratatui -n 5"],
    },
    HelpTopic {
        name: "pulls",
        summary: "列出打开的合并请求喵~",
        usage: &["gxt pulls <owner/repo> [-n <条数>]"],
        notes: &["只列打开的 PR，不含普通议题喵~"],
        examples: &["gxt pulls ratatui/ratatui -n 5"],
    },
    HelpTopic {
        name: "readme",
        summary: "直接打印 README 喵~",
        usage: &["gxt readme <owner/repo>"],
        notes: &["读取默认分支的 README 并直接打印内容喵~"],
        examples: &["gxt readme ratatui/ratatui"],
    },
    HelpTopic {
        name: "status",
        summary: "查看本地仓库状态喵~",
        usage: &["gxt status [路径]"],
        notes: &[
            "路径省略时使用当前目录喵~",
            "显示分支、上游、领先落后和改动文件喵~",
        ],
        examples: &["gxt status", "gxt status ~/code/ratatui"],
    },
    HelpTopic {
        name: "log",
        summary: "看本地最近提交喵~",
        usage: &["gxt log [路径] [-n <条数>]"],
        notes: &["默认显示 20 条提交喵~"],
        examples: &["gxt log", "gxt log . -n 50"],
    },
    HelpTopic {
        name: "tags",
        summary: "看本地标签喵~",
        usage: &["gxt tags [路径]"],
        notes: &["按 git 返回顺序显示标签和指向说明喵~"],
        examples: &["gxt tags", "gxt tags ~/code/ratatui"],
    },
    HelpTopic {
        name: "push",
        summary: "推送当前分支喵~",
        usage: &["gxt push [路径]"],
        notes: &["有上游就直接 push，没有就 push -u origin <当前分支> 喵~"],
        examples: &["gxt push"],
    },
    HelpTopic {
        name: "switch",
        summary: "切换本地分支喵~",
        usage: &["gxt switch <分支> [路径]"],
        notes: &["等价于 git switch <分支> 喵~"],
        examples: &["gxt switch main", "gxt switch dev ~/code/ratatui"],
    },
    HelpTopic {
        name: "commits",
        summary: "看远端仓库提交喵~",
        usage: &["gxt commits <owner/repo> [-n <条数>]"],
        notes: &["读取默认分支的远端提交，接口走加速喵~"],
        examples: &["gxt commits ratatui/ratatui -n 10"],
    },
    HelpTopic {
        name: "branches",
        summary: "看远端仓库分支喵~",
        usage: &["gxt branches <owner/repo>"],
        notes: &["列出远端分支和最新提交短哈希，接口走加速喵~"],
        examples: &["gxt branches ratatui/ratatui"],
    },
    HelpTopic {
        name: "config",
        summary: "查看或修改配置喵~",
        usage: &[
            "gxt config",
            "gxt config show",
            "gxt config path",
            "gxt config get <键>",
            "gxt config set <键> <值>",
        ],
        notes: &[
            "show 直接打印配置文件原文喵~",
            "get/set 支持 theme、proxy、transparent、各 TTL、路径和发行版默认值喵~",
        ],
        examples: &[
            "gxt config show",
            "gxt config get theme",
            "gxt config set theme violet",
        ],
    },
    HelpTopic {
        name: "cache",
        summary: "查看或清理缓存喵~",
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
    HelpTopic {
        name: "settings",
        summary: "打开全局设置 TUI 喵~",
        usage: &["gxt settings [--theme <主题>]"],
        notes: &["设置保存到 ~/.config/gitx-tui/config.toml 喵~"],
        examples: &["gxt settings", "gxt settings --theme violet"],
    },
];

pub fn parse<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let mut theme = None;
    let mut limit = 20;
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
            "-n" | "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "-n 后面要写条数喵~".to_string())?;
                limit = value
                    .parse::<usize>()
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or_else(|| format!("条数要写正整数喵~：{value}"))?;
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
    let path = |value: &str| PathBuf::from(value);
    let repo_arg = |command: &str, rest: &[String]| match rest {
        [repo] => repo_name(repo),
        [] => Err(format!("{command} 后面要写 owner/repo 喵~")),
        _ => Err(format!("{command} 只要一个 owner/repo 喵~")),
    };
    match positional.as_slice() {
        [] => Ok(Command::Github { theme }),
        [one] if one == "settings" => Ok(Command::Settings { theme }),
        [one, ..] if one == "settings" => Err("settings 后面不用带参数喵~".to_string()),
        [one, rest @ ..] if one == "open" => match rest {
            [repo] => Ok(Command::Open {
                repo: repo_name(repo)?,
                theme,
            }),
            [] => Err("open 后面要写 owner/repo 喵~".to_string()),
            _ => Err("open 只要一个 owner/repo 喵~".to_string()),
        },
        [one, rest @ ..] if one == "search" => Ok(Command::Search {
            query: (!rest.is_empty()).then(|| rest.join(" ")),
            theme,
        }),
        [one, rest @ ..] if one == "clone" => match rest {
            [] => Err("clone 后面要写 owner/repo 喵~".to_string()),
            [repo] => Ok(Command::Clone {
                repo: repo_name(repo)?,
                dir: None,
            }),
            [repo, dir] => Ok(Command::Clone {
                repo: repo_name(repo)?,
                dir: Some(path(dir)),
            }),
            _ => Err("clone 最多带仓库和目录两个参数喵~".to_string()),
        },
        [one, rest @ ..] if one == "info" => Ok(Command::Info {
            repo: repo_arg(one, rest)?,
        }),
        [one, rest @ ..] if one == "releases" => Ok(Command::Releases {
            repo: repo_arg(one, rest)?,
            limit,
        }),
        [one, rest @ ..] if one == "issues" => Ok(Command::Issues {
            repo: repo_arg(one, rest)?,
            limit,
        }),
        [one, rest @ ..] if one == "pulls" => Ok(Command::Pulls {
            repo: repo_arg(one, rest)?,
            limit,
        }),
        [one, rest @ ..] if one == "readme" => Ok(Command::Readme {
            repo: repo_arg(one, rest)?,
        }),
        [one] if one == "status" => Ok(Command::Status { path: path(".") }),
        [one, two] if one == "status" => Ok(Command::Status { path: path(two) }),
        [one] if one == "log" => Ok(Command::Log {
            path: path("."),
            limit,
        }),
        [one, two] if one == "log" => Ok(Command::Log {
            path: path(two),
            limit,
        }),
        [one] if one == "tags" => Ok(Command::Tags { path: path(".") }),
        [one, two] if one == "tags" => Ok(Command::Tags { path: path(two) }),
        [one] if one == "push" => Ok(Command::Push { path: path(".") }),
        [one, two] if one == "push" => Ok(Command::Push { path: path(two) }),
        [one] if one == "config" => Ok(Command::Config {
            action: ConfigAction::Summary,
        }),
        [one, two] if one == "config" => match two.as_str() {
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
        [one, two, three] if one == "config" && two == "get" => Ok(Command::Config {
            action: ConfigAction::Get(three.to_string()),
        }),
        [one, two, three, four] if one == "config" && two == "set" => Ok(Command::Config {
            action: ConfigAction::Set(three.to_string(), four.to_string()),
        }),
        [one, two] if one == "commits" => Ok(Command::Commits {
            repo: two.to_string(),
            limit,
        }),
        [one, two, three] if one == "commits" && two == "-n" => Ok(Command::Commits {
            repo: three.to_string(),
            limit,
        }),
        [one, two] if one == "branches" => Ok(Command::Branches {
            repo: two.to_string(),
        }),
        [one, two] if one == "switch" => Ok(Command::Switch {
            branch: two.to_string(),
            path: path("."),
        }),
        [one, two, three] if one == "switch" => Ok(Command::Switch {
            branch: two.to_string(),
            path: path(three),
        }),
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
        [one] if one == "doctor" => Ok(Command::Doctor),
        [one] if matches!(one.as_str(), "commits" | "branches" | "switch") => Err(format!(
            "{one} 后面还要带仓库或分支参数喵~敲 gxt --help 看看用法吧喵~"
        )),
        [one] => Ok(Command::Open {
            repo: repo_name(one)?,
            theme,
        }),
        _ => Err("不认识这个参数喵~敲 gxt --help 看看用法吧喵~".to_string()),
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
        p.dim("gxt help <命令> 看别的命令 · gxt --help 看全部喵~")
    );
}

fn print_global_help(p: Paint) {
    println!(
        "{}  {}",
        p.bold(&p.fg(
            paint::LAVENDER,
            &format!("gxt {}", env!("CARGO_PKG_VERSION")),
        )),
        p.dim("终端 GitHub 工作台喵~")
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

    section("打开");
    row("gxt [--theme <主题>]", "打开 GitHub 工作台喵~");
    row("gxt <owner/repo>", "直接打开这个仓库喵~");
    row("gxt open <owner/repo>", "同上，写全一点更清楚喵~");
    row("gxt search [关键词]", "打开搜索页，带关键词就直接搜喵~");
    row("gxt settings [--theme <主题>]", "打开全局设置 TUI 喵~");
    row("gxt clone <owner/repo> [目录]", "走加速镜像克隆仓库喵~");

    println!();
    section("本地仓库");
    row("gxt status [路径]", "查看本地仓库状态喵~");
    row("gxt log [路径] [-n <条数>]", "看最近提交喵~");
    row("gxt tags [路径]", "看标签喵~");
    row("gxt push [路径]", "推送当前分支喵~");
    row("gxt switch <分支> [路径]", "切换本地分支喵~");

    println!();
    section("远端概览");
    row("gxt info <仓库>", "仓库简介、星标和语言喵~");
    row("gxt releases <仓库> [-n <条数>]", "看发行版喵~");
    row("gxt issues <仓库> [-n <条数>]", "看打开的议题喵~");
    row("gxt pulls <仓库> [-n <条数>]", "看打开的合并请求喵~");
    row("gxt readme <仓库>", "直接打印 README 喵~");
    row("gxt commits <仓库> [-n <条数>]", "看远端仓库提交喵~");
    row("gxt branches <仓库>", "看远端仓库分支喵~");

    println!();
    section("小工具");
    row("gxt help <命令>", "查看某个子命令的详细用法喵~");
    row("gxt config show", "查看配置文件喵~");
    row("gxt config path", "配置文件在哪喵~");
    row("gxt config get <键>", "读取一项配置喵~");
    row("gxt config set <键> <值>", "修改一项配置喵~");
    row("gxt cache [stats|path|clear|prune]", "查看或清理缓存喵~");
    row("gxt doctor", "环境自检喵~");

    println!();
    section("选项");
    row("-n, --limit <条数>", "log 显示条数，默认 20 喵~");
    row(
        "--theme <主题>",
        "latte / frappe / macchiato / mocha / violet 或自定义名喵~",
    );
    row("-h, --help", "显示帮助；gxt <命令> -h 看子命令喵~");
    row("-V, --version", "显示版本喵~");

    println!();
    println!(
        "{}",
        p.dim("配置 ~/.config/gitx-tui/config.toml · 缓存 ~/.cache/gitx-tui")
    );
    println!(
        "{}",
        p.dim("键位 https://github.com/FLT18355/gitx-tui/blob/main/docs/KEYBINDINGS.md")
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
    fn parses_modes_and_theme() {
        assert!(matches!(
            parse(args(&[])).unwrap(),
            Command::Github { theme: None }
        ));
        assert!(matches!(
            parse(args(&["settings", "--theme", "latte"])).unwrap(),
            Command::Settings {
                theme: Some(theme)
            } if theme == "latte"
        ));
        assert!(parse(args(&["/tmp/demo", "--theme=mocha"])).is_err());
        assert!(matches!(
            parse(args(&["--help"])).unwrap(),
            Command::Help { topic: None }
        ));
    }

    #[test]
    fn parses_help_topics() {
        assert!(matches!(
            parse(args(&["help", "clone"])).unwrap(),
            Command::Help { topic: Some(topic) } if topic == "clone"
        ));
        assert!(matches!(
            parse(args(&["clone", "-h"])).unwrap(),
            Command::Help { topic: Some(topic) } if topic == "clone"
        ));
        assert!(matches!(
            parse(args(&["releases", "--help"])).unwrap(),
            Command::Help { topic: Some(topic) } if topic == "releases"
        ));
        assert!(matches!(
            parse(args(&["help"])).unwrap(),
            Command::Help { topic: None }
        ));
        assert!(parse(args(&["help", "nope"])).is_err());
        assert!(parse(args(&["help", "clone", "extra"])).is_err());
    }

    #[test]
    fn parses_utility_commands() {
        assert!(matches!(
            parse(args(&["status", "/tmp/demo"])).unwrap(),
            Command::Status { path } if path == std::path::Path::new("/tmp/demo")
        ));
        assert!(matches!(
            parse(args(&["log", "-n", "50"])).unwrap(),
            Command::Log { path, limit: 50 } if path == std::path::Path::new(".")
        ));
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
            parse(args(&["commits", "ratatui/ratatui", "-n", "5"])).unwrap(),
            Command::Commits { repo, limit: 5 } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["branches", "ratatui/ratatui"])).unwrap(),
            Command::Branches { repo } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["switch", "main", "/tmp/demo"])).unwrap(),
            Command::Switch { branch, path }
                if branch == "main" && path == std::path::Path::new("/tmp/demo")
        ));
    }

    #[test]
    fn parses_open_search_and_clone() {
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
        assert!(matches!(
            parse(args(&["clone", "ratatui/ratatui"])).unwrap(),
            Command::Clone { repo, dir: None } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["clone", "ratatui/ratatui", "/tmp/demo"])).unwrap(),
            Command::Clone { repo, dir: Some(dir) }
                if repo == "ratatui/ratatui" && dir == std::path::Path::new("/tmp/demo")
        ));
        assert!(parse(args(&["clone"])).is_err());
        assert!(parse(args(&["open"])).is_err());
    }

    #[test]
    fn parses_remote_overview_commands() {
        assert!(matches!(
            parse(args(&["info", "ratatui/ratatui"])).unwrap(),
            Command::Info { repo } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["releases", "ratatui/ratatui", "-n", "5"])).unwrap(),
            Command::Releases { repo, limit: 5 } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["issues", "ratatui/ratatui"])).unwrap(),
            Command::Issues { repo, limit: 20 } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["pulls", "ratatui/ratatui"])).unwrap(),
            Command::Pulls { repo, limit: 20 } if repo == "ratatui/ratatui"
        ));
        assert!(matches!(
            parse(args(&["readme", "ratatui/ratatui"])).unwrap(),
            Command::Readme { repo } if repo == "ratatui/ratatui"
        ));
        assert!(parse(args(&["info"])).is_err());
        assert!(parse(args(&["releases"])).is_err());
        assert!(parse(args(&["readme", "a/b", "extra"])).is_err());
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse(args(&["--theme", "../bad"])).is_err());
        assert!(parse(args(&["settings", "extra"])).is_err());
        assert!(parse(args(&["a", "b"])).is_err());
        assert!(parse(args(&["--wat"])).is_err());
        assert!(parse(args(&["log", "-n", "0"])).is_err());
    }
}
