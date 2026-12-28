mod about;
mod config;
mod doctor;
mod download;
mod extras;
mod gh;
mod git;
mod ignore;
mod output;
mod paint;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use git::{
    accelerate, current_branch, display_path, git_at, git_status_at, has_conflicts, has_upstream,
    normalize_clone_source, remote_is_github, repo_root, url_rewrite_config,
};
use paint::Paint;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};

const CLI_VERSION: &str = "v0.1.0.cli-beta.2";
const REPO_ICON: &str = "\u{f02a6}";
const BRANCH_ICON: &str = "\u{e0a0}";
const COMMIT_ICON: &str = "\u{f417}";
const CHECK_ICON: &str = "\u{f00c}";
const CROSS_ICON: &str = "\u{f00d}";
const INFO_ICON: &str = "\u{f05a}";
const BANNER: &str = include_str!("../assets/banner.txt");

const ROOT_HELP_TEMPLATE: &str = "\
{name} {version}  {about}

用法: {usage}

{all-args}{after-help}";

const SUB_HELP_TEMPLATE: &str = "\
{about}

用法: {usage}

{all-args}{after-help}";

const AFTER_HELP: &str = "\
常用示例喵~:
  gxc clone ratatui/ratatui
  gxc ratatui/ratatui        直接把 owner/repo 当 clone 喵~
  gxc commit -m \"feat: 加点新东西喵~\"
  gxc push
  gxc pull --rebase
  gxc status
  gxc log -n 5
  gxc branch
  gxc switch main
  gxc diff --staged
  gxc tag v1.0.0 -m first-release
  gxc fetch --prune
  gxc merge dev
  gxc stash

提交历史管理喵~:
  gxc undo                 撤销最近一条提交，改动留在暂存区
  gxc undo -n 3            一次撤销最近三条提交
  gxc discard               丢掉最近一条提交和改动（会先问一声）
  gxc discard --keep -n 2   丢掉两条提交记录，改动保留
  gxc discard --all --backup 清空全部历史，先留一条备份分支
  gxc squash -n 3 -m \"feat: 合并提交\"
  gxc commit --amend --no-edit
  gxc commit --fixup <提交号>
  gxc rebase -i --autosquash HEAD~5

gitignore 喵~:
  gxc ignore                      列出内置模板和我的模板
  gxc ignore add rust node        追加到 .gitignore（不会覆盖已有内容）
  gxc ignore rust                 直接写模板名也能追加
  gxc ignore show                 看看现在忽略什么喵~
  gxc ignore remove rust          删掉 gxc 追加的模板块
  gxc ignore new my-rules         新建自定义模板喵~

GitHub 示例喵~:
  gxc workflow
  gxc runs -n 5
  gxc pr
  gxc release

下载与配置喵~:
  gxc download owner/repo
  gxc download https://example.com/file.zip -o file.zip
  gxc download owner/repo --release --list
  gxc download owner/repo --release --latest
  gxc download owner/repo --release --latest --asset <文件> --extract
  gxc download owner/repo --release --tag v1.0.0 --asset <文件> --name custom.zip --extract
  gxc config list
  gxc config set cli.download.resume off
  gxc doctor
  gxc about

短别名喵~:
  gxc st = status · gxc ci = commit · gxc cl = clone · gxc sw = switch
  gxc ud = undo · gxc dc = discard · gxc sq = squash · gxc ig = ignore · gxc dl = download
  gxc tag -n 5 只看前 5 个标签；其他子命令也能写前缀，例如 gxc stat 喵~

给 AI / 脚本喵~:
  --json 输出 {\"ok\":true,\"data\":...} 机器可读结果（clone/status/log/branch/tag/remote/diff/show/undo/discard/squash/ignore/doctor/about/config/workflow/runs/pr/issue/release/download/help）
  --no-input 禁止 git / gh 交互提问，适合无人值守
  --no-color 强制纯文本输出

加速说明喵~:
  clone 会先走 ~/.config/gitx-tui/config.toml 里的 [network] proxy 镜像，失败自动回退直连
  pull / fetch 也会顺手加速，--no-proxy 或 [cli] no_proxy 可以全程直连哦喵~";

#[derive(Parser)]
#[command(
    version = CLI_VERSION,
    propagate_version = true,
    disable_help_subcommand = true,
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Cli {
    /// 不走近路，直接连 GitHub 喵~
    #[arg(long, global = true)]
    no_proxy: bool,

    /// 输出 JSON，方便 AI 和脚本解析喵~
    #[arg(long, global = true)]
    json: bool,

    /// 禁止交互提问，适合无人值守喵~
    #[arg(long, global = true)]
    no_input: bool,

    /// 强制不要颜色喵~
    #[arg(long, global = true)]
    no_color: bool,

    /// 显示帮助喵~
    #[arg(short = 'h', long = "help", global = true, action = clap::ArgAction::Help)]
    help: Option<bool>,

    /// 显示版本喵~
    #[arg(
        short = 'V',
        long = "version",
        global = true,
        action = clap::ArgAction::Version
    )]
    version: Option<bool>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 克隆仓库，默认走加速镜像喵~
    #[command(alias = "cl")]
    Clone {
        /// 仓库地址或 owner/repo 喵~
        repository: String,
        /// 克隆到哪个目录喵~（默认当前目录下的仓库名）
        directory: Option<PathBuf>,
        /// 只克隆这个分支喵~
        #[arg(short, long)]
        branch: Option<String>,
        /// 浅克隆深度喵~
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        depth: Option<u32>,
        /// 顺便把子模块也克隆下来喵~
        #[arg(long)]
        recurse_submodules: bool,
        /// 只克隆这一个分支喵~
        #[arg(long)]
        single_branch: bool,
        /// 克隆成裸仓库喵~
        #[arg(long)]
        bare: bool,
    },
    /// 把改动放进暂存区喵~
    #[command(alias = "a")]
    Add {
        /// 把所有改动都暂存，包括删除的文件喵~
        #[arg(short = 'A', long)]
        all: bool,
        /// 只暂存已经跟踪的文件改动喵~
        #[arg(short, long)]
        update: bool,
        /// 只演习一下，不真的改暂存区喵~
        #[arg(short = 'n', long)]
        dry_run: bool,
        /// 连被忽略的文件也加进来喵~
        #[arg(short, long)]
        force: bool,
        /// 要暂存的路径，默认当前目录喵~
        paths: Vec<String>,
    },
    /// 把暂存的改动提交喵~
    #[command(alias = "ci")]
    Commit {
        /// 提交说明喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 自动把已跟踪文件的改动也暂存喵~
        #[arg(short, long)]
        all: bool,
        /// 修改上一次提交喵~
        #[arg(long)]
        amend: bool,
        /// 允许空提交喵~
        #[arg(long)]
        allow_empty: bool,
        /// 给提交加上 Signed-off-by 喵~
        #[arg(short, long)]
        signoff: bool,
        /// 提交成功后顺手推送喵~
        #[arg(long)]
        push: bool,
        /// 不自动暂存改动，只提交暂存区喵~
        #[arg(long)]
        no_add: bool,
        /// 自定义提交作者，格式 名字 <邮箱> 喵~
        #[arg(long, value_name = "AUTHOR")]
        author: Option<String>,
        /// 跳过提交前钩子喵~
        #[arg(long)]
        no_verify: bool,
        /// 打开编辑器改一下提交说明喵~
        #[arg(short, long)]
        edit: bool,
        /// 给某个提交创建一个 fixup! 提交喵~（之后配合 autosquash）
        #[arg(long, value_name = "COMMIT", conflicts_with_all = ["amend", "message"])]
        fixup: Option<String>,
        /// 给某个提交创建一个 squash! 提交喵~
        #[arg(long = "squash", value_name = "COMMIT", conflicts_with_all = ["amend", "message"])]
        squash: Option<String>,
        /// 把这次提交的作者改成自己喵~
        #[arg(long)]
        reset_author: bool,
        /// 覆盖提交时间，格式同 git 喵~
        #[arg(long, value_name = "DATE")]
        date: Option<String>,
        /// 修改提交说明时不打开编辑器喵~
        #[arg(long, conflicts_with = "edit")]
        no_edit: bool,
        /// 只自动暂存并提交这些路径喵~
        paths: Vec<String>,
    },
    /// 撤销最近几次提交，默认把改动留在暂存区喵~
    #[command(alias = "ud")]
    Undo {
        /// 撤销最近几条提交喵~
        #[arg(short = 'n', long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        count: u32,
        /// 连工作区和暂存区的改动一起丢掉喵~
        #[arg(long)]
        hard: bool,
        /// 危险操作不再问，直接执行喵~
        #[arg(short, long)]
        force: bool,
    },
    /// 丢弃提交历史喵~（最近几条或全部）
    #[command(alias = "dc")]
    Discard {
        /// 丢弃最近几条提交，默认 1 条喵~
        #[arg(short = 'n', long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        count: u32,
        /// 丢掉全部历史，把当前文件变成一个全新的初始提交喵~
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// 只丢提交记录，改动留在暂存区喵~
        #[arg(long, conflicts_with = "all")]
        keep: bool,
        /// 顺便留一条 gxc-backup-<时间> 分支当地图喵~
        #[arg(long)]
        backup: bool,
        /// 新初始提交的说明（只给 --all 用）喵~
        #[arg(short, long, value_name = "MESSAGE", requires = "all")]
        message: Option<String>,
        /// 危险操作不再问，直接执行喵~
        #[arg(short, long)]
        force: bool,
    },
    /// 把最近几次提交压成一个喵~
    #[command(alias = "sq")]
    Squash {
        /// 压缩最近几条提交，默认 2 条喵~
        #[arg(short = 'n', long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(2..))]
        count: u32,
        /// 新的提交说明喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 不打开编辑器，直接沿用合并后的说明喵~
        #[arg(long)]
        no_edit: bool,
    },
    /// 把当前分支推到远端喵~
    #[command(alias = "ps")]
    Push {
        /// 远端名字，默认自动判断喵~
        remote: Option<String>,
        /// 分支名字，默认当前分支喵~
        branch: Option<String>,
        /// 顺便设置上游分支喵~
        #[arg(short = 'u', long)]
        set_upstream: bool,
        /// 推送所有标签喵~
        #[arg(long)]
        tags: bool,
        /// 用 --force-with-lease 安全强推喵~
        #[arg(short, long)]
        force: bool,
        /// 只演习一下，不真的推送喵~
        #[arg(long)]
        dry_run: bool,
        /// 删除远端分支喵~
        #[arg(long)]
        delete: bool,
        /// 原子推送，要么全成功要么全失败喵~
        #[arg(long)]
        atomic: bool,
        /// 顺便推送跟这个提交相关的标签喵~
        #[arg(long)]
        follow_tags: bool,
    },
    /// 拉取远端更新喵~
    #[command(alias = "pl")]
    Pull {
        /// 用 rebase 方式拉取喵~
        #[arg(long, conflicts_with = "ff_only")]
        rebase: bool,
        /// 只允许快进合并喵~
        #[arg(long)]
        ff_only: bool,
        /// 拉之前自动把本地改动收起来，拉完再放回去喵~
        #[arg(long)]
        autostash: bool,
        /// 拉取时顺便清理远端已删除的分支喵~
        #[arg(long)]
        prune: bool,
    },
    /// 看本地仓库状态喵~
    #[command(alias = "st")]
    Status {
        /// 用紧凑格式显示喵~
        #[arg(short, long, visible_alias = "porcelain")]
        short: bool,
        /// 顺便列出被忽略的文件喵~
        #[arg(long)]
        ignored: bool,
        /// 只看已经暂存的改动喵~
        #[arg(long, conflicts_with = "unstaged")]
        staged: bool,
        /// 只看还没暂存的改动喵~
        #[arg(long)]
        unstaged: bool,
    },
    /// 看最近提交喵~
    #[command(alias = "lg")]
    Log {
        /// 显示几条提交喵~
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
        /// 看所有分支的提交喵~
        #[arg(long)]
        all: bool,
        /// 只看某个作者的提交喵~
        #[arg(long)]
        author: Option<String>,
        /// 按提交说明搜索喵~
        #[arg(long)]
        grep: Option<String>,
        /// 只看某个时间之后的提交喵~
        #[arg(long, value_name = "DATE")]
        since: Option<String>,
        /// 倒着从旧到新显示喵~
        #[arg(long)]
        reverse: bool,
        /// 只看合并提交喵~
        #[arg(long, conflicts_with = "no_merges")]
        merges: bool,
        /// 跳过合并提交喵~
        #[arg(long)]
        no_merges: bool,
        /// 显示分支和标签小牌子喵~
        #[arg(long)]
        decorate: bool,
    },
    /// 看本地分支、新建、删除或重命名分支喵~
    #[command(alias = "br")]
    Branch {
        /// 分支名字，不写就列出分支喵~
        name: Option<String>,
        /// 删除这个分支喵~
        #[arg(short, long)]
        delete: bool,
        /// 顺便列出远端分支喵~
        #[arg(short, long)]
        all: bool,
        /// 只看远端分支喵~
        #[arg(short, long)]
        remote: bool,
        /// 重命名分支喵~（不写原名就改当前分支）
        #[arg(short = 'm', long = "move", value_name = "NEW")]
        move_to: Option<String>,
        /// 删除或创建时强制一点喵~
        #[arg(short, long)]
        force: bool,
        /// 强制删除分支，等同 -d -f 喵~
        #[arg(short = 'D', long = "delete-force")]
        force_delete: bool,
        /// 只看已经合并的分支喵~
        #[arg(long, conflicts_with_all = ["no_merged", "contains", "remote"])]
        merged: bool,
        /// 只看还没合并的分支喵~
        #[arg(long, conflicts_with_all = ["merged", "contains", "remote"])]
        no_merged: bool,
        /// 只看包含某个提交的分支喵~
        #[arg(long, value_name = "COMMIT", conflicts_with_all = ["merged", "no_merged", "remote"])]
        contains: Option<String>,
    },
    /// 切换分支喵~
    #[command(alias = "sw")]
    Switch {
        /// 要切过去的分支名喵~
        branch: String,
        /// 分支不存在就新建再切过去喵~
        #[arg(short, long)]
        create: bool,
        /// 切到游离 HEAD，不绑分支喵~
        #[arg(long, conflicts_with = "create")]
        detach: bool,
        /// 切换时丢弃本地改动喵~
        #[arg(long, conflicts_with = "create")]
        discard_changes: bool,
        /// 新建分支时顺便跟踪远端分支喵~
        #[arg(long)]
        track: bool,
    },
    /// 看改动差异喵~
    #[command(alias = "df")]
    Diff {
        /// 只看已经暂存的改动喵~
        #[arg(long, visible_alias = "cached")]
        staged: bool,
        /// 只看改动统计喵~
        #[arg(long)]
        stat: bool,
        /// 只看改了哪些文件名喵~
        #[arg(long)]
        name_only: bool,
        /// 看每个文件是新增还是修改喵~
        #[arg(long, conflicts_with = "name_only")]
        name_status: bool,
        /// 只检查空白字符错误喵~
        #[arg(long)]
        check: bool,
        /// 忽略空白字符差异喵~
        #[arg(short = 'w', long)]
        ignore_space: bool,
        /// 只看这些路径的改动喵~
        paths: Vec<String>,
    },
    /// 初始化一个新仓库喵~
    #[command(alias = "in")]
    Init {
        /// 初始化到哪个目录，默认当前目录喵~
        directory: Option<PathBuf>,
        /// 建一个裸仓库喵~
        #[arg(long)]
        bare: bool,
        /// 初始分支名字喵~
        #[arg(short = 'b', long, value_name = "NAME")]
        initial_branch: Option<String>,
    },
    /// 拉取远端更新但不合并喵~
    #[command(alias = "fe")]
    Fetch {
        /// 远端名字，默认自动喵~
        remote: Option<String>,
        /// 清理远端已删除的分支引用喵~
        #[arg(short, long)]
        prune: bool,
        /// 拉取所有远端喵~
        #[arg(long)]
        all: bool,
        /// 顺便拉取所有标签喵~
        #[arg(long)]
        tags: bool,
        /// 只拉这么深的提交喵~
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        depth: Option<u32>,
        /// 强制更新远端引用喵~
        #[arg(short, long)]
        force: bool,
        /// 只演习一下喵~
        #[arg(long)]
        dry_run: bool,
        /// 把浅克隆展开成完整仓库喵~
        #[arg(long)]
        unshallow: bool,
    },
    /// 合并一个分支进来喵~
    #[command(alias = "mg")]
    Merge {
        /// 要合进来的分支喵~
        branch: Option<String>,
        /// 总是生成合并提交喵~
        #[arg(long)]
        no_ff: bool,
        /// 压缩成一次改动，不自动提交喵~
        #[arg(long)]
        squash: bool,
        /// 合并提交说明喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 放弃没做完的合并喵~
        #[arg(long, conflicts_with = "continue_merge")]
        abort: bool,
        /// 继续没做完的合并喵~
        #[arg(long = "continue", conflicts_with = "abort")]
        continue_merge: bool,
        /// 合并后先不自动提交喵~
        #[arg(long)]
        no_commit: bool,
        /// 允许合并没有共同历史的分支喵~
        #[arg(long)]
        allow_unrelated: bool,
    },
    /// 变基到另一个分支喵~
    #[command(alias = "rb")]
    Rebase {
        /// 要变基到的上游分支喵~
        upstream: Option<String>,
        /// 继续没做完的变基喵~
        #[arg(long = "continue", conflicts_with_all = ["abort", "skip"])]
        continue_rebase: bool,
        /// 放弃没做完的变基喵~
        #[arg(long, conflicts_with_all = ["continue_rebase", "skip"])]
        abort: bool,
        /// 跳过当前冲突提交喵~
        #[arg(long, conflicts_with_all = ["continue_rebase", "abort"])]
        skip: bool,
        /// 把提交搬到另一个新基底上喵~
        #[arg(long, value_name = "NEWBASE")]
        onto: Option<String>,
        /// 变基前自动收起本地改动喵~
        #[arg(long)]
        autostash: bool,
        /// 交互式变基喵~
        #[arg(short, long)]
        interactive: bool,
        /// 交互式变基时自动把 fixup! / squash! 排好队喵~
        #[arg(long, requires = "interactive")]
        autosquash: bool,
    },
    /// 看标签、建标签、删标签或推标签喵~
    #[command(alias = "tg")]
    Tag {
        /// 标签名字，不写就列出标签喵~
        name: Option<String>,
        /// 只显示前几个标签喵~
        #[arg(short = 'n', long, value_parser = clap::value_parser!(u32).range(1..))]
        limit: Option<u32>,
        /// 标签说明，会建带说明的标签喵~
        #[arg(short, long)]
        message: Option<String>,
        /// 删掉这个标签喵~
        #[arg(short, long)]
        delete: bool,
        /// 同名标签已存在时覆盖喵~
        #[arg(short, long)]
        force: bool,
        /// 按模式筛选标签喵~
        #[arg(short, long, num_args = 0..=1, default_missing_value = "*", value_name = "模式")]
        list: Option<String>,
        /// 只看包含某个提交的标签喵~
        #[arg(long, value_name = "COMMIT")]
        contains: Option<String>,
        /// 看远端仓库的标签喵~
        #[arg(long, num_args = 0..=1, default_missing_value = "origin", value_name = "REMOTE")]
        remote: Option<String>,
        /// 建好标签后顺便推到远端喵~
        #[arg(long)]
        push: bool,
        /// 推送标签到哪个远端，默认 origin 喵~
        #[arg(long, value_name = "REMOTE")]
        push_remote: Option<String>,
        /// 只看指向某个提交或对象的标签喵~
        #[arg(long, value_name = "COMMIT")]
        points_at: Option<String>,
        /// 只看已经合并进某个提交的标签喵~
        #[arg(long, value_name = "COMMIT")]
        merged: Option<String>,
        /// 标签列表的排序方式喵~
        #[arg(long, default_value = "-creatordate", value_name = "KEY")]
        sort: String,
    },
    /// 暂存和取回改动喵~
    #[command(alias = "sa")]
    Stash {
        #[command(subcommand)]
        command: Option<extras::StashCmd>,
    },
    /// 重置当前分支到某个提交喵~
    #[command(alias = "rst")]
    Reset {
        /// 只动提交，不改工作区和暂存区喵~
        #[arg(long, conflicts_with_all = ["mixed", "hard"])]
        soft: bool,
        /// 动提交和暂存区，不改工作区喵~
        #[arg(long, conflicts_with_all = ["soft", "hard"])]
        mixed: bool,
        /// 全部重置，危险喵~
        #[arg(long, conflicts_with_all = ["soft", "mixed"])]
        hard: bool,
        /// 保留工作区里没冲突的改动喵~
        #[arg(long)]
        keep: bool,
        /// 少说两句喵~
        #[arg(short, long)]
        quiet: bool,
        /// 只把这个路径移出暂存区喵~
        #[arg(long = "path", value_name = "PATH")]
        paths: Vec<String>,
        /// 目标提交，默认 HEAD 喵~
        target: Option<String>,
    },
    /// 恢复文件到某个提交的样子喵~
    #[command(alias = "rsc")]
    Restore {
        /// 要恢复的文件路径喵~
        paths: Vec<String>,
        /// 从暂存区恢复喵~
        #[arg(short = 'S', long)]
        staged: bool,
        /// 恢复到工作区喵~
        #[arg(short = 'W', long)]
        worktree: bool,
        /// 从指定提交恢复喵~
        #[arg(short, long)]
        source: Option<String>,
        /// 冲突时取我们这边喵~
        #[arg(long, conflicts_with = "theirs")]
        ours: bool,
        /// 冲突时取对面那边喵~
        #[arg(long)]
        theirs: bool,
        /// 冲突时重新替换冲突标记喵~
        #[arg(long)]
        merge: bool,
        /// 交互式一点点选要恢复的改动喵~
        #[arg(short, long)]
        patch: bool,
    },
    /// 看或管理远端仓库喵~
    #[command(alias = "rem")]
    Remote {
        #[command(subcommand)]
        command: Option<extras::RemoteCmd>,
    },
    /// 看某次提交或对象的详情喵~
    #[command(alias = "sh")]
    Show {
        /// 提交号或对象，默认 HEAD 喵~
        object: Option<String>,
        /// 只看改动统计喵~
        #[arg(long)]
        stat: bool,
        /// 只看改了哪些文件名喵~
        #[arg(long)]
        name_only: bool,
        /// 看每个文件是新增还是修改喵~
        #[arg(long, conflicts_with = "name_only")]
        name_status: bool,
        /// 不看改动内容喵~
        #[arg(long)]
        no_patch: bool,
        /// 只看改动汇总喵~
        #[arg(long)]
        summary: bool,
    },
    /// 撤销某次提交喵~
    #[command(alias = "rvt")]
    Revert {
        /// 要撤销的提交喵~
        commit: Option<String>,
        /// 不打开编辑器喵~
        #[arg(long)]
        no_edit: bool,
        /// 只改工作区不自动提交喵~
        #[arg(short = 'n', long)]
        no_commit: bool,
        /// 撤销合并提交时指定主线父提交喵~
        #[arg(short = 'm', long, value_name = "N")]
        mainline: Option<u32>,
        /// 继续没做完的撤销喵~
        #[arg(long = "continue", conflicts_with_all = ["abort", "skip"])]
        continue_revert: bool,
        /// 放弃没做完的撤销喵~
        #[arg(long, conflicts_with_all = ["continue_revert", "skip"])]
        abort: bool,
        /// 跳过当前提交喵~
        #[arg(long, conflicts_with_all = ["continue_revert", "abort"])]
        skip: bool,
    },
    /// 把别的提交摘过来喵~
    #[command(alias = "cp")]
    CherryPick {
        /// 要摘的提交喵~
        commits: Vec<String>,
        /// 摘过来先不提交喵~
        #[arg(short = 'n', long)]
        no_commit: bool,
        /// 继续没做完的摘樱桃喵~
        #[arg(long = "continue", conflicts_with_all = ["abort", "skip"])]
        continue_rebase: bool,
        /// 放弃没做完的摘樱桃喵~
        #[arg(long, conflicts_with_all = ["continue_rebase", "skip"])]
        abort: bool,
        /// 跳过当前提交喵~
        #[arg(long, conflicts_with_all = ["continue_rebase", "abort"])]
        skip: bool,
        /// 摘过来后打开编辑器改提交说明喵~
        #[arg(short, long)]
        edit: bool,
        /// 加上 Signed-off-by 喵~
        #[arg(short, long)]
        signoff: bool,
        /// 摘合并提交时指定主线父提交喵~
        #[arg(short = 'm', long, value_name = "N")]
        mainline: Option<u32>,
    },
    /// 删除文件并记录到暂存区喵~
    Rm {
        /// 要删的文件喵~
        paths: Vec<String>,
        /// 只从暂存区移掉，不删工作区文件喵~
        #[arg(long)]
        cached: bool,
        /// 就算暂存区有变更也强行删除喵~
        #[arg(short, long)]
        force: bool,
        /// 递归删除目录喵~
        #[arg(short, long)]
        recursive: bool,
        /// 文件不存在也不报错喵~
        #[arg(long)]
        ignore_unmatch: bool,
        /// 只演习一下不真的删喵~
        #[arg(short = 'n', long)]
        dry_run: bool,
    },
    /// 移动或重命名文件喵~
    Mv {
        /// 原路径喵~
        source: String,
        /// 新路径喵~
        destination: String,
        /// 目标存在时覆盖它喵~
        #[arg(short, long)]
        force: bool,
        /// 只演习一下不真的移动喵~
        #[arg(short = 'n', long)]
        dry_run: bool,
    },
    /// 列出工作流，或者触发一个工作流喵~
    #[command(alias = "wf")]
    Workflow {
        /// 仓库 owner/repo，不写就用当前仓库喵~
        #[arg(long)]
        repo: Option<String>,
        /// 要触发的工作流名字或文件名喵~
        #[arg(long, value_name = "NAME")]
        run: Option<String>,
        /// 触发时用哪个分支或标签喵~
        #[arg(long = "ref", value_name = "REF")]
        git_ref: Option<String>,
        /// 看某个工作流的详情喵~
        #[arg(long, value_name = "NAME")]
        view: Option<String>,
        /// 启用某个工作流喵~
        #[arg(long, value_name = "NAME")]
        enable: Option<String>,
        /// 停用某个工作流喵~
        #[arg(long, value_name = "NAME")]
        disable: Option<String>,
    },
    /// 看最近的工作流运行记录喵~
    Runs {
        /// 显示几条运行记录喵~
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
        /// 仓库 owner/repo，不写就用当前仓库喵~
        #[arg(long)]
        repo: Option<String>,
        /// 只看某个工作流的运行喵~
        #[arg(short, long)]
        workflow: Option<String>,
        /// 只看某个分支的运行喵~
        #[arg(short, long)]
        branch: Option<String>,
        /// 只看某种状态的运行喵~
        #[arg(long)]
        status_filter: Option<String>,
        /// 只看某个用户触发的运行喵~
        #[arg(long)]
        user: Option<String>,
        /// 只看某种事件触发的运行喵~
        #[arg(long)]
        event: Option<String>,
    },
    /// 看某次工作流运行的详情或日志喵~
    #[command(alias = "rn")]
    Run {
        /// 运行编号喵~
        id: String,
        /// 直接打印日志喵~
        #[arg(long)]
        log: bool,
        /// 只打印失败步骤的日志喵~
        #[arg(long, conflicts_with = "log")]
        log_failed: bool,
        /// 只看某个任务的详情喵~
        #[arg(long, value_name = "JOB")]
        job: Option<String>,
        /// 实时盯着这次运行看喵~
        #[arg(long)]
        watch: bool,
    },
    /// 列出拉取请求喵~
    Pr {
        /// 仓库 owner/repo，不写就用当前仓库喵~
        #[arg(long)]
        repo: Option<String>,
        /// 显示几条喵~
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
        /// 状态筛选喵~
        #[arg(long, value_enum, default_value_t = gh::PrState::Open)]
        state: gh::PrState,
        /// 只看某个作者提的 PR 喵~
        #[arg(long, value_name = "LOGIN")]
        author: Option<String>,
        /// 只看带某个标签的 PR 喵~
        #[arg(short, long, value_name = "LABEL")]
        label: Option<String>,
        /// 只看合向某个分支的 PR 喵~
        #[arg(long, value_name = "BRANCH")]
        base: Option<String>,
    },
    /// 列出议题喵~
    #[command(alias = "is")]
    Issue {
        /// 仓库 owner/repo，不写就用当前仓库喵~
        #[arg(long)]
        repo: Option<String>,
        /// 显示几条喵~
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
        /// 状态筛选喵~
        #[arg(long, value_enum, default_value_t = gh::IssueState::Open)]
        state: gh::IssueState,
        /// 只看某个作者提的议题喵~
        #[arg(long, value_name = "LOGIN")]
        author: Option<String>,
        /// 只看带某个标签的议题喵~
        #[arg(short, long, value_name = "LABEL")]
        label: Option<String>,
        /// 只看指派给某个人的议题喵~
        #[arg(long, value_name = "LOGIN")]
        assignee: Option<String>,
    },
    /// 列出发布版本喵~
    #[command(alias = "rel")]
    Release {
        /// 仓库 owner/repo，不写就用当前仓库喵~
        #[arg(long)]
        repo: Option<String>,
        /// 显示几条喵~
        #[arg(short = 'n', long, default_value_t = 5)]
        limit: usize,
        /// 不要草稿版本喵~
        #[arg(long)]
        exclude_drafts: bool,
        /// 不要预发布版本喵~
        #[arg(long)]
        exclude_prereleases: bool,
        /// 排序方式 asc 或 desc 喵~
        #[arg(long, value_name = "ORDER")]
        order: Option<String>,
    },
    /// 显示 gxc 和 gitx-tui 的小名片喵~
    About,
    /// 检查 git / gh / 配置环境喵~
    #[command(alias = "doc")]
    Doctor,
    /// 查看或修改 gxc 配置喵~
    #[command(alias = "cfg")]
    Config {
        #[command(subcommand)]
        command: Option<config::ConfigCmd>,
    },
    /// 加速下载文件或 GitHub 仓库源码包喵~
    #[command(alias = "dl")]
    Download {
        /// 下载链接，或者 owner/repo 下载仓库源码 zip 喵~
        source: String,
        /// 保存到哪个文件或目录喵~
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// 下载仓库源码包时用哪个分支喵~
        #[arg(short, long)]
        branch: Option<String>,
        /// 已经存在同名文件时覆盖它喵~
        #[arg(short, long)]
        force: bool,
        /// 不恢复旧的 .part 文件，重新下载喵~
        #[arg(long)]
        restart: bool,
        /// 从仓库的 Release 里挑一个文件下载喵~
        #[arg(long, conflicts_with = "branch")]
        release: bool,
        /// 直接指定 Release 标签，不用上下选喵~
        #[arg(long, value_name = "TAG", requires = "release")]
        tag: Option<String>,
        /// 直接按名字挑 Release 文件，不用上下选喵~
        #[arg(long, value_name = "NAME", requires = "release")]
        asset: Option<String>,
        /// 只列出 Release 版本或文件，不下载喵~
        #[arg(long, requires = "release", conflicts_with_all = ["asset", "latest"])]
        list: bool,
        /// 直接选最新的 Release 喵~
        #[arg(long, requires = "release", conflicts_with = "tag")]
        latest: bool,
        /// 列 Release / 选最新版时连预发布一起看喵~
        #[arg(long = "include-prereleases", visible_alias = "pre")]
        include_prereleases: bool,
        /// 列 Release 时最多看几条喵~
        #[arg(long, value_name = "N", requires = "release", value_parser = clap::value_parser!(u32).range(1..=100))]
        release_limit: Option<u32>,
        /// 换个文件名保存喵~
        #[arg(long, value_name = "FILE")]
        name: Option<String>,
        /// 下载完自动解压 zip / tar.* 喵~
        #[arg(long)]
        extract: bool,
        /// 这次下载临时用这个加速镜像喵~
        #[arg(long, value_name = "URL")]
        proxy: Option<String>,
    },
    /// 管理 .gitignore 模板喵~
    #[command(alias = "ig")]
    Ignore {
        #[command(subcommand)]
        command: Option<ignore::IgnoreCmd>,
    },
    /// 显示帮助喵~
    Help {
        /// 想看哪个子命令的帮助喵~
        command: Option<String>,
    },
    /// 直接写 owner/repo 就当 clone 喵~
    #[command(external_subcommand)]
    External(Vec<String>),
}

fn clap_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::BrightMagenta.on_default().effects(Effects::BOLD))
        .usage(AnsiColor::BrightMagenta.on_default().effects(Effects::BOLD))
        .literal(AnsiColor::BrightCyan.on_default().effects(Effects::BOLD))
        .placeholder(AnsiColor::Magenta.on_default())
        .error(AnsiColor::BrightRed.on_default().effects(Effects::BOLD))
        .valid(AnsiColor::BrightGreen.on_default())
        .invalid(AnsiColor::BrightYellow.on_default())
}

fn polish_help(mut command: clap::Command, root: bool) -> clap::Command {
    let template = if root {
        ROOT_HELP_TEMPLATE
    } else {
        SUB_HELP_TEMPLATE
    };
    let mut positional_order = 0usize;
    command = command
        .help_template(template)
        .subcommand_help_heading("命令")
        .mut_args(|arg| {
            if arg.is_positional() {
                positional_order += 1;
                arg.help_heading("参数").display_order(positional_order)
            } else {
                arg.help_heading("选项")
            }
        });
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect();
    for name in names {
        command = command.mut_subcommand(name, |sub| polish_help(sub, false));
    }
    command
}

fn styled_command() -> clap::Command {
    let command = Cli::command()
        .version(CLI_VERSION)
        .styles(clap_styles())
        .infer_subcommands(true)
        .after_help(AFTER_HELP)
        .about("带加速的 git 小帮手喵~ 基础 git 操作 + 工作流 / PR / 发布版本喵~");
    polish_help(command, true)
}

fn print_home() {
    let p = Paint::auto();
    const BANNER_COLORS: [&str; 6] = [
        paint::LAVENDER,
        paint::LAVENDER,
        paint::MAUVE,
        paint::MAUVE,
        paint::PEACH,
        paint::PEACH,
    ];
    println!();
    for (index, line) in BANNER.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let color = BANNER_COLORS.get(index).copied().unwrap_or(paint::MAUVE);
        println!("  {}", p.fg(color, line));
    }
    println!();
    println!(
        "  {}  {}",
        p.bold("加速 Git & GitHub 小帮手"),
        p.dim(CLI_VERSION)
    );
    if let Ok(root) = repo_root()
        && let Ok(branch) = current_branch(&root)
    {
        println!(
            "  {}  {}  {}",
            p.fg(paint::OVERLAY, "当前仓库"),
            p.fg(paint::TEXT, &display_path(&root)),
            p.fg(paint::MAUVE, &format!("{BRANCH_ICON} {branch}"))
        );
    }
    println!();
    println!("  {}", p.fg(paint::MAUVE, "▎常用命令"));
    println!();
    for (name, description) in [
        ("clone", "克隆仓库，自动走加速镜像"),
        ("commit", "暂存全部改动并提交"),
        ("undo", "撤销最近提交，改动留着"),
        ("discard", "丢弃提交历史，可先备份"),
        ("squash", "把最近几次提交压成一个"),
        ("ignore", "管理 .gitignore 模板"),
        ("push", "把当前分支推到远端"),
        ("download", "下载文件、源码包或 Release"),
        ("about", "看看这个项目的小名片"),
    ] {
        println!(
            "    {}  {}",
            p.fg(paint::LAVENDER, &format!("{name:<9}")),
            p.fg(paint::TEXT, description)
        );
    }
    println!();
    println!(
        "  {}  {}  ·  {}  ·  {}",
        p.fg(paint::OVERLAY, "更多"),
        p.fg(paint::SUBTEXT, "gxc -h 查看完整帮助"),
        p.fg(paint::SUBTEXT, "gxc config list 查看配置"),
        p.fg(paint::SUBTEXT, "--no-proxy 全程直连")
    );
    println!();
}

fn main() -> ExitCode {
    let command = styled_command();
    if std::env::args_os().len() == 1 {
        print_home();
        return ExitCode::SUCCESS;
    }
    let mut command = command;
    let matches = command.clone().get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => error.format(&mut command).exit(),
    };
    output::configure(cli.json, cli.no_input, cli.no_color);
    if cli.json && !json_supported(&cli.command) {
        output::error(
            "这个子命令暂时还不支持 --json 喵~支持 clone/status/log/branch/tag/remote/diff/show/undo/discard/squash/ignore/doctor/about/config/workflow/runs/pr/issue/release/download/help",
        );
        return ExitCode::FAILURE;
    }
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if output::json_mode() {
                output::error(&error);
            } else {
                let p = Paint::auto();
                eprintln!(
                    "\n  {} {}",
                    p.fg(paint::RED, CROSS_ICON),
                    p.fg(paint::RED, &error)
                );
                if let Some(tip) = error_tip(&error) {
                    eprintln!(
                        "  {} {}",
                        p.fg(paint::YELLOW, INFO_ICON),
                        p.fg(paint::SUBTEXT, tip)
                    );
                }
            }
            ExitCode::FAILURE
        }
    }
}

fn json_supported(command: &Commands) -> bool {
    matches!(
        command,
        Commands::Clone { .. }
            | Commands::Status { .. }
            | Commands::Log { .. }
            | Commands::Branch { .. }
            | Commands::Tag { .. }
            | Commands::Remote { .. }
            | Commands::Diff { .. }
            | Commands::Show { .. }
            | Commands::Doctor
            | Commands::About
            | Commands::External { .. }
            | Commands::Ignore { .. }
            | Commands::Undo { .. }
            | Commands::Discard { .. }
            | Commands::Squash { .. }
            | Commands::Workflow { .. }
            | Commands::Runs { .. }
            | Commands::Pr { .. }
            | Commands::Issue { .. }
            | Commands::Release { .. }
            | Commands::Download { .. }
            | Commands::Config { .. }
            | Commands::Help { .. }
    )
}

fn error_tip(error: &str) -> Option<&'static str> {
    let text = error.to_ascii_lowercase();
    if text.contains("author identity unknown")
        || text.contains("please tell me who you are")
        || text.contains("empty ident name")
        || text.contains("unable to auto-detect email")
    {
        Some(
            "先配置 git 身份喵~运行 git config --global user.name \"你的名字\" 和 git config --global user.email \"你的邮箱\"",
        )
    } else if text.contains("permission denied (publickey)")
        || text.contains("could not read from remote repository")
        || text.contains("host key verification failed")
    {
        Some(
            "SSH / 远端连接没成功喵~检查 ssh -T git@github.com，或者运行 gh auth login 看看登录状态喵~",
        )
    } else if text.contains("no upstream branch") || text.contains("has no upstream branch") {
        Some("这个分支还没有上游喵~用 gxc push -u origin <分支名> 设置一下喵~")
    } else if text.contains("conflict") || text.contains("冲突") {
        Some("遇到冲突啦喵~打开冲突文件解决后 gxc add 再继续；想放弃就用命令的 --abort 喵~")
    } else if text.contains("not a git repository") || text.contains("不是 git 仓库") {
        Some("先 cd 到 git 仓库里喵~还没有仓库的话可以 gxc clone owner/repo 克隆一个喵~")
    } else if text.contains("gh auth login")
        || text.contains("not logged into")
        || text.contains("to get started with github cli")
    {
        Some("GitHub CLI 还没登录喵~运行 gh auth login 登录一下就好啦喵~")
    } else if text.contains("pathspec") || text.contains("did not match any file") {
        Some("路径好像没对上喵~先用 gxc status 看看文件路径，或者检查一下拼写喵~")
    } else if text.contains("timed out")
        || text.contains("failed to connect")
        || text.contains("dns error")
        || text.contains("connection refused")
    {
        Some("网络好像有点卡喵~可以试一下加 --no-proxy 直连，或者运行 gxc doctor 检查配置喵~")
    } else {
        None
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let runtime = config::RuntimeConfig::load();
    let no_proxy = cli.no_proxy || runtime.no_proxy;
    match cli.command {
        Commands::Clone {
            repository,
            directory,
            branch,
            depth,
            recurse_submodules,
            single_branch,
            bare,
        } => clone_repo(
            &repository,
            directory.as_deref(),
            branch.as_deref(),
            depth,
            recurse_submodules,
            single_branch,
            bare,
            no_proxy,
        ),
        Commands::Add {
            all,
            update,
            dry_run,
            force,
            paths,
        } => add_paths(all, update, dry_run, force, &paths),
        Commands::Commit {
            message,
            all,
            amend,
            allow_empty,
            signoff,
            push,
            no_add,
            author,
            no_verify,
            edit,
            fixup,
            squash,
            reset_author,
            date,
            no_edit,
            paths,
        } => commit_changes(
            message.as_deref(),
            all,
            amend,
            allow_empty,
            signoff,
            no_add,
            author.as_deref(),
            no_verify,
            edit,
            fixup.as_deref(),
            squash.as_deref(),
            reset_author,
            date.as_deref(),
            no_edit,
            push,
            &paths,
        )
        .and_then(|()| {
            if push {
                push_branch(None, None, false, false, false, false, false, false, false)
            } else {
                Ok(())
            }
        }),
        Commands::Undo { count, hard, force } => extras::undo(count, hard, force),
        Commands::Discard {
            count,
            all,
            keep,
            backup,
            message,
            force,
        } => extras::discard(count, all, keep, backup, message.as_deref(), force),
        Commands::Squash {
            count,
            message,
            no_edit,
        } => extras::squash(count, message.as_deref(), no_edit),
        Commands::Push {
            remote,
            branch,
            set_upstream,
            tags,
            force,
            dry_run,
            delete,
            atomic,
            follow_tags,
        } => push_branch(
            remote.as_deref(),
            branch.as_deref(),
            set_upstream,
            tags,
            force,
            dry_run,
            delete,
            atomic,
            follow_tags,
        ),
        Commands::Pull {
            rebase,
            ff_only,
            autostash,
            prune,
        } => pull_changes(rebase, ff_only, autostash, prune, no_proxy),
        Commands::Status {
            short,
            ignored,
            staged,
            unstaged,
        } => show_status(short, ignored, staged, unstaged),
        Commands::Log {
            limit,
            all,
            author,
            grep,
            since,
            reverse,
            merges,
            no_merges,
            decorate,
        } => show_log(
            limit,
            all,
            author.as_deref(),
            grep.as_deref(),
            since.as_deref(),
            reverse,
            merges,
            no_merges,
            decorate,
        ),
        Commands::Branch {
            name,
            delete,
            all,
            remote,
            move_to,
            force,
            force_delete,
            merged,
            no_merged,
            contains,
        } => branch_cmd(
            name.as_deref(),
            delete || force_delete,
            all,
            remote,
            move_to.as_deref(),
            force || force_delete,
            merged,
            no_merged,
            contains.as_deref(),
        ),
        Commands::Switch {
            branch,
            create,
            detach,
            discard_changes,
            track,
        } => switch_branch(&branch, create, detach, discard_changes, track),
        Commands::Diff {
            staged,
            stat,
            name_only,
            name_status,
            check,
            ignore_space,
            paths,
        } => show_diff(
            staged,
            stat,
            name_only,
            name_status,
            check,
            ignore_space,
            &paths,
        ),
        Commands::Init {
            directory,
            bare,
            initial_branch,
        } => extras::init(directory.as_deref(), bare, initial_branch.as_deref()),
        Commands::Fetch {
            remote,
            prune,
            all,
            tags,
            depth,
            force,
            dry_run,
            unshallow,
        } => extras::fetch(
            remote.as_deref(),
            prune,
            all,
            tags,
            depth,
            force,
            dry_run,
            unshallow,
            no_proxy,
        ),
        Commands::Merge {
            branch,
            no_ff,
            squash,
            message,
            abort,
            continue_merge,
            no_commit,
            allow_unrelated,
        } => extras::merge(
            branch.as_deref(),
            no_ff,
            squash,
            message.as_deref(),
            abort,
            continue_merge,
            no_commit,
            allow_unrelated,
        ),
        Commands::Rebase {
            upstream,
            continue_rebase,
            abort,
            skip,
            onto,
            autostash,
            interactive,
            autosquash,
        } => extras::rebase(
            upstream.as_deref(),
            continue_rebase,
            abort,
            skip,
            onto.as_deref(),
            autostash,
            interactive,
            autosquash,
        ),
        Commands::Tag {
            name,
            limit,
            message,
            delete,
            force,
            list,
            contains,
            remote,
            push,
            push_remote,
            points_at,
            merged,
            sort,
        } => extras::tag(
            name.as_deref(),
            message.as_deref(),
            delete,
            force,
            list.as_deref(),
            contains.as_deref(),
            remote.as_deref(),
            push,
            push_remote.as_deref(),
            points_at.as_deref(),
            merged.as_deref(),
            limit.map(|value| value as usize),
            &sort,
        ),
        Commands::Stash { command } => extras::stash(command),
        Commands::Reset {
            soft,
            mixed,
            hard,
            keep,
            quiet,
            paths,
            target,
        } => extras::reset(soft, mixed, hard, keep, quiet, &paths, target.as_deref()),
        Commands::Restore {
            paths,
            staged,
            worktree,
            source,
            ours,
            theirs,
            merge,
            patch,
        } => extras::restore(
            &paths,
            staged,
            worktree,
            source.as_deref(),
            ours,
            theirs,
            merge,
            patch,
        ),
        Commands::Remote { command } => extras::remote(command),
        Commands::Show {
            object,
            stat,
            name_only,
            name_status,
            no_patch,
            summary,
        } => extras::show(
            object.as_deref(),
            stat,
            name_only,
            name_status,
            no_patch,
            summary,
        ),
        Commands::Revert {
            commit,
            no_edit,
            no_commit,
            mainline,
            continue_revert,
            abort,
            skip,
        } => extras::revert(
            commit.as_deref(),
            no_edit,
            no_commit,
            mainline,
            continue_revert,
            abort,
            skip,
        ),
        Commands::CherryPick {
            commits,
            no_commit,
            continue_rebase,
            abort,
            skip,
            edit,
            signoff,
            mainline,
        } => extras::cherry_pick(
            &commits,
            no_commit,
            continue_rebase,
            abort,
            skip,
            edit,
            signoff,
            mainline,
        ),
        Commands::Rm {
            paths,
            cached,
            force,
            recursive,
            ignore_unmatch,
            dry_run,
        } => extras::remove(&paths, cached, force, recursive, ignore_unmatch, dry_run),
        Commands::Mv {
            source,
            destination,
            force,
            dry_run,
        } => extras::mv(&source, &destination, force, dry_run),
        Commands::Workflow {
            repo,
            run,
            git_ref,
            view,
            enable,
            disable,
        } => gh::workflow(
            repo.as_deref(),
            run.as_deref(),
            git_ref.as_deref(),
            view.as_deref(),
            enable.as_deref(),
            disable.as_deref(),
        ),
        Commands::Runs {
            limit,
            repo,
            workflow,
            branch,
            status_filter,
            user,
            event,
        } => gh::runs(
            limit,
            repo.as_deref(),
            workflow.as_deref(),
            branch.as_deref(),
            status_filter.as_deref(),
            user.as_deref(),
            event.as_deref(),
        ),
        Commands::Run {
            id,
            log,
            log_failed,
            job,
            watch,
        } => gh::run_view(&id, log, log_failed, job.as_deref(), watch),
        Commands::Pr {
            repo,
            limit,
            state,
            author,
            label,
            base,
        } => gh::prs(
            limit,
            repo.as_deref(),
            state,
            author.as_deref(),
            label.as_deref(),
            base.as_deref(),
        ),
        Commands::Issue {
            repo,
            limit,
            state,
            author,
            label,
            assignee,
        } => gh::issues(
            limit,
            repo.as_deref(),
            state,
            author.as_deref(),
            label.as_deref(),
            assignee.as_deref(),
        ),
        Commands::Release {
            repo,
            limit,
            exclude_drafts,
            exclude_prereleases,
            order,
        } => gh::releases(
            limit,
            repo.as_deref(),
            exclude_drafts,
            exclude_prereleases,
            order.as_deref(),
        ),
        Commands::About => about::run(),
        Commands::Doctor => doctor::run(),
        Commands::Config { command } => config::run(command),
        Commands::Download {
            source,
            output,
            branch,
            force,
            restart,
            release,
            tag,
            asset,
            list,
            latest,
            include_prereleases,
            release_limit,
            name,
            extract,
            proxy,
        } => {
            if list {
                download::list_release(
                    &source,
                    tag.as_deref(),
                    release_limit.map(|value| value as usize),
                    include_prereleases,
                )
            } else if release {
                download::download_release(
                    &source,
                    output.as_deref(),
                    tag.as_deref(),
                    asset.as_deref(),
                    latest,
                    include_prereleases,
                    release_limit.map(|value| value as usize),
                    name.as_deref(),
                    extract,
                    force,
                    restart,
                    no_proxy,
                    proxy.as_deref(),
                )
            } else {
                download::run(
                    &source,
                    output.as_deref(),
                    branch.as_deref(),
                    name.as_deref(),
                    extract,
                    force,
                    restart,
                    no_proxy,
                    proxy.as_deref(),
                )
            }
        }
        Commands::Ignore { command } => ignore::run(command),
        Commands::Help { command } => show_help(command.as_deref()),
        Commands::External(args) => external_clone(args, no_proxy),
    }
}

/// `gxc owner/repo [目录]` 的小近路喵~ 直接当 clone 用，顺便认识 --depth / --branch 喵~
fn external_clone(args: Vec<String>, mut no_proxy: bool) -> Result<(), String> {
    let mut positional: Vec<String> = Vec::new();
    let mut depth: Option<u32> = None;
    let mut branch: Option<String> = None;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--no-proxy" => no_proxy = true,
            "--depth" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--depth 后面要写层数喵~".to_string())?;
                let parsed = value
                    .parse::<u32>()
                    .map_err(|_| format!("--depth 要写正整数喵~：{value}"))?;
                if parsed == 0 {
                    return Err("--depth 要大于 0 喵~".to_string());
                }
                depth = Some(parsed);
            }
            "-b" | "--branch" => {
                branch = Some(
                    iter.next()
                        .ok_or_else(|| "--branch 后面要写分支名喵~".to_string())?,
                );
            }
            _ if arg.starts_with('-') => {
                return Err(format!(
                    "直接克隆只认识 --depth <层数> / -b <分支> / --no-proxy 喵~不认识这个参数：{arg}"
                ));
            }
            _ => positional.push(arg),
        }
    }
    match positional.as_slice() {
        [repository] => clone_repo(
            repository,
            None,
            branch.as_deref(),
            depth,
            false,
            false,
            false,
            no_proxy,
        ),
        [repository, directory] => clone_repo(
            repository,
            Some(Path::new(directory)),
            branch.as_deref(),
            depth,
            false,
            false,
            false,
            no_proxy,
        ),
        [] => Err("直接克隆要写仓库喵~例如 gxc ratatui/ratatui 喵~".to_string()),
        _ => Err("直接克隆最多带一个目录喵~例如 gxc ratatui/ratatui my-ratatui 喵~".to_string()),
    }
}

fn show_help(topic: Option<&str>) -> Result<(), String> {
    let mut command = styled_command();
    if output::json_mode() {
        if let Some(name) = topic {
            let Some(sub) = command.find_subcommand_mut(name) else {
                return Err(format!(
                    "没有 {name} 这个命令喵~敲 gxc --help 看看所有用法吧喵~"
                ));
            };
            let mut sub = sub.clone();
            let args: Vec<serde_json::Value> = sub
                .get_arguments()
                .map(|arg| {
                    json!({
                        "id": arg.get_id().to_string(),
                        "short": arg.get_short().map(|ch| ch.to_string()),
                        "long": arg.get_long(),
                        "help": arg.get_help().map(|help| help.to_string()).unwrap_or_default(),
                        "required": arg.is_required_set(),
                        "positional": arg.is_positional(),
                    })
                })
                .collect();
            let usage = sub
                .render_usage()
                .to_string()
                .replacen("Usage: ", "Usage: gxc ", 1);
            output::success(json!({
                "name": sub.get_name(),
                "about": sub.get_about().map(|about| about.to_string()).unwrap_or_default(),
                "aliases": sub.get_all_aliases().collect::<Vec<_>>(),
                "usage": usage,
                "arguments": args,
            }));
            return Ok(());
        }
        let commands: Vec<serde_json::Value> = command
            .get_subcommands()
            .filter(|sub| !sub.is_hide_set())
            .map(|sub| {
                let mut sub = sub.clone();
                let usage = sub
                    .render_usage()
                    .to_string()
                    .replacen("Usage: ", "Usage: gxc ", 1);
                json!({
                    "name": sub.get_name(),
                    "about": sub.get_about().map(|about| about.to_string()).unwrap_or_default(),
                    "aliases": sub.get_all_aliases().collect::<Vec<_>>(),
                    "usage": usage,
                })
            })
            .collect();
        output::success(json!({
            "name": "gxc",
            "version": CLI_VERSION,
            "commands": commands,
        }));
        return Ok(());
    }
    match topic {
        Some(name) => match command.find_subcommand_mut(name) {
            Some(sub) => {
                sub.print_long_help()
                    .map_err(|err| format!("帮助打印不出来喵~：{err}"))?;
            }
            None => {
                return Err(format!(
                    "没有 {name} 这个命令喵~敲 gxc --help 看看所有用法吧喵~"
                ));
            }
        },
        None => {
            command
                .print_long_help()
                .map_err(|err| format!("帮助打印不出来喵~：{err}"))?;
        }
    }
    println!();
    Ok(())
}

pub(crate) fn load_proxy() -> String {
    config::load_proxy()
}

pub(crate) fn expand_tilde(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if text == "~"
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home);
    }
    if let Some(rest) = text.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    path.to_path_buf()
}

fn clone_repo(
    raw: &str,
    directory: Option<&Path>,
    branch: Option<&str>,
    depth: Option<u32>,
    recurse_submodules: bool,
    single_branch: bool,
    bare: bool,
    no_proxy: bool,
) -> Result<(), String> {
    let (full_name, direct) = normalize_clone_source(raw)?;
    let name = full_name.rsplit('/').next().unwrap_or("repo").to_string();
    let target = match directory {
        Some(path) => expand_tilde(path),
        None => {
            let cli_cfg = config::RuntimeConfig::load();
            let base = if cli_cfg.clone_dir.trim().is_empty() {
                std::env::current_dir().map_err(|err| format!("找不到当前目录喵~：{err}"))?
            } else {
                let dir = expand_tilde(Path::new(&cli_cfg.clone_dir));
                std::fs::create_dir_all(&dir)
                    .map_err(|err| format!("克隆目录建不出来喵~：{err}"))?;
                dir
            };
            base.join(&name)
        }
    };
    if target.exists() {
        if !target.is_dir() {
            return Err(format!("{} 已经有个文件占着啦喵~", display_path(&target)));
        }
        let not_empty = std::fs::read_dir(&target)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if not_empty {
            return Err(format!(
                "{} 不是空目录喵~换个地方吧喵~",
                display_path(&target)
            ));
        }
    }
    let proxy = load_proxy();
    let can_proxy =
        !no_proxy && !proxy.trim().is_empty() && direct.starts_with("https://github.com/");
    let accelerated = accelerate(&proxy, &direct);
    let use_proxy = can_proxy && accelerated != direct;
    let json_mode = output::json_mode();
    let p = Paint::auto();
    if !json_mode {
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, REPO_ICON),
        p.bold("gxc clone")
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "仓库"),
        p.fg(paint::TEXT, &full_name)
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "来源"),
        p.fg(
            paint::GREEN,
            if use_proxy {
                "加速镜像"
            } else if direct.starts_with("https://github.com/") {
                "直连 GitHub"
            } else {
                "直连"
            }
        )
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "位置"),
        p.fg(paint::SUBTEXT, &display_path(&target))
    );
    if let Some(branch) = branch {
        println!(
            "  {}  {}",
            p.fg(paint::OVERLAY, "分支"),
            p.fg(paint::LAVENDER, branch)
        );
    }
    if let Some(depth) = depth {
        println!(
            "  {}  {} 层",
            p.fg(paint::OVERLAY, "深度"),
            p.fg(paint::YELLOW, &depth.to_string())
        );
    }
    println!();
    }

    let existed_empty = target.exists();
    let mut used_proxy = false;
    let mut result = if use_proxy {
        used_proxy = true;
        clone_command(
            &accelerated,
            &target,
            branch,
            depth,
            recurse_submodules,
            single_branch,
            bare,
        )
    } else {
        clone_command(
            &direct,
            &target,
            branch,
            depth,
            recurse_submodules,
            single_branch,
            bare,
        )
    };
    if result.is_err() && use_proxy {
        cleanup_failed_clone(&target, existed_empty);
        if !json_mode {
            println!();
            println!(
                "  {} 加速镜像没拉下来，换直连再试一次喵~",
                p.fg(paint::YELLOW, BRANCH_ICON)
            );
        }
        used_proxy = false;
        result = clone_command(
            &direct,
            &target,
            branch,
            depth,
            recurse_submodules,
            single_branch,
            bare,
        );
    }
    result?;
    if used_proxy {
        let _ = git_at(
            Some(&target),
            &[],
            &["remote", "set-url", "origin", &direct],
        );
    }
    if json_mode {
        output::success(json!({
            "action": "clone",
            "repository": full_name,
            "path": target.display().to_string(),
            "branch": branch,
            "depth": depth,
            "bare": bare,
            "proxy": used_proxy,
        }));
        return Ok(());
    }
    println!();
    println!("  {} 克隆完成喵~", p.fg(paint::GREEN, CHECK_ICON));
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "位置"),
        p.fg(paint::TEXT, &display_path(&target))
    );
    if bare {
        println!(
            "  {} {}",
            p.fg(paint::OVERLAY, "下一步"),
            p.fg(
                paint::SUBTEXT,
                "这是一个裸仓库喵~可以把它当远端用，或者 gxc clone <路径> 克隆工作副本喵~"
            )
        );
    } else {
        println!(
            "  {} {}",
            p.fg(paint::OVERLAY, "下一步"),
            p.fg(
                paint::SUBTEXT,
                format!(
                    "cd \"{}\" && gxc status 看看仓库状态喵~",
                    display_path(&target)
                )
                .as_str()
            )
        );
    }
    Ok(())
}

fn clone_command(
    url: &str,
    target: &Path,
    branch: Option<&str>,
    depth: Option<u32>,
    recurse_submodules: bool,
    single_branch: bool,
    bare: bool,
) -> Result<(), String> {
    let mut command = std::process::Command::new("git");
    if output::json_mode() {
        command.args(["clone", "--quiet"]);
    } else {
        command.args(["clone", "--progress"]);
    }
    if let Some(branch) = branch {
        command.args(["--branch", branch]);
    }
    if let Some(depth) = depth {
        command.args(["--depth", &depth.to_string()]);
    }
    if recurse_submodules {
        command.arg("--recurse-submodules");
    }
    if single_branch {
        command.arg("--single-branch");
    }
    if bare {
        command.arg("--bare");
    }
    command.arg("--").arg(url).arg(target);
    if output::no_input() {
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("GIT_PAGER", "cat")
            .env("GIT_ASKPASS", "true")
            .stdin(Stdio::null());
    }
    let status = command
        .status()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(match status.code() {
            Some(code) => format!("git clone 没成功喵~（退出码 {code}）"),
            None => "git clone 被信号中断了喵~".to_string(),
        })
    }
}

fn cleanup_failed_clone(target: &Path, existed_empty: bool) {
    if target.exists() {
        let _ = std::fs::remove_dir_all(target);
    }
    if existed_empty {
        let _ = std::fs::create_dir_all(target);
    }
}

fn add_paths(
    all: bool,
    update: bool,
    dry_run: bool,
    force: bool,
    paths: &[String],
) -> Result<(), String> {
    let root = repo_root()?;
    let targets: Vec<String> = if paths.is_empty() {
        if all || update {
            Vec::new()
        } else {
            vec![".".to_string()]
        }
    } else {
        paths.to_vec()
    };
    let mut args: Vec<String> = vec!["add".to_string()];
    if all {
        args.push("-A".to_string());
    } else if update {
        args.push("-u".to_string());
    }
    if dry_run {
        args.push("--dry-run".to_string());
    }
    if force {
        args.push("-f".to_string());
    }
    if !targets.is_empty() {
        args.push("--".to_string());
        args.extend(targets);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let added = git_at(Some(&root), &[], &refs)?;
    if dry_run {
        let p = Paint::auto();
        println!();
        println!(
            "  {} {} {}",
            p.fg(paint::MAUVE, REPO_ICON),
            p.bold("gxc add"),
            p.dim("（演习）")
        );
        if added.trim().is_empty() {
            println!("  {}", p.dim("没有可暂存的改动喵~"));
        } else {
            for line in added.lines() {
                println!("  {}", p.fg(paint::TEXT, line));
            }
        }
        return Ok(());
    }
    let staged =
        git_at(Some(&root), &[], &["diff", "--cached", "--name-status"]).unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!("  {} {}", p.fg(paint::MAUVE, REPO_ICON), p.bold("gxc add"));
    println!();
    let mut count = 0usize;
    for line in staged.lines() {
        if line.trim().is_empty() {
            continue;
        }
        count += 1;
        let mut parts = line.splitn(2, '\t');
        let code = parts.next().unwrap_or("M").chars().next().unwrap_or('M');
        let path = parts.next().unwrap_or("").trim();
        let color = status_color(code);
        println!(
            "  {}  {}",
            p.fg(color, &format!("{code}")),
            p.fg(paint::TEXT, path)
        );
    }
    if count == 0 {
        println!("  {}", p.dim("没有新暂存的改动喵~"));
    } else {
        println!();
        println!(
            "  {} 暂存了 {} 个文件喵~",
            p.fg(paint::GREEN, CHECK_ICON),
            count
        );
        println!(
            "  {} {}",
            p.fg(paint::OVERLAY, "下一步"),
            p.fg(paint::SUBTEXT, "gxc commit -m \"说明\" 提交它们喵~")
        );
    }
    Ok(())
}

fn commit_changes(
    message: Option<&str>,
    all: bool,
    amend: bool,
    allow_empty: bool,
    signoff: bool,
    no_add: bool,
    author: Option<&str>,
    no_verify: bool,
    edit: bool,
    fixup: Option<&str>,
    squash: Option<&str>,
    reset_author: bool,
    date: Option<&str>,
    no_edit: bool,
    will_push: bool,
    paths: &[String],
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    if !no_add {
        // 不用先 add 啦喵~ 提交前自动把所有改动放进暂存区喵~
        let mut add_args: Vec<String> = vec!["add".to_string(), "-A".to_string(), "--".to_string()];
        if paths.is_empty() {
            add_args.push(".".to_string());
        } else {
            add_args.extend(paths.iter().cloned());
        }
        let add_refs: Vec<&str> = add_args.iter().map(String::as_str).collect();
        git_at(Some(&root), &[], &add_refs)?;
        println!();
        println!(
            "  {} 已经自动把改动都暂存好啦喵~",
            p.fg(paint::GREEN, CHECK_ICON)
        );
    }
    let mut args: Vec<String> = vec!["commit".to_string()];
    if let Some(message) = message {
        args.push("-m".to_string());
        args.push(message.to_string());
    } else if amend && !no_edit {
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
    if signoff {
        args.push("--signoff".to_string());
    }
    if let Some(author) = author {
        args.push("--author".to_string());
        args.push(author.to_string());
    }
    if no_verify {
        args.push("--no-verify".to_string());
    }
    if edit {
        args.push("--edit".to_string());
    }
    if no_edit {
        args.push("--no-edit".to_string());
    }
    if let Some(fixup) = fixup {
        args.push(format!("--fixup={fixup}"));
    }
    if let Some(squash) = squash {
        args.push(format!("--squash={squash}"));
    }
    if reset_author {
        args.push("--reset-author".to_string());
    }
    if let Some(date) = date {
        args.push(format!("--date={date}"));
    }
    if !paths.is_empty() {
        args.push("--".to_string());
        args.extend(paths.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if no_add {
        println!();
    }
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold("gxc commit")
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    println!();
    println!("  {} 提交好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    if let Ok(info) = git_at(Some(&root), &[], &["log", "-1", "--pretty=format:%h%x1f%s"]) {
        if let Some((hash, subject)) = info.trim().split_once('\u{1f}') {
            println!(
                "  {} {}  {}",
                p.fg(paint::OVERLAY, "提交"),
                p.fg(paint::MAUVE, hash),
                p.fg(paint::TEXT, subject)
            );
        }
    }
    if !will_push {
        println!(
            "  {} {}",
            p.fg(paint::OVERLAY, "下一步"),
            p.fg(
                paint::SUBTEXT,
                "gxc push 推到远端，或者 gxc log -n 3 看看提交记录喵~"
            )
        );
    }
    Ok(())
}

fn push_branch(
    remote: Option<&str>,
    branch: Option<&str>,
    set_upstream: bool,
    tags: bool,
    force: bool,
    dry_run: bool,
    delete: bool,
    atomic: bool,
    follow_tags: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let current = current_branch(&root)?;
    let mut args: Vec<String> = vec!["push".to_string()];
    if force {
        args.push("--force-with-lease".to_string());
    }
    if dry_run {
        args.push("--dry-run".to_string());
    }
    if atomic {
        args.push("--atomic".to_string());
    }
    if follow_tags {
        args.push("--follow-tags".to_string());
    }
    let mut display_remote = "origin".to_string();
    let mut display_branch = current.clone();
    if delete {
        let remote_name = remote.unwrap_or("origin").to_string();
        let branch_name = branch.unwrap_or(current.as_str()).to_string();
        display_remote = remote_name.clone();
        display_branch = branch_name.clone();
        args.push(remote_name);
        args.push("--delete".to_string());
        args.push(branch_name);
    } else if tags {
        display_remote = remote.unwrap_or("origin").to_string();
        display_branch = "所有标签".to_string();
        args.push(display_remote.clone());
        args.push("--tags".to_string());
    } else {
        match (remote, branch) {
            (Some(remote), Some(branch)) => {
                if set_upstream {
                    args.push("-u".to_string());
                }
                args.push(remote.to_string());
                args.push(branch.to_string());
                display_remote = remote.to_string();
                display_branch = branch.to_string();
            }
            (Some(remote), None) => {
                args.push(remote.to_string());
                args.push(current.clone());
                display_remote = remote.to_string();
            }
            (None, Some(branch)) => {
                args.push("origin".to_string());
                args.push(branch.to_string());
                display_branch = branch.to_string();
            }
            (None, None) => {
                if has_upstream(&root) {
                    args.push("origin".to_string());
                    args.push(current.clone());
                    let upstream = git_at(
                        Some(&root),
                        &[],
                        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
                    )
                    .unwrap_or_default();
                    if let Some((remote, branch)) = upstream.trim().split_once('/') {
                        display_remote = remote.to_string();
                        display_branch = branch.to_string();
                    }
                } else {
                    args.push("-u".to_string());
                    args.push("origin".to_string());
                    args.push(current.clone());
                }
            }
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold("gxc push")
    );
    println!(
        "  {}  {} {} {}",
        p.fg(paint::OVERLAY, "目标"),
        p.fg(paint::LAVENDER, &display_branch),
        p.dim("->"),
        p.fg(paint::LAVENDER, &display_remote)
    );
    println!();
    git_status_at(Some(&root), &[], &refs)?;
    println!();
    println!("  {} 推送好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    Ok(())
}

fn pull_changes(
    rebase: bool,
    ff_only: bool,
    autostash: bool,
    prune: bool,
    no_proxy: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let proxy = load_proxy();
    let configs = if no_proxy || !remote_is_github(&root) {
        Vec::new()
    } else {
        url_rewrite_config(&proxy)
    };
    let mut args: Vec<String> = vec!["pull".to_string()];
    if rebase {
        args.push("--rebase".to_string());
    }
    if ff_only {
        args.push("--ff-only".to_string());
    }
    if autostash {
        args.push("--autostash".to_string());
    }
    if prune {
        args.push("--prune".to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold("gxc pull")
    );
    println!(
        "  {}  {}",
        p.fg(paint::OVERLAY, "加速"),
        p.fg(
            paint::GREEN,
            if configs.is_empty() {
                "直连"
            } else {
                "走加速镜像"
            }
        )
    );
    println!();
    let accelerated = git_status_at(Some(&root), &configs, &refs);
    if accelerated.is_err() && !configs.is_empty() && !has_conflicts(&root) {
        println!();
        println!(
            "  {} 加速通道没成功，换直连再拉一次喵~",
            p.fg(paint::YELLOW, BRANCH_ICON)
        );
        println!();
        git_status_at(Some(&root), &[], &refs)?;
    } else {
        accelerated?;
    }
    println!();
    println!("  {} 拉取好啦喵~", p.fg(paint::GREEN, CHECK_ICON));
    Ok(())
}

#[derive(Clone)]
struct StatusEntry {
    index: char,
    worktree: char,
    path: String,
}

fn parse_status(raw: &str) -> (String, String, Option<u64>, Option<u64>, Vec<StatusEntry>) {
    let mut branch = String::new();
    let mut tracking = String::new();
    let mut ahead = None;
    let mut behind = None;
    let mut entries = Vec::new();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let (left, extra) = match rest.split_once(" [") {
                Some((left, extra)) => (left, Some(extra.trim_end_matches(']'))),
                None => (rest, None),
            };
            if let Some((_, after)) = left.split_once("...") {
                branch = left
                    .split_once("...")
                    .map(|(a, _)| a.to_string())
                    .unwrap_or_default();
                if branch == "HEAD" {
                    branch = "游离 HEAD".to_string();
                }
                tracking = left
                    .split_once("...")
                    .map(|(_, b)| b.to_string())
                    .unwrap_or_default();
                let _ = after;
            } else if let Some(name) = left.strip_prefix("No commits yet on ") {
                branch = name.to_string();
            } else {
                branch = left.to_string();
            }
            if let Some(extra) = extra {
                for part in extra.split(',') {
                    let part = part.trim();
                    if let Some(value) = part.strip_prefix("ahead ") {
                        ahead = value.trim().parse().ok();
                    } else if let Some(value) = part.strip_prefix("behind ") {
                        behind = value.trim().parse().ok();
                    }
                }
            }
            continue;
        }
        let mut chars = line.chars();
        let index = chars.next().unwrap_or(' ');
        let worktree = chars.next().unwrap_or(' ');
        let path = line.chars().skip(3).collect::<String>();
        if path.is_empty() {
            continue;
        }
        entries.push(StatusEntry {
            index,
            worktree,
            path,
        });
    }
    (branch, tracking, ahead, behind, entries)
}

fn status_color(code: char) -> &'static str {
    match code {
        'A' => paint::GREEN,
        'M' | 'T' => paint::YELLOW,
        'D' => paint::RED,
        'R' | 'C' => paint::BLUE,
        'U' => paint::PEACH,
        '?' => paint::MAUVE,
        _ => paint::OVERLAY,
    }
}

fn show_status(
    short: bool,
    ignored: bool,
    staged_only: bool,
    unstaged_only: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let mut args = vec!["status", "--porcelain=v1", "-b"];
    if ignored {
        args.push("--ignored");
    }
    let raw = git_at(Some(&root), &[], &args)?;
    let (branch, tracking, ahead, behind, mut entries) = parse_status(&raw);
    if staged_only {
        entries.retain(|e| e.index != ' ' && e.index != '?' && e.index != '!');
    } else if unstaged_only {
        entries.retain(|e| e.worktree != ' ' && e.worktree != '?' && e.worktree != '!');
    }
    if output::json_mode() {
        let files: Vec<serde_json::Value> = entries
            .iter()
            .map(|entry| {
                let untracked = entry.index == '?';
                let ignored = entry.index == '!';
                let staged = !untracked && !ignored && entry.index != ' ';
                let unstaged = !untracked && !ignored && entry.worktree != ' ';
                json!({
                    "path": entry.path,
                    "index": entry.index.to_string(),
                    "worktree": entry.worktree.to_string(),
                    "staged": staged,
                    "unstaged": unstaged,
                    "untracked": untracked,
                    "ignored": ignored,
                })
            })
            .collect();
        output::success(json!({
            "repository": root.display().to_string(),
            "branch": if branch.is_empty() { "HEAD" } else { branch.as_str() },
            "tracking": tracking,
            "ahead": ahead,
            "behind": behind,
            "clean": entries.is_empty(),
            "files": files,
        }));
        return Ok(());
    }
    let p = Paint::auto();
    if short {
        for entry in &entries {
            let label = if entry.index == '?' && entry.worktree == '?' {
                "??".to_string()
            } else {
                format!("{}{}", entry.index, entry.worktree)
            };
            let color = if entry.index == '?' {
                paint::MAUVE
            } else if entry.index == '!' {
                paint::OVERLAY
            } else if entry.index != ' ' {
                status_color(entry.index)
            } else {
                status_color(entry.worktree)
            };
            println!("{} {}", p.fg(color, &label), p.fg(paint::TEXT, &entry.path));
        }
        return Ok(());
    }
    println!();
    println!(
        "  {}  {}  {} {}",
        p.fg(paint::MAUVE, REPO_ICON),
        p.bold(&display_path(&root)),
        p.fg(paint::LAVENDER, BRANCH_ICON),
        p.fg(
            paint::LAVENDER,
            if branch.is_empty() { "HEAD" } else { &branch }
        )
    );
    let mut track = Vec::new();
    if !tracking.is_empty() {
        track.push(p.fg(paint::SUBTEXT, &format!("-> {tracking}")));
    }
    if let Some(ahead) = ahead {
        track.push(p.fg(paint::GREEN, &format!("↑{ahead}")));
    }
    if let Some(behind) = behind {
        track.push(p.fg(paint::YELLOW, &format!("↓{behind}")));
    }
    if track.is_empty() && !tracking.is_empty() {
        track.push(p.fg(paint::GREEN, "同步"));
    }
    if !track.is_empty() {
        println!("     {}", track.join(" · "));
    }
    if entries.is_empty() {
        println!();
        println!("  {} 工作区干干净净喵~", p.fg(paint::GREEN, CHECK_ICON));
        return Ok(());
    }
    let staged: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.index != ' ' && entry.index != '?' && entry.index != '!')
        .collect();
    let unstaged: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| {
            entry.worktree != ' '
                && entry.worktree != '?'
                && entry.worktree != '!'
                && entry.index != '?'
                && entry.index != '!'
        })
        .collect();
    let untracked: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.index == '?' && entry.worktree == '?')
        .collect();
    let ignored_files: Vec<&StatusEntry> = entries
        .iter()
        .filter(|entry| entry.index == '!' && entry.worktree == '!')
        .collect();
    let section = |title: &str, color: &str| {
        println!();
        println!("  {}", p.fg(color, title));
    };
    if !staged.is_empty() {
        section("已暂存", paint::GREEN);
        for entry in staged {
            println!(
                "    {}  {}",
                p.fg(status_color(entry.index), &entry.index.to_string()),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    if !unstaged.is_empty() {
        section("未暂存", paint::YELLOW);
        for entry in unstaged {
            println!(
                "    {}  {}",
                p.fg(status_color(entry.worktree), &entry.worktree.to_string()),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    if !untracked.is_empty() {
        section("未跟踪", paint::MAUVE);
        for entry in untracked {
            println!(
                "    {}  {}",
                p.fg(paint::MAUVE, "??"),
                p.fg(paint::TEXT, &entry.path)
            );
        }
    }
    if !ignored_files.is_empty() {
        section("已忽略", paint::OVERLAY);
        for entry in ignored_files {
            println!(
                "    {}  {}",
                p.fg(paint::OVERLAY, "!!"),
                p.fg(paint::SUBTEXT, &entry.path)
            );
        }
    }
    Ok(())
}

fn show_log(
    limit: usize,
    all: bool,
    author: Option<&str>,
    grep: Option<&str>,
    since: Option<&str>,
    reverse: bool,
    merges: bool,
    no_merges: bool,
    decorate: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let limit = limit.max(1);
    let limit_text = limit.to_string();
    let pretty = if decorate {
        "--pretty=format:%H%x1f%h%x1f%an%x1f%ar%x1f%s%x1f%d"
    } else {
        "--pretty=format:%H%x1f%h%x1f%an%x1f%ar%x1f%s"
    };
    let mut args: Vec<String> = vec![
        "log".to_string(),
        "-n".to_string(),
        limit_text,
        "--date=relative".to_string(),
        pretty.to_string(),
    ];
    if all {
        args.push("--all".to_string());
    }
    if let Some(author) = author {
        args.push(format!("--author={author}"));
    }
    if let Some(grep) = grep {
        args.push(format!("--grep={grep}"));
    }
    if let Some(since) = since {
        args.push(format!("--since={since}"));
    }
    if reverse {
        args.push("--reverse".to_string());
    }
    if merges {
        args.push("--merges".to_string());
    }
    if no_merges {
        args.push("--no-merges".to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let raw = match git_at(Some(&root), &[], &refs) {
        Ok(raw) => raw,
        Err(error)
            if error.contains("does not have any commits")
                || error.contains("unknown revision")
                || error.contains("your current branch")
                || error.contains("bad default revision") =>
        {
            if output::json_mode() {
                let branch = current_branch(&root).unwrap_or_else(|_| "HEAD".to_string());
                output::success(json!({
                    "repository": root.display().to_string(),
                    "branch": branch,
                    "commits": [],
                }));
                return Ok(());
            }
            let p = Paint::auto();
            println!();
            println!("  {}", p.dim("还没有任何提交喵~"));
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let branch = current_branch(&root).unwrap_or_else(|_| "HEAD".to_string());
    if output::json_mode() {
        let commits: Vec<serde_json::Value> = raw
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let mut fields = line.split('\u{1f}');
                let full_hash = fields.next().unwrap_or("");
                let hash = fields.next().unwrap_or("");
                let author = fields.next().unwrap_or("");
                let when = fields.next().unwrap_or("");
                let subject = fields.next().unwrap_or("");
                let refs = fields.next().unwrap_or("").trim();
                json!({
                    "hash": full_hash,
                    "short_hash": hash,
                    "author": author,
                    "date": when,
                    "subject": subject,
                    "refs": refs,
                })
            })
            .collect();
        output::success(json!({
            "repository": root.display().to_string(),
            "branch": branch,
            "commits": commits,
        }));
        return Ok(());
    }
    let p = Paint::auto();
    println!();
    println!(
        "  {}  {}  {} {}",
        p.fg(paint::MAUVE, COMMIT_ICON),
        p.bold(&display_path(&root)),
        p.fg(paint::LAVENDER, BRANCH_ICON),
        p.fg(paint::LAVENDER, &branch)
    );
    println!();
    let mut count = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\u{1f}');
        let _full_hash = fields.next().unwrap_or("");
        let hash = fields.next().unwrap_or("");
        let author = fields.next().unwrap_or("");
        let when = fields.next().unwrap_or("");
        let subject = fields.next().unwrap_or("");
        let refs = fields.next().unwrap_or("").trim();
        count += 1;
        if decorate && !refs.is_empty() {
            println!(
                "  {}  {}  {}\n        {}",
                p.fg(paint::YELLOW, hash),
                p.fg(paint::TEXT, subject),
                p.dim(&format!("{author} · {when}")),
                p.fg(paint::LAVENDER, refs)
            );
        } else {
            println!(
                "  {}  {}  {}",
                p.fg(paint::YELLOW, hash),
                p.fg(paint::TEXT, subject),
                p.dim(&format!("{author} · {when}"))
            );
        }
    }
    if count == 0 {
        println!("  {}", p.dim("还没有任何提交喵~"));
    }
    Ok(())
}

fn branch_cmd(
    name: Option<&str>,
    delete: bool,
    all: bool,
    remote: bool,
    move_to: Option<&str>,
    force: bool,
    merged: bool,
    no_merged: bool,
    contains: Option<&str>,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    if let Some(new_name) = move_to {
        let mut args: Vec<String> = vec!["branch".to_string()];
        args.push(if force {
            "-M".to_string()
        } else {
            "-m".to_string()
        });
        if let Some(name) = name {
            args.push(name.to_string());
        }
        args.push(new_name.to_string());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        git_at(Some(&root), &[], &refs)?;
        if output::json_mode() {
            output::success(json!({
                "action": "rename",
                "branch": name.unwrap_or("HEAD"),
                "to": new_name,
            }));
        } else {
            println!();
            println!(
                "  {} 分支重命名成 {} 啦喵~",
                p.fg(paint::GREEN, CHECK_ICON),
                p.fg(paint::LAVENDER, new_name)
            );
        }
        return Ok(());
    }
    if delete {
        let Some(name) = name else {
            return Err("要删哪个分支呀喵~写个分支名嘛喵~".to_string());
        };
        let del_flag = if force { "-D" } else { "-d" };
        git_at(Some(&root), &[], &["branch", del_flag, name])?;
        if output::json_mode() {
            output::success(json!({ "action": "delete", "branch": name }));
        } else {
            println!();
            println!(
                "  {} 删掉分支 {} 啦喵~",
                p.fg(paint::GREEN, CHECK_ICON),
                p.fg(paint::LAVENDER, name)
            );
        }
        return Ok(());
    }
    if let Some(name) = name {
        let mut args = vec!["branch".to_string()];
        if force {
            args.push("-f".to_string());
        }
        args.push(name.to_string());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        git_at(Some(&root), &[], &refs)?;
        if output::json_mode() {
            output::success(json!({ "action": "create", "branch": name }));
        } else {
            println!();
            println!(
                "  {} 新建分支 {} 啦喵~用 gxc switch {} 切过去哦喵~",
                p.fg(paint::GREEN, CHECK_ICON),
                p.fg(paint::LAVENDER, name),
                name
            );
        }
        return Ok(());
    }
    let mut args: Vec<String> = vec![
        "branch".to_string(),
        "--format=%(HEAD)%00%(refname:short)%00%(upstream:short)%00%(objectname:short)".to_string(),
    ];
    if all {
        args.insert(1, "--all".to_string());
    } else if remote {
        args.insert(1, "--remotes".to_string());
    }
    if merged {
        args.push("--merged".to_string());
    }
    if no_merged {
        args.push("--no-merged".to_string());
    }
    if let Some(commit) = contains {
        args.push("--contains".to_string());
        args.push(commit.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let raw = git_at(Some(&root), &[], &refs)?;
    if output::json_mode() {
        let branches: Vec<serde_json::Value> = raw
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let mut fields = line.split('\0');
                let head = fields.next().unwrap_or("");
                let name = fields.next().unwrap_or("");
                let upstream = fields.next().unwrap_or("");
                let hash = fields.next().unwrap_or("");
                json!({
                    "name": name,
                    "current": head.trim() == "*",
                    "upstream": upstream,
                    "hash": hash,
                })
            })
            .collect();
        output::success(json!({
            "repository": root.display().to_string(),
            "branches": branches,
        }));
        return Ok(());
    }
    println!();
    println!(
        "  {}  {} 的分支",
        p.fg(paint::MAUVE, BRANCH_ICON),
        p.bold(&display_path(&root))
    );
    println!();
    let mut count = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\0');
        let head = fields.next().unwrap_or("");
        let name = fields.next().unwrap_or("");
        let upstream = fields.next().unwrap_or("");
        let hash = fields.next().unwrap_or("");
        let current = head.trim() == "*";
        count += 1;
        let mark = if current {
            p.fg(paint::GREEN, "*")
        } else {
            p.dim(" ")
        };
        let mut detail = vec![p.fg(paint::YELLOW, hash)];
        if !upstream.is_empty() {
            detail.push(p.fg(paint::SUBTEXT, &format!("-> {upstream}")));
        }
        println!(
            "  {} {}  {}",
            mark,
            p.fg(
                if current {
                    paint::LAVENDER
                } else {
                    paint::TEXT
                },
                name
            ),
            p.dim(&detail.join(" "))
        );
    }
    if count == 0 {
        println!("  {}", p.dim("还没有分支喵~"));
    }
    Ok(())
}

fn switch_branch(
    branch: &str,
    create: bool,
    detach: bool,
    discard_changes: bool,
    track: bool,
) -> Result<(), String> {
    let root = repo_root()?;
    let p = Paint::auto();
    let mut args: Vec<String> = vec!["switch".to_string()];
    if discard_changes {
        args.push("--discard-changes".to_string());
    }
    if track {
        if branch.contains('/') {
            // 已经是 origin/分支 这种写法啦喵~
            args.push("--track".to_string());
            args.push(branch.to_string());
        } else {
            let remotes = git_at(
                Some(&root),
                &[],
                &["for-each-ref", "--format=%(refname:short)", "refs/remotes"],
            )
            .unwrap_or_default();
            let suffix = format!("/{branch}");
            let Some(target) = remotes
                .lines()
                .map(str::trim)
                .find(|reference| reference.ends_with(&suffix) && !reference.ends_with("/HEAD"))
            else {
                return Err(format!("远端没有找到 {branch} 分支喵~"));
            };
            args.push("-c".to_string());
            args.push(branch.to_string());
            args.push("--track".to_string());
            args.push(target.to_string());
        }
    } else if create {
        args.push("-c".to_string());
        args.push(branch.to_string());
    } else if detach {
        args.push("--detach".to_string());
        args.push(branch.to_string());
    } else {
        args.push(branch.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git_at(Some(&root), &[], &refs)?;
    println!();
    println!(
        "  {} 切到 {} 分支啦喵~",
        p.fg(paint::GREEN, CHECK_ICON),
        p.fg(paint::LAVENDER, branch)
    );
    Ok(())
}

fn show_diff(
    staged: bool,
    stat: bool,
    name_only: bool,
    name_status: bool,
    check: bool,
    ignore_space: bool,
    paths: &[String],
) -> Result<(), String> {
    let root = repo_root()?;
    let mut args: Vec<String> = vec!["diff".to_string()];
    if staged {
        args.push("--staged".to_string());
    }
    if stat {
        args.push("--stat".to_string());
    }
    if name_only {
        args.push("--name-only".to_string());
    }
    if name_status {
        args.push("--name-status".to_string());
    }
    if check {
        args.push("--check".to_string());
    }
    if ignore_space {
        args.push("-w".to_string());
    }
    if !paths.is_empty() {
        args.push("--".to_string());
        args.extend(paths.iter().cloned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if output::json_mode() {
        let raw = git_at(Some(&root), &[], &refs)?;
        let mut data = json!({
            "repository": root.display().to_string(),
            "staged": staged,
            "stat": stat,
            "name_only": name_only,
            "name_status": name_status,
            "check": check,
            "ignore_space": ignore_space,
        });
        if name_only {
            let files: Vec<&str> = raw.lines().filter(|line| !line.trim().is_empty()).collect();
            data["files"] = json!(files);
        } else if name_status {
            let files: Vec<serde_json::Value> = raw
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| {
                    let mut parts = line.splitn(2, '\t');
                    json!({
                        "status": parts.next().unwrap_or(""),
                        "path": parts.next().unwrap_or(""),
                    })
                })
                .collect();
            data["files"] = json!(files);
        } else {
            data["output"] = json!(raw);
        }
        output::success(data);
        return Ok(());
    }
    git_status_at(Some(&root), &[], &refs)
}
