use crate::api::{ApiClient, SOCIAL_DETAIL_CHUNK};
use crate::cache::{Cache, CacheEntry, CacheStats, STALE_CACHE_SECS, now_epoch, search_key};
use crate::config::{
    Config, DownloadRecord, Paths, StarFolder, StarFoldersFile, normalize_repo_full_name,
};
use crate::format::{self, base64};
use crate::icons;
use crate::local::{self, LocalClone};
use crate::model::{
    Branch, Commit, CommitDetail, CompareResult, FileContent, Gist, Issue, IssueComment,
    IssueState, IssueTimelineEvent, LanguageStat, Notification, Org, PullFile, PullRequestLink,
    RateLimit, ReadmeContent, Release, ReleaseAsset, Repo, RepoSort, SearchResponse, SearchSort,
    StarSort, Tag, TreeEntry, TreeResponse, TrendingPeriod, User, UserSearchResponse, UserSort,
    Workflow, WorkflowRun, key_part, sort_commits_by_date,
};
use crate::theme::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::text::Line;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

pub const LANGUAGE_OVERLAY_ANIM_MS: f32 = 180.0;
/// 所有悬浮窗共用的开启动效时长喵~
pub const OVERLAY_ANIM_MS: f32 = 170.0;
/// Fork 列表一次要 50 个，滚到底再要下一页喵~
pub const FORKS_PER_PAGE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Repositories,
    Starred,
    /// 收藏夹管理页：整屏管理收藏夹和归类喵~
    StarFolders,
    Search,
    Trending,
    Account,
    Notifications,
    Settings,
    Insights,
    Repo,
    Profile,
    Actions,
    /// 工作流运行详情：整屏看任务和步骤喵~
    ActionRunDetail,
    /// 任务日志：整屏读一次任务的全部输出喵~
    ActionJobLog,
    Issues,
    Commits,
    /// 提交详情：整屏看说明和改动文件，不再是浮窗喵~
    CommitDetail,
    /// 改动文件差异：整屏看某个文件的 diff 喵~
    CommitFile,
    ReleaseDetail,
    Tags,
    Branches,
    IssueDetail,
    Gists,
    Compare,
    Files,
    Network,
    Forks,
    /// 某个用户的星标仓库：整屏慢慢逛喵~
    UserStars,
    /// 仓库星标者名单：整屏看谁点了星星喵~
    Stargazers,
    /// 仓库总统计：全屏看一个仓库的语言占比和一堆小数字喵~
    RepoStats,
    /// 缓存管理：整屏看每个缓存分组和文件，顺手清理喵~
    Cache,
    LocalClones,
}

impl Page {
    pub fn nav_index(self) -> Option<usize> {
        match self {
            Self::Home => Some(0),
            Self::Repositories => Some(1),
            Self::Starred => Some(2),
            Self::Search => Some(3),
            Self::Account => Some(4),
            Self::Notifications => Some(5),
            Self::Trending => Some(6),
            Self::Gists => Some(7),
            Self::LocalClones => Some(8),
            Self::Repo
            | Self::Profile
            | Self::Actions
            | Self::ActionRunDetail
            | Self::ActionJobLog
            | Self::Issues
            | Self::Commits
            | Self::CommitDetail
            | Self::CommitFile
            | Self::ReleaseDetail
            | Self::Tags
            | Self::Branches
            | Self::IssueDetail
            | Self::Compare
            | Self::Files
            | Self::Network
            | Self::Forks
            | Self::UserStars
            | Self::Stargazers
            | Self::StarFolders
            | Self::RepoStats
            | Self::Cache
            | Self::Settings
            | Self::Insights => None,
        }
    }

    pub fn from_nav(index: usize) -> Self {
        match index {
            1 => Self::Repositories,
            2 => Self::Starred,
            3 => Self::Search,
            4 => Self::Account,
            5 => Self::Notifications,
            6 => Self::Trending,
            7 => Self::Gists,
            8 => Self::LocalClones,
            9 => Self::Insights,
            _ => Self::Home,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "首页喵~",
            Self::Repositories => "人家的仓库喵~",
            Self::Starred => "星星收藏喵~",
            Self::StarFolders => "收藏夹喵~",
            Self::Search => "找仓库喵~",
            Self::Trending => "热门仓库喵~",
            Self::Account => "账号喵~",
            Self::Notifications => "通知喵~",
            Self::Settings => "设置喵~",
            Self::Insights => "数据洞察喵~",
            Self::Repo => "仓库详情喵~",
            Self::Profile => "用户主页喵~",
            Self::Actions => "工作流喵~",
            Self::ActionRunDetail => "运行详情喵~",
            Self::ActionJobLog => "任务日志喵~",
            Self::Issues => "议题喵~",
            Self::Commits => "提交喵~",
            Self::CommitDetail => "提交详情喵~",
            Self::CommitFile => "改动文件喵~",
            Self::ReleaseDetail => "发行版详情喵~",
            Self::Tags => "标签喵~",
            Self::Branches => "分支喵~",
            Self::IssueDetail => "议题详情喵~",
            Self::Gists => "Gist 喵~",
            Self::Compare => "分支对比喵~",
            Self::Files => "文件预览喵~",
            Self::Network => "社交网络喵~",
            Self::Forks => "Fork 喵~",
            Self::UserStars => "用户的星标仓库喵~",
            Self::Stargazers => "星标者名单喵~",
            Self::RepoStats => "仓库总统计喵~",
            Self::Cache => "缓存管理喵~",
            Self::LocalClones => "本地克隆喵~",
        }
    }

    pub fn is_repo_page(self) -> bool {
        matches!(
            self,
            Self::Repo
                | Self::Actions
                | Self::ActionRunDetail
                | Self::ActionJobLog
                | Self::Issues
                | Self::Commits
                | Self::CommitDetail
                | Self::CommitFile
                | Self::ReleaseDetail
                | Self::Tags
                | Self::Branches
                | Self::IssueDetail
                | Self::Compare
                | Self::Files
                | Self::Forks
                | Self::Stargazers
                | Self::RepoStats
        )
    }

    pub const DEFAULT_PAGES: [Page; 10] = [
        Self::Home,
        Self::Repositories,
        Self::Starred,
        Self::Search,
        Self::Trending,
        Self::Account,
        Self::Notifications,
        Self::Gists,
        Self::LocalClones,
        Self::Insights,
    ];

    pub fn from_default_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "repositories" | "repos" => Self::Repositories,
            "starred" => Self::Starred,
            "search" => Self::Search,
            "trending" => Self::Trending,
            "account" => Self::Account,
            "notifications" => Self::Notifications,
            "gists" => Self::Gists,
            "local" | "local_clones" | "clones" => Self::LocalClones,
            "insights" => Self::Insights,
            _ => Self::Home,
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            Self::Repositories => "repositories",
            Self::Starred => "starred",
            Self::Search => "search",
            Self::Trending => "trending",
            Self::Account => "account",
            Self::Notifications => "notifications",
            Self::Gists => "gists",
            Self::LocalClones => "local",
            Self::Insights => "insights",
            _ => "home",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::Repositories => "仓库喵~",
            Self::Starred => "收藏喵~",
            Self::Search => "搜索喵~",
            Self::Trending => "热门喵~",
            Self::Account => "账号喵~",
            Self::Notifications => "通知喵~",
            Self::Gists => "Gist 喵~",
            Self::LocalClones => "本地喵~",
            Self::Insights => "洞察喵~",
            _ => "首页喵~",
        }
    }
}

/// 收藏页的收藏夹筛选：全部 / 未分类 / 某个收藏夹喵~
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StarFolderFilter {
    All,
    Uncategorized,
    Folder(String),
}

/// 收藏夹名称输入框现在在干嘛：新建还是重命名喵~
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StarFolderEdit {
    New,
    Rename(String),
    /// 手动往某个收藏夹里加 `owner/name`，没收藏过的仓库也能加喵~
    AddRepo(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Languages,
    EditRepo,
    CloneRepo,
    LocalClone,
    LocalBranches,
    DeleteLocalClone,
    RunWorkflow,
    ForkRepo,
    DeleteRepo,
    NewIssue,
    Palette,
    Themes,
    CancelRun,
    NewGist,
    DeleteGist,
    NewPull,
    MergePr,
    PublishRelease,
    DeleteReleaseAsset,
    NotificationDetail,
    Topics,
    /// 后台任务页：下载、克隆、本地操作都堆在这里喵~
    Backlog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GistField {
    Description,
    Filename,
    Content,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareSide {
    Base,
    Head,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareView {
    Commits,
    Files,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchScope {
    Repositories,
    Users,
}

impl SearchScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Repositories => "仓库喵~",
            Self::Users => "用户喵~",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkTab {
    Followers,
    Following,
    Orgs,
}

impl NetworkTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Followers => "粉丝喵~",
            Self::Following => "关注喵~",
            Self::Orgs => "组织喵~",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Followers => Self::Following,
            Self::Following => Self::Orgs,
            Self::Orgs => Self::Followers,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullField {
    Title,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoPane {
    Tree,
    Releases,
    Readme,
}

/// 运行详情里焦在哪块面板：左边挑任务，右边看步骤、翻产物喵~
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionDetailFocus {
    Jobs,
    Steps,
    Artifacts,
}

impl ActionDetailFocus {
    pub fn next(self) -> Self {
        match self {
            Self::Jobs => Self::Steps,
            Self::Steps => Self::Artifacts,
            Self::Artifacts => Self::Jobs,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Jobs => "任务",
            Self::Steps => "步骤",
            Self::Artifacts => "产物",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    All,
    Issues,
    PullRequests,
}

impl IssueKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部喵~",
            Self::Issues => "议题喵~",
            Self::PullRequests => "合并请求喵~",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Issues,
            Self::Issues => Self::PullRequests,
            Self::PullRequests => Self::All,
        }
    }

    pub fn matches(self, issue: &crate::model::Issue) -> bool {
        match self {
            Self::All => true,
            Self::Issues => !issue.is_pull_request(),
            Self::PullRequests => issue.is_pull_request(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Ok,
    Error,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub text: String,
    pub kind: StatusKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtlKind {
    Repositories,
    Detail,
    Search,
}

/// 设置页左边分类：名字 + 图标喵~
pub const SETTINGS_CATEGORIES: [(&str, &str); 6] = [
    ("外观喵~", icons::PALETTE),
    ("界面喵~", icons::COGS),
    ("缓存喵~", icons::DATABASE),
    ("网络喵~", icons::NETWORK),
    ("路径喵~", icons::FOLDER_OPEN),
    ("发行版喵~", icons::TAG),
];

/// 帮助页左侧的小分类，一个分类装一小把快捷键喵~
pub struct HelpSection {
    pub icon: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

pub const HELP_SECTIONS: [HelpSection; 11] = [
    HelpSection {
        icon: icons::HOME,
        title: "导航喵~",
        hint: "页签和全局快捷键",
        items: &[
            ("0-9", "跳到对应页面，9 是后台任务页"),
            ("Tab", "切换到下一个页面"),
            ("Ctrl+K / :", "打开命令面板"),
            ("/ 或 s", "搜索仓库和用户"),
            ("I", "数据洞察小报告"),
            ("Esc", "返回上一页或回到列表"),
            ("?", "打开 / 关掉这份说明"),
            ("q", "退出人家喵~"),
            ("鼠标", "点一下挑选，点两下进入"),
        ],
    },
    HelpSection {
        icon: icons::SEARCH,
        title: "挑选喵~",
        hint: "列表里的万能小动作",
        items: &[
            ("j / k", "上下移动挑选"),
            ("[ / ]", "上一页 / 下一页"),
            ("g / G", "第一页 / 最后一页"),
            ("PgUp / PgDn", "翻页或滚动面板"),
            ("h / l", "横向滚动或切换选项"),
            ("Enter", "打开选中的东西"),
            ("/", "筛选当前列表"),
            ("r", "刷新当前页面"),
            ("Tab", "切换页面或面板"),
        ],
    },
    HelpSection {
        icon: icons::REPO,
        title: "仓库喵~",
        hint: "仓库页里能做的一切",
        items: &[
            ("Enter", "进入仓库详情"),
            ("o", "在浏览器里打开"),
            ("y / u", "复制 HTTPS / SSH 克隆地址"),
            ("N", "复制仓库全名"),
            ("Ctrl+G", "克隆仓库到本地"),
            ("Y / D", "Fork / 删除自己的仓库"),
            ("e", "编辑名称、简介、主题和开关"),
            ("C", "查看提交和改动文件"),
            ("v", "查看标签"),
            ("b", "切换分支"),
            ("m", "分支对比 / 建合并请求"),
            ("L", "仓库总统计"),
            ("a", "Actions 工作流"),
            ("i", "议题列表"),
            ("F", "当前面板全屏"),
            ("w", "看看别人的 Fork"),
        ],
    },
    HelpSection {
        icon: icons::COMMAND,
        title: "搜索喵~",
        hint: "找仓库、找用户",
        items: &[
            ("3 / / / s", "打开搜索页"),
            ("u", "切换仓库 / 用户范围"),
            ("Enter", "提交搜索或进入用户主页"),
            ("x", "清空搜索历史"),
            ("l", "按语言过滤"),
            ("Tab", "提交后跳下一页"),
            ("Esc", "回到搜索起始页"),
        ],
    },
    HelpSection {
        icon: icons::STAR,
        title: "收藏喵~",
        hint: "星星和热门",
        items: &[
            ("2", "进入收藏列表"),
            ("6", "看看今天的热门"),
            ("p", "热门切今日 / 本周 / 本月"),
            ("f", "收藏 / 取消收藏"),
            ("P", "把仓库钉到首页"),
            ("E", "随机探索一个仓库"),
            ("s", "看自己主页的收藏"),
        ],
    },
    HelpSection {
        icon: icons::TAG,
        title: "发行版喵~",
        hint: "发行版和标签源码包",
        items: &[
            ("Enter", "发行版详情 / 下载选中附件"),
            ("n / e", "新建 / 编辑发行版"),
            ("Space", "标记要删除的附件"),
            ("D", "删除附件"),
            ("z / Z", "下载 zip / tar.gz 源码包"),
            ("y", "复制附件下载链接"),
            ("/", "搜索附件"),
            ("v", "标签页"),
        ],
    },
    HelpSection {
        icon: icons::CODE,
        title: "Gist喵~",
        hint: "随手放的小片段",
        items: &[
            ("7", "打开 Gist 工作台"),
            ("n", "新建 Gist"),
            ("D", "删除选中的 Gist"),
            ("Tab", "切换文件"),
            ("y", "复制地址"),
            ("Enter / o", "在浏览器打开"),
        ],
    },
    HelpSection {
        icon: icons::TERMINAL,
        title: "本地喵~",
        hint: "克隆、Pull 和后台任务",
        items: &[
            ("8", "本地克隆管理"),
            ("9 / F9", "后台任务页"),
            ("Enter", "进入本地克隆的仓库"),
            ("n", "新建本地克隆"),
            ("p / u", "Pull / 检查远端更新"),
            ("b", "切换本地分支"),
            ("d", "删除本地克隆"),
            ("y", "复制本地路径"),
            ("o", "退出并进入克隆目录"),
            ("Ctrl+G", "仓库页克隆到本地"),
        ],
    },
    HelpSection {
        icon: icons::BELL,
        title: "社交喵~",
        hint: "通知和社交圈",
        items: &[
            ("4", "账号页和 API 额度"),
            ("5", "通知列表"),
            ("n", "粉丝 / 关注 / 组织"),
            ("f", "关注 / 取关"),
            ("m / M", "标记已读 / 全部已读"),
            ("u", "未读 / 全部切换"),
            ("Enter", "打开通知详情"),
            ("Tab", "切换社交圈子页"),
        ],
    },
    HelpSection {
        icon: icons::COGS,
        title: "设置喵~",
        hint: "外观、缓存和主题",
        items: &[
            ("c", "分类清理缓存"),
            ("T", "打开主题工作室"),
            ("t", "立刻换下一个主题"),
            ("gxt settings", "独立的设置 TUI"),
            ("Ctrl+S", "保存当前配置"),
            ("Ctrl+C", "退出人家"),
        ],
    },
    HelpSection {
        icon: icons::CHART,
        title: "洞察喵~",
        hint: "数据小报告",
        items: &[
            ("I", "数据洞察页"),
            ("r", "刷新统计和额度"),
            ("E", "随机探索仓库"),
            ("Esc", "回到仓库列表"),
            ("F9", "顺便看看后台任务"),
        ],
    },
];

pub fn settings_category_len(category: usize) -> usize {
    match category {
        0 => 3,
        1 => 5,
        2 => 5,
        3 => 1,
        4 => 2,
        5 => 4,
        _ => 1,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Navigate(Page),
    SelectVisible(usize),
    Language(Option<String>),
    SetRepoSort(RepoSort),
    SetStarSort(StarSort),
    SetSearchSort(SearchSort),
    SetSearchScope(SearchScope),
    SetSearchUserSort(UserSort),
    SelectSearchUser(usize),
    SetTrendingPeriod(TrendingPeriod),
    ToggleReadmeFullscreen,
    SearchFocus,
    ListFilterFocus,
    ReleaseFilterFocus,
    ReleaseAssetFilterFocus,
    SearchHistory(String),
    SubmitSearch,
    ClearSearchHistory,
    ResetSearch,
    OpenPage,
    Back,
    Refresh,
    OpenCurrent,
    RepoActionsLeft,
    RepoActionsRight,
    CopyClone,
    CopyRepoUrl,
    SetTheme(String),
    CycleTheme,
    OpenThemes,
    OpenPalette,
    OpenHelp,
    RandomRepo,
    TogglePin,
    OpenPin(usize),
    NavLeft,
    NavRight,
    StartProxyEdit,
    StartDownloadDirEdit,
    StartCloneDirEdit,
    CloneRepo,
    ConfirmClone,
    CloneLocalRepo,
    ConfirmLocalClone,
    RefreshLocalClones,
    SelectLocalClone(usize),
    EnterLocalClone,
    PullLocalClone,
    CheckLocalClone,
    DeleteLocalClone,
    ConfirmDeleteLocalClone,
    OpenLocalCloneDir,
    OpenLocalClonesDir,
    OpenLocalCloneBranches,
    SelectLocalBranch(usize),
    CopyLocalClonePath,
    OpenLocalCloneRemote,
    StartLocalClone,
    StartLocalCloneDirEdit,
    ToggleFileTree,
    ToggleReadme,
    ToggleFileMarkdown,
    FocusFileMdSearch,
    FileMdNextMatch,
    FileMdPrevMatch,
    FocusTreeSearch,
    OpenTreeSearch(usize),
    ToggleTransparent,
    Ttl(TtlKind, i32),
    ClearCache,
    SaveConfig,
    OpenDownloadDir,
    OpenBacklog,
    SetHelpCategory(usize),
    SelectDownload(usize),
    OpenDownloadFile,
    OpenDownloadLocation,
    CopyDownloadPath,
    ClearDownloadHistory,
    SetSettingsRow(usize),
    SetSettingsCategory(usize),
    ToggleLanguageIcons,
    ToggleReleaseDefault(ReleaseField),
    CommitLimit(i32),
    OpenLanguages,
    DownloadAsset { release: usize, asset: usize },
    DownloadSource,
    OpenReleasePage(usize),
    OpenReleaseDetail(usize),
    OpenTreePath { path: String, directory: bool },
    DownloadTreeDir,
    ToggleTreeFullscreen,
    ToggleReleasesFullscreen,
    FocusRepoPane(RepoPane),
    OpenExternal(String),
    CopyCommitHash,
    OpenProfile(String),
    ForkRepo,
    ConfirmFork,
    DeleteRepo,
    ConfirmDeleteRepo,
    ToggleStar,
    OpenStarFolders,
    SetStarFolder(StarFolderFilter),
    SelectStarFolder(usize),
    ToggleStarFolderTarget,
    ApplyStarFolder,
    StartNewStarFolder,
    StartRenameStarFolder,
    StartAddStarFolderRepo,
    DeleteStarFolder,
    CloseOverlay,
    PrevListPage,
    NextListPage,
    OpenRepoEdit,
    EditRepoRow(usize),
    SaveRepoEdit,
    OpenPublishRelease,
    EditRelease,
    DeleteReleaseAsset,
    ConfirmDeleteReleaseAsset,
    FocusReleaseField(ReleaseField),
    ToggleReleaseField(ReleaseField),
    ToggleReleaseEditAsset(usize),
    SubmitRelease,
    ConfirmRelease,
    ClearReleaseDraft,
    RefreshRateLimit,
    OpenActions,
    OpenBranches,
    ChooseBranch(String),
    FocusBranchFilter,
    OpenCommits,
    SelectActionRun(usize),
    SelectActionJob(usize),
    SelectActionArtifact(usize),
    OpenActionJobLog,
    DownloadActionArtifact,
    FocusActionLogSearch,
    OpenCacheManager,
    ClearCacheGroup(usize),
    ClearCacheAll,
    PruneCacheAll,
    SelectCacheRow(usize),
    OpenCacheDir,
    CopyCacheDir,
    OpenRepoStats,
    ToggleSearchForks,
    OpenTopics,
    OpenTags,
    OpenTagPage,
    SelectTag(usize),
    CopyTagName,
    OpenForks,
    OpenUserStars,
    OpenStargazers,
    SelectUserStar(usize),
    SelectStargazer(usize),
    OpenStargazerProfile,
    OpenStargazerBrowser,
    FocusUserStarFilter,
    FocusStargazerFilter,
    SelectFork(usize),
    OpenFork,
    OpenForkBrowser,
    CopyForkClone,
    CopyBranchName,
    OpenBranchTree,
    DownloadTagZip,
    DownloadTagTarball,
    CopySsh,
    CopyFullName,
    CopyAssetUrl { asset: usize },
    FocusIssueFilter,
    FocusCommitFilter,
    RerunActionRun,
    CancelActionRun,
    ConfirmCancelRun,
    StartNewIssue,
    FocusNewIssue(bool),
    SubmitNewIssue,
    OpenWorkflowRunner,
    SelectWorkflow(usize),
    EditWorkflowRef,
    EditWorkflowInputs,
    RunWorkflow,
    RefreshWorkflows,
    OpenIssues,
    OpenPullRequests,
    SelectIssue(usize),
    SelectCommit(usize),
    OpenCommitFile(usize),
    PruneCacheGroup(usize),
    SetIssueKind(IssueKind),
    SetIssueState(IssueState),
    SelectNotification(usize),
    SetNotificationFilter(bool),
    MarkNotificationRead,
    MarkAllNotificationsRead,
    ToggleIssueState,
    FocusIssueComment,
    SubmitIssueComment,
    MergePull,
    ConfirmMergePull,
    OpenNetwork,
    OpenNetworkTab(NetworkTab),
    SelectGist(usize),
    SelectGistFile(usize),
    StartNewGist,
    DeleteGist,
    ConfirmDeleteGist,
    ToggleGistPublic,
    FocusGistField(GistField),
    SubmitNewGist,
    CopyGistUrl,
    RefreshGists,
    SelectCompareRow(usize),
    PickCompareBranch(CompareSide),
    RefreshCompare,
    ToggleCompareView,
    StartNewPull,
    ConfirmNewPull,
    TogglePullDraft,
    FocusPullField(PullField),
    SelectNetwork(usize),
    SetNetworkTab(NetworkTab),
    ToggleFollow,
    ToggleFileWrap,
    CopyFilePath,
    DownloadFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitBox {
    pub rect: Rect,
    pub action: Action,
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub label: String,
    pub hint: String,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutRects {
    pub list: Rect,
    pub detail: Rect,
    pub page_releases: Rect,
    pub page_tree: Rect,
    pub page_readme: Rect,
    pub settings: Rect,
    pub search: Rect,
    pub overlay: Rect,
}

impl LayoutRects {
    fn contains(&self, rect: Rect, x: u16, y: u16) -> bool {
        rect.width > 0
            && rect.height > 0
            && x >= rect.x
            && x < rect.x.saturating_add(rect.width)
            && y >= rect.y
            && y < rect.y.saturating_add(rect.height)
    }
}

#[derive(Debug, Clone)]
pub struct TextInput {
    pub value: String,
    pub cursor: usize,
}

impl TextInput {
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        let cursor = value.len();
        Self { value, cursor }
    }

    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
    }

    pub fn visible_window(&self, max_width: usize) -> (String, u16) {
        format::visible_text(&self.value, self.cursor, max_width)
    }

    pub fn insert(&mut self, ch: char) {
        self.value.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let previous = self.value[..self.cursor]
            .char_indices()
            .last()
            .map(|(index, _)| index)
            .unwrap_or(0);
        self.value.remove(previous);
        self.cursor = previous;
    }

    pub fn delete(&mut self) {
        if self.cursor >= self.value.len() {
            return;
        }
        self.value.remove(self.cursor);
    }

    pub fn left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.value[..self.cursor]
                .char_indices()
                .last()
                .map(|(index, _)| index)
                .unwrap_or(0);
        }
    }

    pub fn right(&mut self) {
        if let Some(ch) = self.value[self.cursor..].chars().next() {
            self.cursor += ch.len_utf8();
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.value.len();
    }
}

struct PendingDetail {
    repo: Repo,
    at: Instant,
}

struct PendingCommitDetail {
    repo: String,
    sha: String,
    private: bool,
    at: Instant,
}

#[derive(Clone, Copy)]
pub struct CacheGroup {
    pub label: &'static str,
    pub prefixes: &'static [&'static str],
}

pub fn cache_groups() -> Vec<CacheGroup> {
    vec![
        CacheGroup {
            label: "仓库列表",
            prefixes: &["repos_"],
        },
        CacheGroup {
            label: "星星收藏",
            prefixes: &["starred_"],
        },
        CacheGroup {
            label: "搜索记录",
            prefixes: &["search_"],
        },
        CacheGroup {
            label: "仓库详情",
            prefixes: &[
                "repo_",
                "releases_",
                "tags_",
                "tree_",
                "readme_",
                "languages_",
                "commit_",
            ],
        },
        CacheGroup {
            label: "工作流",
            prefixes: &["actions_"],
        },
        CacheGroup {
            label: "议题与合并请求",
            prefixes: &["issues_"],
        },
        CacheGroup {
            label: "通知",
            prefixes: &["notifications_"],
        },
        CacheGroup {
            label: "账号与额度",
            prefixes: &["user", "rate_limit"],
        },
        CacheGroup {
            label: "全部缓存",
            prefixes: &[""],
        },
    ]
}

pub const REPO_EDIT_LAST_ROW: usize = 24;

#[derive(Clone)]
pub struct RepoEdit {
    pub full_name: String,
    pub base: Repo,
    pub name: TextInput,
    pub description: TextInput,
    pub homepage: TextInput,
    pub topics: TextInput,
    pub default_branch: TextInput,
    pub private: bool,
    pub archived: bool,
    pub has_issues: bool,
    pub has_discussions: bool,
    pub has_wiki: bool,
    pub has_projects: bool,
    pub is_template: bool,
    pub allow_forking: bool,
    pub allow_squash_merge: bool,
    pub allow_merge_commit: bool,
    pub allow_rebase_merge: bool,
    pub allow_auto_merge: bool,
    pub delete_branch_on_merge: bool,
    pub allow_update_branch: bool,
    pub web_commit_signoff_required: bool,
    pub use_squash_pr_title_as_default: bool,
    pub squash_merge_commit_title: String,
    pub squash_merge_commit_message: String,
    pub merge_commit_title: String,
    pub merge_commit_message: String,
    pub row: usize,
    pub editing: bool,
    pub saving: bool,
    pub error: Option<String>,
}

impl RepoEdit {
    pub fn from_repo(repo: &Repo) -> Self {
        Self {
            full_name: repo.display_full_name(),
            base: repo.clone(),
            name: TextInput::new(repo.name.clone()),
            description: TextInput::new(repo.description.clone().unwrap_or_default()),
            homepage: TextInput::new(repo.homepage.clone().unwrap_or_default()),
            topics: TextInput::new(repo.topics.join(" ")),
            default_branch: TextInput::new(repo.default_branch.clone()),
            private: repo.private,
            archived: repo.archived,
            has_issues: repo.has_issues,
            has_discussions: repo.has_discussions,
            has_wiki: repo.has_wiki,
            has_projects: repo.has_projects,
            is_template: repo.is_template,
            allow_forking: repo.allow_forking,
            allow_squash_merge: repo.allow_squash_merge,
            allow_merge_commit: repo.allow_merge_commit,
            allow_rebase_merge: repo.allow_rebase_merge,
            allow_auto_merge: repo.allow_auto_merge,
            delete_branch_on_merge: repo.delete_branch_on_merge,
            allow_update_branch: repo.allow_update_branch,
            web_commit_signoff_required: repo.web_commit_signoff_required,
            use_squash_pr_title_as_default: repo.use_squash_pr_title_as_default,
            squash_merge_commit_title: repo.squash_merge_commit_title.clone(),
            squash_merge_commit_message: repo.squash_merge_commit_message.clone(),
            merge_commit_title: repo.merge_commit_title.clone(),
            merge_commit_message: repo.merge_commit_message.clone(),
            row: 0,
            editing: false,
            saving: false,
            error: None,
        }
    }

    pub fn topics_list(&self) -> Vec<String> {
        self.topics
            .value
            .split(|ch: char| ch.is_whitespace() || ch == ',')
            .map(str::trim)
            .filter(|topic| !topic.is_empty())
            .map(|topic| topic.trim_start_matches('#').to_ascii_lowercase())
            .collect()
    }

    pub fn cycle_squash_title(&mut self) {
        self.squash_merge_commit_title = next_choice(
            &self.squash_merge_commit_title,
            &["PR_TITLE", "COMMIT_OR_PR_TITLE"],
        );
    }

    pub fn cycle_squash_message(&mut self) {
        self.squash_merge_commit_message = next_choice(
            &self.squash_merge_commit_message,
            &["COMMIT_MESSAGES", "PR_BODY", "BLANK"],
        );
    }

    pub fn cycle_merge_title(&mut self) {
        self.merge_commit_title =
            next_choice(&self.merge_commit_title, &["PR_TITLE", "MERGE_MESSAGE"]);
    }

    pub fn cycle_merge_message(&mut self) {
        self.merge_commit_message = next_choice(
            &self.merge_commit_message,
            &["PR_BODY", "PR_TITLE", "BLANK"],
        );
    }
}

fn next_choice(current: &str, choices: &[&str]) -> String {
    if current.is_empty() {
        return choices[0].to_string();
    }
    let index = choices
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0);
    choices[(index + 1) % choices.len()].to_string()
}

fn repo_edit_input(edit: &mut RepoEdit, row: usize) -> Option<&mut TextInput> {
    match row {
        0 => Some(&mut edit.name),
        1 => Some(&mut edit.description),
        2 => Some(&mut edit.homepage),
        3 => Some(&mut edit.topics),
        4 => Some(&mut edit.default_branch),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseField {
    Tag,
    Title,
    Target,
    Assets,
    ExistingAssets,
    Notes,
    Draft,
    Prerelease,
    GenerateNotes,
    Latest,
}

impl ReleaseField {
    fn next(self) -> Self {
        match self {
            Self::Tag => Self::Title,
            Self::Title => Self::Target,
            Self::Target => Self::Assets,
            Self::Assets => Self::ExistingAssets,
            Self::ExistingAssets => Self::Notes,
            Self::Notes => Self::Draft,
            Self::Draft => Self::Prerelease,
            Self::Prerelease => Self::GenerateNotes,
            Self::GenerateNotes => Self::Latest,
            Self::Latest => Self::Tag,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Tag => Self::Latest,
            Self::Title => Self::Tag,
            Self::Target => Self::Title,
            Self::Assets => Self::Target,
            Self::ExistingAssets => Self::Assets,
            Self::Notes => Self::ExistingAssets,
            Self::Draft => Self::Notes,
            Self::Prerelease => Self::Draft,
            Self::GenerateNotes => Self::Prerelease,
            Self::Latest => Self::GenerateNotes,
        }
    }

    fn next_allowed(self, editing: bool) -> Self {
        let mut next = self.next();
        while (editing && matches!(next, Self::Target | Self::GenerateNotes))
            || (!editing && next == Self::ExistingAssets)
        {
            next = next.next();
        }
        next
    }

    fn prev_allowed(self, editing: bool) -> Self {
        let mut prev = self.prev();
        while (editing && matches!(prev, Self::Target | Self::GenerateNotes))
            || (!editing && prev == Self::ExistingAssets)
        {
            prev = prev.prev();
        }
        prev
    }

    fn text_input_mut(self, draft: &mut ReleaseDraft) -> Option<&mut TextInput> {
        match self {
            Self::Tag => Some(&mut draft.tag),
            Self::Title => Some(&mut draft.title),
            Self::Target => Some(&mut draft.target),
            Self::Assets => Some(&mut draft.assets),
            Self::ExistingAssets => None,
            Self::Notes => Some(&mut draft.notes),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct ReleaseDraft {
    pub repo: Repo,
    pub editing_id: Option<u64>,
    pub tag: TextInput,
    pub title: TextInput,
    pub target: TextInput,
    pub assets: TextInput,
    pub existing_assets: Vec<ReleaseAsset>,
    pub deleted_assets: Vec<u64>,
    pub asset_selected: usize,
    pub notes: TextInput,
    pub draft: bool,
    pub prerelease: bool,
    pub generate_notes: bool,
    pub latest: bool,
    pub field: ReleaseField,
    pub publishing: bool,
    pub confirming: bool,
    pub error: Option<String>,
}

impl ReleaseDraft {
    #[cfg(test)]
    pub(crate) fn new(repo: Repo) -> Self {
        Self::with_flags(repo, None, false, false, true, false)
    }

    pub(crate) fn from_config(repo: Repo, config: &Config) -> Self {
        Self::with_flags(
            repo,
            None,
            config.release_default_draft,
            config.release_default_prerelease,
            config.release_default_generate_notes,
            config.release_default_latest,
        )
    }

    pub(crate) fn edit(repo: Repo, release: &Release, latest: bool) -> Self {
        Self {
            repo,
            editing_id: Some(release.id),
            tag: TextInput::new(release.tag_name.clone()),
            title: TextInput::new(release.name.clone().unwrap_or_default()),
            target: TextInput::new(""),
            assets: TextInput::new(""),
            existing_assets: release.assets.clone(),
            deleted_assets: Vec::new(),
            asset_selected: 0,
            notes: TextInput::new(release.body.clone().unwrap_or_default()),
            draft: release.draft,
            prerelease: release.prerelease,
            generate_notes: false,
            latest,
            field: ReleaseField::Tag,
            publishing: false,
            confirming: false,
            error: None,
        }
    }

    fn with_flags(
        repo: Repo,
        editing_id: Option<u64>,
        draft: bool,
        prerelease: bool,
        generate_notes: bool,
        latest: bool,
    ) -> Self {
        let target = repo.default_branch.clone();
        Self {
            repo,
            editing_id,
            tag: TextInput::new(""),
            title: TextInput::new(""),
            target: TextInput::new(target),
            assets: TextInput::new(""),
            existing_assets: Vec::new(),
            deleted_assets: Vec::new(),
            asset_selected: 0,
            notes: TextInput::new(""),
            draft,
            prerelease,
            generate_notes,
            latest,
            field: ReleaseField::Tag,
            publishing: false,
            confirming: false,
            error: None,
        }
    }

    pub fn editing(&self) -> bool {
        self.editing_id.is_some()
    }

    pub fn existing_asset_deleted(&self, index: usize) -> bool {
        self.existing_assets
            .get(index)
            .is_some_and(|asset| self.deleted_assets.contains(&asset.id))
    }

    pub fn toggle_existing_asset_delete(&mut self, index: usize) {
        let Some(asset) = self.existing_assets.get(index) else {
            return;
        };
        let id = asset.id;
        if let Some(position) = self.deleted_assets.iter().position(|item| *item == id) {
            self.deleted_assets.remove(position);
        } else if id != 0 {
            self.deleted_assets.push(id);
        }
    }

    pub fn move_existing_asset_selection(&mut self, delta: i32) {
        if self.existing_assets.is_empty() {
            self.asset_selected = 0;
            return;
        }
        let last = self.existing_assets.len() - 1;
        self.asset_selected = (self.asset_selected as i32 + delta).clamp(0, last as i32) as usize;
    }

    fn assets_list(&self) -> Vec<String> {
        // shortcut: comma separates paths; use a file picker if commas in filenames matter.
        self.assets
            .value
            .split(',')
            .map(|part| part.trim().trim_matches('"').trim_matches('\'').trim())
            .filter(|part| !part.is_empty())
            .map(|part| {
                crate::config::expand_tilde(part)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    fn payload(&self) -> serde_json::Value {
        let mut payload = serde_json::json!({
            "tag_name": self.tag.value.trim(),
            "draft": self.draft,
            "prerelease": self.prerelease,
            "make_latest": if self.latest { "true" } else { "false" },
        });
        let map = payload.as_object_mut().expect("release payload object");
        let title = self.title.value.trim();
        if self.editing() {
            map.insert("name".to_string(), title.into());
            map.insert("body".to_string(), self.notes.value.trim().into());
            return payload;
        }
        if !title.is_empty() {
            map.insert("name".to_string(), title.into());
        }
        let notes = self.notes.value.trim();
        if !notes.is_empty() {
            map.insert("body".to_string(), notes.into());
        } else if self.generate_notes {
            map.insert("generate_release_notes".to_string(), true.into());
        }
        let target = self.target.value.trim();
        if !target.is_empty() {
            map.insert("target_commitish".to_string(), target.into());
        }
        payload
    }
}

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub id: u64,
    pub kind: TaskKind,
    pub label: String,
    /// 补充说明，比如克隆地址或者本地操作的名字喵~
    pub detail: String,
    pub source: String,
    pub destination: std::path::PathBuf,
    pub received: u64,
    pub total: Option<u64>,
    pub started_at: Instant,
}

/// 后台任务的小分类，后台任务页用不同颜色和图标区分喵~
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Download,
    Clone,
    Local,
}

impl TaskKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Download => "下载",
            Self::Clone => "克隆",
            Self::Local => "本地",
        }
    }
}

/// 普通文件树面板一屏最多摆这么多项，和 tree_row_count 对齐喵~
pub const TREE_ENTRY_LIMIT: usize = 1200;

#[allow(clippy::large_enum_variant)]
enum Msg {
    User(Result<User, String>),
    Repos {
        login: String,
        result: Result<Vec<Repo>, String>,
    },
    Starred {
        login: String,
        result: Result<Vec<Repo>, String>,
    },
    Search {
        query: String,
        sort: SearchSort,
        result: Result<crate::model::SearchOutcome, String>,
    },
    SearchUsers {
        query: String,
        sort: UserSort,
        result: Result<crate::model::UserSearchOutcome, String>,
    },
    SearchUserDetails {
        result: Result<Vec<User>, String>,
    },
    Trending {
        period: TrendingPeriod,
        result: Result<crate::model::SearchOutcome, String>,
    },
    Commits {
        name: String,
        branch: String,
        page: u32,
        result: Result<Vec<Commit>, String>,
    },
    Branches {
        name: String,
        result: Result<Vec<Branch>, String>,
    },
    Detail {
        name: String,
        result: Result<Repo, String>,
    },
    Releases {
        name: String,
        page: u32,
        result: Result<Vec<Release>, String>,
    },
    Tags {
        name: String,
        result: Result<Vec<Tag>, String>,
    },
    CommitTags {
        name: String,
        result: Result<Vec<Tag>, String>,
    },
    Forks {
        name: String,
        page: u32,
        result: Result<Vec<Repo>, String>,
    },
    UserStars {
        login: String,
        result: Result<Vec<Repo>, String>,
    },
    Stargazers {
        name: String,
        result: Result<Vec<User>, String>,
    },
    Tree {
        name: String,
        branch: String,
        dir: String,
        result: Result<TreeResponse, String>,
    },
    TreeSearch {
        name: String,
        branch: String,
        result: Result<TreeResponse, String>,
    },
    Readme {
        name: String,
        branch: String,
        result: Result<ReadmeContent, String>,
    },
    StarToggled {
        name: String,
        starred: bool,
        result: Result<(), String>,
    },
    ProfileUser {
        login: String,
        result: Result<User, String>,
    },
    ProfileRepos {
        login: String,
        result: Result<Vec<Repo>, String>,
    },
    RepoForked {
        name: String,
        result: Result<Repo, String>,
    },
    RepoDeleted {
        name: String,
        result: Result<(), String>,
    },
    DownloadProgress {
        id: u64,
        received: u64,
        total: Option<u64>,
    },
    DownloadDone {
        id: u64,
        label: String,
        source: String,
        url: String,
        result: Result<std::path::PathBuf, String>,
    },
    RepoCloned {
        id: u64,
        name: String,
        full_name: String,
        result: Result<std::path::PathBuf, String>,
    },
    LocalClonesLoaded(Result<Vec<LocalClone>, String>),
    LocalCloneCloned {
        id: u64,
        name: String,
        full_name: String,
        result: Result<std::path::PathBuf, String>,
    },
    LocalCloneChecked {
        id: u64,
        result: Result<LocalClone, String>,
    },
    LocalClonePulled {
        id: u64,
        result: Result<LocalClone, String>,
    },
    LocalCloneBranches {
        path: std::path::PathBuf,
        result: Result<Vec<String>, String>,
    },
    LocalCloneBranchSwitched {
        id: u64,
        result: Result<LocalClone, String>,
    },
    LocalCloneDeleted {
        id: u64,
        path: std::path::PathBuf,
        result: Result<(), String>,
    },
    RecentRepo {
        name: String,
        result: Result<Repo, String>,
    },
    RateLimit(Result<crate::model::RateLimit, String>),
    RepoUpdated(Result<Repo, String>),
    ReleasePublished {
        repo: String,
        result: Result<(Release, usize, usize, Option<String>), String>,
    },
    ReleaseUpdated {
        repo: String,
        result: Result<(Release, usize, usize, Option<String>), String>,
    },
    ReleaseAssetDeleted {
        repo: String,
        asset_name: String,
        asset_id: u64,
        result: Result<(), String>,
    },
    ActionRuns {
        name: String,
        result: Result<Vec<crate::model::WorkflowRun>, String>,
    },
    ActionJobs {
        name: String,
        run_id: u64,
        result: Result<Vec<crate::model::WorkflowJob>, String>,
    },
    ActionArtifacts {
        name: String,
        run_id: u64,
        result: Result<Vec<crate::model::WorkflowArtifact>, String>,
    },
    ActionJobLog {
        job_id: u64,
        result: Result<String, String>,
    },
    Workflows {
        name: String,
        result: Result<Vec<Workflow>, String>,
    },
    WorkflowDispatched {
        name: String,
        workflow: String,
        git_ref: String,
        result: Result<(), String>,
    },
    ActionRunRerun {
        name: String,
        run_id: u64,
        result: Result<(), String>,
    },
    ActionRunCancelled {
        name: String,
        result: Result<(), String>,
    },
    Issues {
        name: String,
        state: IssueState,
        result: Result<Vec<Issue>, String>,
    },
    IssueCreated {
        name: String,
        result: Result<Issue, String>,
    },
    RepoLanguages {
        name: String,
        result: Result<Vec<LanguageStat>, String>,
    },
    CommitDetail {
        repo: String,
        sha: String,
        result: Result<CommitDetail, String>,
    },
    CommitStatuses {
        name: String,
        branch: String,
        result: Result<HashMap<String, String>, String>,
    },
    Notifications {
        all: bool,
        result: Result<Vec<Notification>, String>,
    },
    NotificationRead {
        id: String,
        result: Result<(), String>,
    },
    NotificationsRead {
        result: Result<(), String>,
    },
    PinnedRepo {
        name: String,
        result: Result<Repo, String>,
    },
    IssueDetail {
        name: String,
        number: u64,
        result: Result<Issue, String>,
    },
    IssueComments {
        name: String,
        number: u64,
        result: Result<Vec<crate::model::IssueComment>, String>,
    },
    IssueTimeline {
        name: String,
        number: u64,
        result: Result<Vec<IssueTimelineEvent>, String>,
    },
    IssueCommentCreated {
        name: String,
        number: u64,
        result: Result<crate::model::IssueComment, String>,
    },
    IssueStateChanged {
        name: String,
        number: u64,
        result: Result<Issue, String>,
    },
    PullFiles {
        name: String,
        number: u64,
        result: Result<Vec<crate::model::PullFile>, String>,
    },
    PullMerged {
        name: String,
        number: u64,
        result: Result<String, String>,
    },
    Gists {
        result: Result<Vec<crate::model::Gist>, String>,
    },
    GistDetail {
        id: String,
        result: Result<crate::model::Gist, String>,
    },
    GistCreated {
        result: Result<crate::model::Gist, String>,
    },
    GistDeleted {
        id: String,
        result: Result<(), String>,
    },
    Compare {
        name: String,
        base: String,
        head: String,
        result: Result<crate::model::CompareResult, String>,
    },
    PullCreated {
        name: String,
        result: Result<crate::model::CreatedPull, String>,
    },
    FileContent {
        name: String,
        path: String,
        branch: String,
        result: Result<crate::model::FileContent, String>,
    },
    NetworkUsers {
        login: String,
        tab: NetworkTab,
        result: Result<Vec<User>, String>,
    },
    NetworkUserDetails {
        login: String,
        tab: NetworkTab,
        result: Result<Vec<User>, String>,
    },
    NetworkOrgs {
        login: String,
        result: Result<Vec<crate::model::Org>, String>,
    },
    ProfileFollowChecked {
        login: String,
        result: Result<bool, String>,
    },
    ProfileFollowToggled {
        login: String,
        following: bool,
        result: Result<(), String>,
    },
    FollowChecked {
        login: String,
        result: Result<bool, String>,
    },
    FollowToggled {
        login: String,
        following: bool,
        result: Result<(), String>,
    },
}

/// 文件预览的渲染缓存：语法高亮、markdown 和搜索高亮都不用每帧重算喵~
#[derive(Debug, Clone, Default)]
pub struct FileRenderCache {
    pub path: String,
    pub sha: String,
    pub content_len: usize,
    pub line_count: usize,
    pub wrap: bool,
    pub width: usize,
    pub markdown: bool,
    pub flavor: String,
    pub lines: Vec<Line<'static>>,
    pub widest: usize,
    pub search: String,
    pub search_matches: Vec<u16>,
    pub highlighted: Vec<Line<'static>>,
}

pub struct App {
    pub paths: Paths,
    pub config: Config,
    pub theme: Theme,
    pub themes: Vec<String>,
    pub client: ApiClient,
    pub cache: Cache,
    pub user: Option<User>,
    pub login: Option<String>,
    pub rate_limit: Option<RateLimit>,
    pub rate_loading: bool,
    pub rate_fetched_at: Option<i64>,
    pub action_repo: Option<String>,
    pub action_runs: Vec<crate::model::WorkflowRun>,
    pub action_runs_loading: bool,
    pub action_runs_fetched_at: Option<i64>,
    /// 正在重跑的 run id，用来防止连按 R 重复提交喵~
    pub action_rerun_loading: Option<u64>,
    /// 工作流页自动轮询的节流时间喵~
    action_auto_refresh_at: Option<Instant>,
    pub action_selected: usize,
    pub action_jobs: Vec<crate::model::WorkflowJob>,
    pub action_jobs_loading: Option<u64>,
    pub action_jobs_for: Option<u64>,
    pub action_jobs_fetched_at: Option<i64>,
    pub action_jobs_scroll: u16,
    pub action_jobs_scroll_max: u16,
    /// 全屏运行详情正在看的 run 和滚动位置喵~
    pub action_run_detail: Option<crate::model::WorkflowRun>,
    pub action_detail_job: usize,
    pub action_detail_scroll: u16,
    pub action_detail_scroll_max: u16,
    /// 构建产物面板：一次运行的产物包们喵~
    pub action_artifacts: Vec<crate::model::WorkflowArtifact>,
    pub action_artifacts_loading: Option<u64>,
    pub action_artifacts_for: Option<u64>,
    pub action_artifacts_fetched_at: Option<i64>,
    pub action_artifact_selected: usize,
    pub action_detail_focus: ActionDetailFocus,
    /// 任务日志页：正文、搜索和滚动都在这里喵~
    pub action_log_job: Option<crate::model::WorkflowJob>,
    pub action_log_text: String,
    pub action_log_loading: Option<u64>,
    pub action_log_error: Option<String>,
    pub action_log_scroll: u16,
    pub action_log_scroll_max: u16,
    pub action_log_scroll_x: u16,
    pub action_log_view_rows: usize,
    pub action_log_search: TextInput,
    pub action_log_search_focus: bool,
    pub action_log_matches: Vec<usize>,
    pub action_log_match_index: usize,
    pub action_workflows: Vec<Workflow>,
    pub action_workflows_loading: bool,
    pub action_workflows_fetched_at: Option<i64>,
    pub workflow_selected: usize,
    pub workflow_ref: TextInput,
    pub workflow_ref_editing: bool,
    pub workflow_inputs: TextInput,
    pub workflow_inputs_editing: bool,
    pub workflow_running: bool,
    pub workflow_error: Option<String>,
    pub notifications: Vec<Notification>,
    pub notifications_loading: Option<bool>,
    pub notifications_fetched_at: Option<i64>,
    pub notifications_all: bool,
    pub notification_selected: usize,
    pub notification_marking: Option<String>,
    pub notifications_clearing: bool,
    pub issues: Vec<Issue>,
    pub issues_loading: Option<(String, IssueState)>,
    pub issues_fetched_at: Option<i64>,
    pub issue_repo: Option<Repo>,
    pub issue_selected: usize,
    pub issue_kind: IssueKind,
    pub issue_state: IssueState,
    pub new_issue_title: TextInput,
    pub new_issue_body: TextInput,
    pub new_issue_body_focus: bool,
    pub new_issue_saving: bool,
    pub new_issue_error: Option<String>,
    pub issue_open: Option<Issue>,
    pub issue_open_number: Option<u64>,
    pub issue_comments: Vec<IssueComment>,
    pub issue_comments_loading: Option<u64>,
    pub issue_timeline: Vec<IssueTimelineEvent>,
    pub issue_timeline_loading: Option<u64>,
    pub issue_detail_loading: Option<u64>,
    pub issue_scroll: u16,
    pub issue_scroll_max: u16,
    pub issue_comment_input: TextInput,
    pub issue_comment_focus: bool,
    pub issue_comment_saving: bool,
    pub issue_action_loading: bool,
    pub issue_pr_files: Vec<PullFile>,
    pub issue_pr_files_loading: Option<u64>,
    pub issue_pr_files_fetched_at: Option<i64>,
    pub issue_pr_files_scroll: u16,
    pub gists: Vec<Gist>,
    pub gists_loading: bool,
    pub gists_fetched_at: Option<i64>,
    pub gist_selected: usize,
    pub gist_error: Option<String>,
    pub gist_detail: Option<Gist>,
    pub gist_detail_for: Option<String>,
    pub gist_detail_loading: Option<String>,
    pub gist_file_selected: usize,
    pub gist_scroll: u16,
    pub gist_scroll_max: u16,
    pub gist_desc_input: TextInput,
    pub gist_filename_input: TextInput,
    pub gist_content_input: TextInput,
    pub gist_field: GistField,
    pub gist_public: bool,
    pub gist_saving: bool,
    pub gist_create_error: Option<String>,
    pub gist_delete: Option<Gist>,
    pub gist_deleting: bool,
    pub compare_repo: Option<Repo>,
    pub compare_base: String,
    pub compare_head: String,
    pub compare_focus: CompareSide,
    pub compare_result: Option<CompareResult>,
    pub compare_loading: bool,
    pub compare_error: Option<String>,
    pub compare_view: CompareView,
    pub compare_selected: usize,
    pub compare_scroll: u16,
    pub compare_scroll_max: u16,
    pub compare_fetched_for: Option<(String, String, String)>,
    pub branch_pick_side: Option<CompareSide>,
    pub pull_created: Option<String>,
    pub pull_title: TextInput,
    pub pull_body: TextInput,
    pub pull_draft: bool,
    pub pull_field: PullField,
    pub pull_saving: bool,
    pub pull_error: Option<String>,
    pub file_repo: Option<Repo>,
    pub file_path: String,
    pub file_branch: String,
    pub file_view: Option<FileContent>,
    pub file_loading: Option<String>,
    pub file_error: Option<String>,
    pub file_wrap: bool,
    pub file_scroll: u16,
    pub file_scroll_max: u16,
    pub file_h_scroll: u16,
    pub file_h_max: u16,
    pub file_markdown: bool,
    pub file_md_search: TextInput,
    pub file_md_search_focus: bool,
    pub file_md_matches: Vec<u16>,
    pub file_md_match_index: usize,
    pub file_md_viewport: usize,
    pub file_md_width: usize,
    pub file_render_cache: Option<FileRenderCache>,
    pub network_login: Option<String>,
    pub network_tab: NetworkTab,
    pub network_users: Vec<User>,
    pub network_orgs: Vec<Org>,
    pub network_loading: Option<NetworkTab>,
    pub network_selected: usize,
    pub network_following: Option<bool>,
    pub network_follow_loading: Option<String>,
    pub network_known_following: HashSet<String>,
    pub network_details: HashSet<String>,
    pub profile_login: Option<String>,
    pub profile_user: Option<User>,
    pub profile_following: Option<bool>,
    pub profile_follow_loading: Option<String>,
    pub profile_user_loading: bool,
    pub profile_repos: Vec<Repo>,
    pub profile_repos_loading: bool,
    pub profile_filter: TextInput,
    pub profile_error: Option<String>,
    profile_selected: usize,
    profile_return_page: Page,
    pub fork_repo: Option<Repo>,
    pub fork_loading: Option<String>,
    pub delete_repo: Option<Repo>,
    pub delete_loading: Option<String>,
    pub cache_row: usize,
    pub page: Page,
    pub return_page: Page,
    pub overlay: Option<Overlay>,
    /// 弹窗从中间“卷”出来的开启动效，每个弹窗都会重置喵~
    pub overlay_since: Instant,
    overlay_anim_key: Option<Overlay>,
    pub language_overlay_since: Instant,
    pub language_overlay_closing: Option<(Overlay, Instant)>,
    pub palette_input: TextInput,
    pub palette_selected: usize,
    pub theme_selected: usize,
    pub home_selected: usize,
    pub nav_offset: usize,
    pub pin_cache: Vec<Repo>,
    pub recent_cache: Vec<Repo>,
    pub pin_loading: Vec<String>,
    pub should_quit: bool,
    pub exit_dir: Option<std::path::PathBuf>,
    pub settings_only: bool,

    pub repos: Vec<Repo>,
    pub starred: Vec<Repo>,
    pub search_results: Vec<Repo>,
    pub search_total: Option<u64>,
    pub search_scope: SearchScope,
    pub search_users: Vec<User>,
    pub search_user_total: Option<u64>,
    pub search_user_sort: UserSort,
    pub search_user_selected: usize,
    pub search_user_loading: bool,
    pub search_user_details: HashSet<String>,
    pub search_submitted: Option<String>,
    pub search_input: TextInput,
    pub search_filter: TextInput,
    pub search_focus: bool,
    pub trending: Vec<Repo>,
    pub trending_total: Option<u64>,
    pub trending_filter: TextInput,
    pub trending_period: TrendingPeriod,
    trending_selected: usize,
    pub repo_filter: TextInput,
    pub star_filter: TextInput,
    /// 收藏夹分类住在单独的 `star_folders.toml` 里喵~
    pub star_folders: Vec<StarFolder>,
    /// 收藏页当前挑中的收藏夹筛选喵~
    pub star_folder_filter: StarFolderFilter,
    /// 收藏夹页里当前高亮的行（0 全部，1 未分类，2+ 收藏夹）喵~
    pub star_folders_selected: usize,
    /// 打开收藏夹页时顺手记下的仓库，用来归类喵~
    pub star_folder_target: Option<String>,
    pub star_folder_editing: Option<StarFolderEdit>,
    pub star_folder_input: TextInput,
    pub star_folder_pending_delete: Option<String>,
    pub star_folder_error: Option<String>,
    pub list_filter_focus: bool,
    pub release_filter: TextInput,
    pub release_filter_focus: bool,
    pub release_asset_filter: TextInput,
    pub release_asset_filter_focus: bool,
    pub release_asset_delete: Option<ReleaseAsset>,
    pub release_asset_deleting: bool,
    pub release_asset_error: Option<String>,
    pub search_sort: SearchSort,
    pub repo_sort: RepoSort,
    pub star_sort: StarSort,
    pub language_filter: Option<String>,

    repo_selected: usize,
    star_selected: usize,
    search_selected: usize,
    pub list_offset: usize,
    pub viewport_cards: usize,

    pub detail: Option<Repo>,
    pub detail_for: Option<String>,
    pub detail_fetched_at: Option<i64>,
    pub releases: Vec<Release>,
    pub releases_fetched_at: Option<i64>,
    pub releases_page: u32,
    pub releases_has_more: bool,
    pub releases_loading_page: u32,
    pub release_selected: usize,
    pub release_asset_selected: usize,
    pub release_asset_scroll: usize,
    pub release_scroll: u16,
    pub release_scroll_max: u16,
    pub detail_scroll: u16,
    pub detail_scroll_max: u16,
    pub page_repo: Option<Repo>,
    pub page_scroll: u16,
    pub page_scroll_max: u16,
    pub repo_actions_offset: usize,
    pub repo_pane: RepoPane,
    pub tree: Option<TreeResponse>,
    pub tree_for: Option<String>,
    pub tree_branch: String,
    pub tree_fetched_at: Option<i64>,
    pub tree_loading: Option<(String, String)>,
    pub tree_dirs: HashMap<String, Vec<TreeEntry>>,
    /// 每个目录上次真正从 GitHub/缓存拿到的时间喵~
    pub tree_dirs_fetched_at: HashMap<String, i64>,
    pub tree_dir: String,
    pub tree_selected: usize,
    pub tree_scroll: u16,
    pub tree_scroll_max: u16,
    pub tree_view_rows: usize,
    pub tree_fullscreen: bool,
    pub tree_search: TextInput,
    pub tree_search_focus: bool,
    pub tree_search_entries: Vec<TreeEntry>,
    pub tree_search_for: Option<(String, String)>,
    pub tree_search_loading: Option<(String, String)>,
    pub tree_search_fetched_at: Option<i64>,
    pub tree_search_error: Option<String>,
    pub tree_search_selected: usize,
    pub tree_search_filtered: Vec<usize>,
    pub tree_search_viewport: usize,
    pub readme: Option<ReadmeContent>,
    pub readme_for: Option<String>,
    pub readme_branch: String,
    pub readme_fetched_at: Option<i64>,
    pub readme_loading: Option<String>,
    pub readme_scroll: u16,
    pub readme_scroll_max: u16,
    pub readme_fullscreen: bool,
    pub releases_fullscreen: bool,

    pub branches: Vec<Branch>,
    pub branches_loading: Option<String>,
    pub branches_fetched_at: Option<i64>,
    pub branch_selected: usize,
    pub branch_offset: usize,
    pub branch_viewport: usize,
    pub branch_filter: TextInput,
    pub branch_filter_focus: bool,
    pub branch_repo: Option<Repo>,
    pub branch_return: Page,

    pub commits: Vec<Commit>,
    pub commits_loading: Option<(String, String, u32)>,
    pub commits_page: u32,
    pub commits_has_more: bool,
    pub commits_viewport: usize,
    pub commits_fetched_at: Option<i64>,
    pub commit_repo: Option<Repo>,
    pub commit_branch: String,
    pub commit_selected: usize,
    pub commit_scroll: u16,
    pub commit_scroll_max: u16,
    pub commit_statuses: HashMap<String, String>,
    pub commit_tags: HashMap<String, Vec<String>>,
    pub commit_tags_loading: Option<String>,
    pub commit_tags_fetched_at: Option<i64>,
    pub commit_detail_focus_files: bool,
    pub commit_detail: Option<CommitDetail>,
    pub commit_detail_for: Option<String>,
    pub commit_detail_loading: Option<String>,
    pub commit_file: Option<usize>,
    pub commit_file_from_detail: bool,
    pub commit_file_scroll: u16,
    pub commit_file_scroll_max: u16,
    pending_commit_detail: Option<PendingCommitDetail>,

    pub repo_edit: Option<RepoEdit>,
    pub release_draft: Option<ReleaseDraft>,
    pub settings_row: usize,
    pub settings_category: usize,
    pub editing_proxy: bool,
    pub proxy_input: TextInput,
    pub editing_download_dir: bool,
    pub download_input: TextInput,
    pub editing_clone_dir: bool,
    pub clone_input: TextInput,
    pub config_dirty: bool,
    pub cache_stats: CacheStats,
    cache_stats_at: Option<Instant>,
    /// 缓存管理页里翻出来的全部缓存文件喵~
    pub cache_entries: Vec<CacheEntry>,
    /// 缓存管理页右侧文件列表滚到哪了喵~
    pub cache_file_scroll: usize,
    pub download_jobs: Vec<DownloadJob>,
    pub download_history: Vec<DownloadRecord>,
    pub download_history_selected: usize,
    pub clone_target: Option<Repo>,
    pub local_clones: Vec<LocalClone>,
    pub local_clone_selected: usize,
    pub local_clone_loading: bool,
    pub local_clone_busy: Option<String>,
    pub local_clone_delete: Option<LocalClone>,
    pub editing_local_clone_dir: bool,
    pub local_clone_dir_input: TextInput,
    pub local_clone_input: TextInput,
    pub local_clone_error: Option<String>,
    pub local_clone_branches: Vec<String>,
    pub local_clone_branch_selected: usize,
    pub local_clone_branch_loading: bool,
    pub star_loading: Option<String>,
    pub language_selected: usize,
    pub language_offset: usize,
    pub language_viewport: usize,
    pub repo_languages: Vec<LanguageStat>,
    pub repo_languages_loading: Option<String>,
    pub repo_languages_fetched_at: Option<i64>,
    pub repo_language_offset: usize,
    pub repo_language_viewport: usize,
    pub topics_scroll: u16,
    pub topics_scroll_max: u16,

    pub user_stars_login: Option<String>,
    pub user_stars: Vec<Repo>,
    pub user_stars_loading: Option<String>,
    pub user_stars_fetched_at: Option<i64>,
    pub user_stars_selected: usize,
    pub user_stars_filter: TextInput,
    pub user_stars_filter_focus: bool,

    pub stargazers_repo: Option<Repo>,
    pub stargazers: Vec<User>,
    pub stargazers_loading: Option<String>,
    pub stargazers_fetched_at: Option<i64>,
    pub stargazers_selected: usize,
    pub stargazers_filter: TextInput,
    pub stargazers_filter_focus: bool,

    pub user_loading: bool,
    pub repos_loading: bool,
    pub starred_loading: bool,
    pub search_loading: bool,
    pub trending_loading: bool,
    pub detail_loading: Option<String>,
    pub releases_loading: Option<String>,
    pub tags: Vec<Tag>,
    pub tags_loading: Option<String>,
    pub tags_fetched_at: Option<i64>,
    pub tag_repo: Option<Repo>,
    pub tag_selected: usize,
    pub tag_scroll: u16,
    pub forks: Vec<Repo>,
    pub forks_loading: Option<(String, u32)>,
    pub forks_fetched_at: Option<i64>,
    pub forks_repo: Option<Repo>,
    pub forks_page: u32,
    pub forks_has_more: bool,
    pub forks_error: Option<String>,
    pub forks_selected: usize,
    pub forks_viewport: usize,
    pub issue_filter: TextInput,
    pub issue_filter_focus: bool,
    pub commit_filter: TextInput,
    pub commit_filter_focus: bool,
    pub cancel_run: Option<WorkflowRun>,
    pub cancel_loading: bool,

    pub status: Status,
    /// 帮助页选中的分类下标喵~
    pub help_category: usize,
    pub hitboxes: Vec<HitBox>,
    pub hover: Option<Action>,
    pub layout: LayoutRects,
    pub started_at: Instant,
    pub last_click: Option<(Instant, String)>,
    pub detail_scroll_reset: bool,

    download_seq: u64,
    fetched_repos_at: Option<i64>,
    fetched_starred_at: Option<i64>,
    pending_detail: Option<PendingDetail>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl App {
    pub fn new(paths: Paths, theme_override: Option<String>) -> Self {
        Self::build(paths, theme_override, false)
    }

    pub fn settings(paths: Paths, theme_override: Option<String>) -> Self {
        Self::build(paths, theme_override, true)
    }

    fn build(paths: Paths, theme_override: Option<String>, settings_only: bool) -> Self {
        let config = Config::load(&paths);
        let star_folders = StarFoldersFile::load(&paths).folders;
        let theme_name = theme_override
            .filter(|value| Theme::exists(&paths, value))
            .unwrap_or_else(|| config.theme.clone());
        let mut theme = Theme::load(&paths, &theme_name);
        theme.transparent = config.transparent;
        let themes = Theme::available(&paths);
        let client = if settings_only {
            ApiClient::without_auth(config.proxy.clone())
        } else {
            ApiClient::new(config.proxy.clone())
        };
        let cache = Cache::new(paths.cache_dir().to_path_buf());
        let cache_stats = cache.stats();
        let download_dir_initial = config.download_dir.clone();
        let clone_dir_initial = config.clone_dir.clone();
        let local_clone_dir_initial = config.local_clone_dir.clone();
        let download_history = config.download_history.clone();
        let start_page = if settings_only {
            Page::Settings
        } else {
            Page::from_default_name(&config.default_page)
        };
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            paths,
            config,
            theme,
            themes,
            client,
            cache,
            user: None,
            login: None,
            rate_limit: None,
            rate_loading: false,
            rate_fetched_at: None,
            action_repo: None,
            action_runs: Vec::new(),
            action_runs_loading: false,
            action_runs_fetched_at: None,
            action_rerun_loading: None,
            action_auto_refresh_at: None,
            action_selected: 0,
            action_jobs: Vec::new(),
            action_jobs_loading: None,
            action_jobs_for: None,
            action_jobs_fetched_at: None,
            action_jobs_scroll: 0,
            action_jobs_scroll_max: 0,
            action_run_detail: None,
            action_detail_job: 0,
            action_detail_scroll: 0,
            action_detail_scroll_max: 0,
            action_artifacts: Vec::new(),
            action_artifacts_loading: None,
            action_artifacts_for: None,
            action_artifacts_fetched_at: None,
            action_artifact_selected: 0,
            action_detail_focus: ActionDetailFocus::Jobs,
            action_log_job: None,
            action_log_text: String::new(),
            action_log_loading: None,
            action_log_error: None,
            action_log_scroll: 0,
            action_log_scroll_max: 0,
            action_log_scroll_x: 0,
            action_log_view_rows: 10,
            action_log_search: TextInput::new(""),
            action_log_search_focus: false,
            action_log_matches: Vec::new(),
            action_log_match_index: 0,
            action_workflows: Vec::new(),
            action_workflows_loading: false,
            action_workflows_fetched_at: None,
            workflow_selected: 0,
            workflow_ref: TextInput::new(""),
            workflow_ref_editing: false,
            workflow_inputs: TextInput::new("{}"),
            workflow_inputs_editing: false,
            workflow_running: false,
            workflow_error: None,
            notifications: Vec::new(),
            notifications_loading: None,
            notifications_fetched_at: None,
            notifications_all: false,
            notification_selected: 0,
            notification_marking: None,
            notifications_clearing: false,
            issues: Vec::new(),
            issues_loading: None,
            issues_fetched_at: None,
            issue_repo: None,
            issue_selected: 0,
            issue_kind: IssueKind::All,
            issue_state: IssueState::Open,
            new_issue_title: TextInput::new(""),
            new_issue_body: TextInput::new(""),
            new_issue_body_focus: false,
            new_issue_saving: false,
            new_issue_error: None,
            issue_open: None,
            issue_open_number: None,
            issue_comments: Vec::new(),
            issue_comments_loading: None,
            issue_timeline: Vec::new(),
            issue_timeline_loading: None,
            issue_detail_loading: None,
            issue_scroll: 0,
            issue_scroll_max: 0,
            issue_comment_input: TextInput::new(""),
            issue_comment_focus: false,
            issue_comment_saving: false,
            issue_action_loading: false,
            issue_pr_files: Vec::new(),
            issue_pr_files_loading: None,
            issue_pr_files_fetched_at: None,
            issue_pr_files_scroll: 0,
            gists: Vec::new(),
            gists_loading: false,
            gists_fetched_at: None,
            gist_selected: 0,
            gist_error: None,
            gist_detail: None,
            gist_detail_for: None,
            gist_detail_loading: None,
            gist_file_selected: 0,
            gist_scroll: 0,
            gist_scroll_max: 0,
            gist_desc_input: TextInput::new(""),
            gist_filename_input: TextInput::new("gistfile1.txt"),
            gist_content_input: TextInput::new(""),
            gist_field: GistField::Description,
            gist_public: false,
            gist_saving: false,
            gist_create_error: None,
            gist_delete: None,
            gist_deleting: false,
            compare_repo: None,
            compare_base: String::new(),
            compare_head: String::new(),
            compare_focus: CompareSide::Base,
            compare_result: None,
            compare_loading: false,
            compare_error: None,
            compare_view: CompareView::Commits,
            compare_selected: 0,
            compare_scroll: 0,
            compare_scroll_max: 0,
            compare_fetched_for: None,
            branch_pick_side: None,
            pull_created: None,
            pull_title: TextInput::new(""),
            pull_body: TextInput::new(""),
            pull_draft: false,
            pull_field: PullField::Title,
            pull_saving: false,
            pull_error: None,
            file_repo: None,
            file_path: String::new(),
            file_branch: String::new(),
            file_view: None,
            file_loading: None,
            file_error: None,
            file_wrap: false,
            file_scroll: 0,
            file_scroll_max: 0,
            file_h_scroll: 0,
            file_h_max: 0,
            file_markdown: false,
            file_md_search: TextInput::new(""),
            file_md_search_focus: false,
            file_md_matches: Vec::new(),
            file_md_match_index: 0,
            file_md_viewport: 0,
            file_md_width: 40,
            file_render_cache: None,
            network_login: None,
            network_tab: NetworkTab::Followers,
            network_users: Vec::new(),
            network_orgs: Vec::new(),
            network_loading: None,
            network_selected: 0,
            network_following: None,
            network_follow_loading: None,
            network_known_following: HashSet::new(),
            network_details: HashSet::new(),
            profile_login: None,
            profile_user: None,
            profile_following: None,
            profile_follow_loading: None,
            profile_user_loading: false,
            profile_repos: Vec::new(),
            profile_repos_loading: false,
            profile_filter: TextInput::new(""),
            profile_error: None,
            profile_selected: 0,
            profile_return_page: Page::Repositories,
            fork_repo: None,
            fork_loading: None,
            delete_repo: None,
            delete_loading: None,
            cache_row: 0,
            page: start_page,
            return_page: start_page,
            overlay: None,
            overlay_since: Instant::now(),
            overlay_anim_key: None,
            language_overlay_since: Instant::now(),
            language_overlay_closing: None,
            palette_input: TextInput::new(""),
            palette_selected: 0,
            theme_selected: 0,
            home_selected: 0,
            nav_offset: start_page.nav_index().unwrap_or(0),
            pin_cache: Vec::new(),
            recent_cache: Vec::new(),
            pin_loading: Vec::new(),
            should_quit: false,
            exit_dir: None,
            settings_only,
            repos: Vec::new(),
            starred: Vec::new(),
            search_results: Vec::new(),
            search_total: None,
            search_scope: SearchScope::Repositories,
            search_users: Vec::new(),
            search_user_total: None,
            search_user_sort: UserSort::BestMatch,
            search_user_selected: 0,
            search_user_loading: false,
            search_user_details: HashSet::new(),
            search_submitted: None,
            search_input: TextInput::new(""),
            search_filter: TextInput::new(""),
            search_focus: start_page == Page::Search,
            trending: Vec::new(),
            trending_total: None,
            trending_filter: TextInput::new(""),
            trending_period: TrendingPeriod::Weekly,
            trending_selected: 0,
            repo_filter: TextInput::new(""),
            star_filter: TextInput::new(""),
            star_folders,
            star_folder_filter: StarFolderFilter::All,
            star_folders_selected: 0,
            star_folder_target: None,
            star_folder_editing: None,
            star_folder_input: TextInput::new(""),
            star_folder_pending_delete: None,
            star_folder_error: None,
            list_filter_focus: false,
            release_filter: TextInput::new(""),
            release_filter_focus: false,
            release_asset_filter: TextInput::new(""),
            release_asset_filter_focus: false,
            release_asset_delete: None,
            release_asset_deleting: false,
            release_asset_error: None,
            search_sort: SearchSort::BestMatch,
            repo_sort: RepoSort::Updated,
            star_sort: StarSort::Starred,
            language_filter: None,
            repo_selected: 0,
            star_selected: 0,
            search_selected: 0,
            list_offset: 0,
            viewport_cards: 4,
            detail: None,
            detail_for: None,
            detail_fetched_at: None,
            releases: Vec::new(),
            releases_fetched_at: None,
            releases_page: 0,
            releases_has_more: true,
            releases_loading_page: 0,
            release_selected: 0,
            release_asset_selected: 0,
            release_asset_scroll: 0,
            release_scroll: 0,
            release_scroll_max: 0,
            detail_scroll: 0,
            detail_scroll_max: 0,
            page_repo: None,
            page_scroll: 0,
            page_scroll_max: 0,
            repo_actions_offset: 0,
            repo_pane: RepoPane::Releases,
            tree: None,
            tree_for: None,
            tree_branch: String::new(),
            tree_fetched_at: None,
            tree_loading: None,
            tree_dirs: HashMap::new(),
            tree_dirs_fetched_at: HashMap::new(),
            tree_dir: String::new(),
            tree_selected: 0,
            tree_scroll: 0,
            tree_scroll_max: 0,
            tree_view_rows: 4,
            tree_fullscreen: false,
            tree_search: TextInput::new(""),
            tree_search_focus: false,
            tree_search_entries: Vec::new(),
            tree_search_for: None,
            tree_search_loading: None,
            tree_search_fetched_at: None,
            tree_search_error: None,
            tree_search_selected: 0,
            tree_search_filtered: Vec::new(),
            tree_search_viewport: 0,
            readme: None,
            readme_for: None,
            readme_branch: String::new(),
            readme_fetched_at: None,
            readme_loading: None,
            readme_scroll: 0,
            readme_scroll_max: 0,
            readme_fullscreen: false,
            releases_fullscreen: false,
            branches: Vec::new(),
            branches_loading: None,
            branches_fetched_at: None,
            branch_selected: 0,
            branch_offset: 0,
            branch_viewport: 12,
            branch_filter: TextInput::new(""),
            branch_filter_focus: false,
            branch_repo: None,
            branch_return: Page::Repo,
            commits: Vec::new(),
            commits_loading: None,
            commits_page: 0,
            commits_has_more: true,
            commits_viewport: 10,
            commits_fetched_at: None,
            commit_repo: None,
            commit_branch: String::new(),
            commit_selected: 0,
            commit_scroll: 0,
            commit_scroll_max: 0,
            commit_statuses: HashMap::new(),
            commit_tags: HashMap::new(),
            commit_tags_loading: None,
            commit_tags_fetched_at: None,
            commit_detail_focus_files: false,
            commit_detail: None,
            commit_detail_for: None,
            commit_detail_loading: None,
            commit_file: None,
            commit_file_from_detail: false,
            commit_file_scroll: 0,
            commit_file_scroll_max: 0,
            pending_commit_detail: None,
            repo_edit: None,
            release_draft: None,
            settings_row: 0,
            settings_category: 0,
            editing_proxy: false,
            proxy_input: TextInput::new(""),
            editing_download_dir: false,
            download_input: TextInput::new(download_dir_initial),
            editing_clone_dir: false,
            clone_input: TextInput::new(clone_dir_initial),
            config_dirty: false,
            cache_stats,
            cache_stats_at: None,
            cache_entries: Vec::new(),
            cache_file_scroll: 0,
            download_jobs: Vec::new(),
            download_history,
            download_history_selected: 0,
            clone_target: None,
            local_clones: Vec::new(),
            local_clone_selected: 0,
            local_clone_loading: false,
            local_clone_busy: None,
            local_clone_delete: None,
            editing_local_clone_dir: false,
            local_clone_dir_input: TextInput::new(local_clone_dir_initial),
            local_clone_input: TextInput::new(""),
            local_clone_error: None,
            local_clone_branches: Vec::new(),
            local_clone_branch_selected: 0,
            local_clone_branch_loading: false,
            star_loading: None,
            language_selected: 0,
            language_offset: 0,
            language_viewport: 12,
            repo_languages: Vec::new(),
            repo_languages_loading: None,
            repo_languages_fetched_at: None,
            repo_language_offset: 0,
            repo_language_viewport: 12,
            topics_scroll: 0,
            topics_scroll_max: 0,
            user_stars_login: None,
            user_stars: Vec::new(),
            user_stars_loading: None,
            user_stars_fetched_at: None,
            user_stars_selected: 0,
            user_stars_filter: TextInput::new(""),
            user_stars_filter_focus: false,
            stargazers_repo: None,
            stargazers: Vec::new(),
            stargazers_loading: None,
            stargazers_fetched_at: None,
            stargazers_selected: 0,
            stargazers_filter: TextInput::new(""),
            stargazers_filter_focus: false,
            user_loading: false,
            repos_loading: false,
            starred_loading: false,
            search_loading: false,
            trending_loading: false,
            detail_loading: None,
            releases_loading: None,
            tags: Vec::new(),
            tags_loading: None,
            tags_fetched_at: None,
            tag_repo: None,
            tag_selected: 0,
            tag_scroll: 0,
            forks: Vec::new(),
            forks_loading: None,
            forks_fetched_at: None,
            forks_repo: None,
            forks_page: 0,
            forks_has_more: true,
            forks_error: None,
            forks_selected: 0,
            forks_viewport: 14,
            issue_filter: TextInput::new(""),
            issue_filter_focus: false,
            commit_filter: TextInput::new(""),
            commit_filter_focus: false,
            cancel_run: None,
            cancel_loading: false,
            status: Status {
                text: if settings_only {
                    "全局设置喵~改完按 Ctrl+S 保存哦喵~".to_string()
                } else {
                    "准备就绪，人家先看看缓存里有什么喵~".to_string()
                },
                kind: StatusKind::Info,
            },
            help_category: 0,
            hitboxes: Vec::new(),
            hover: None,
            layout: LayoutRects::default(),
            started_at: Instant::now(),
            last_click: None,
            detail_scroll_reset: false,
            download_seq: 0,
            fetched_repos_at: None,
            fetched_starred_at: None,
            pending_detail: None,
            tx,
            rx,
        };
        app.boot();
        app
    }

    fn boot(&mut self) {
        if self.settings_only {
            self.refresh_cache_stats();
            return;
        }
        if !self.client.token_present() {
            self.set_status(
                StatusKind::Error,
                "还没有登录 GitHub，只能看公开内容哦喵~先在终端跑一下 gh auth login 嘛喵~",
            );
        }

        if let Some(cached) = self.cache.load::<User>("user") {
            self.user = Some(cached.data.clone());
            self.login = Some(cached.data.login.clone());
            self.load_account_cache();
        }
        if let Some(cached) = self.cache.load::<RateLimit>("rate_limit") {
            self.rate_limit = Some(cached.data);
            self.rate_fetched_at = Some(cached.fetched_at);
        }

        if self.client.token_present() {
            self.fetch_user();
            self.fetch_rate_limit(false);
            if self.login.is_some() {
                self.fetch_repos_if_needed(false);
                self.fetch_starred_if_needed(false);
            }
        }

        self.load_notifications_cache();
        self.fetch_notifications(false);
        if self.page == Page::Home {
            self.sync_pins();
            self.fetch_repos_if_needed(false);
            self.fetch_starred_if_needed(false);
        }
        if self.page == Page::Insights {
            self.fetch_rate_limit(false);
        }
        if self.page == Page::Trending {
            self.fetch_trending(false);
        }
        if self.page == Page::LocalClones {
            self.refresh_local_clones(true);
        }
        self.schedule_selected_detail();
        self.refresh_cache_stats();
    }

    fn load_account_cache(&mut self) {
        let Some(login) = self.login.clone() else {
            return;
        };
        if let Some(cached) = self.cache.load::<Vec<Repo>>(&repos_cache_key(&login)) {
            self.repos = cached.data;
            self.fetched_repos_at = Some(cached.fetched_at);
        }
        if let Some(cached) = self.cache.load::<Vec<Repo>>(&starred_cache_key(&login)) {
            self.starred = cached.data;
            self.fetched_starred_at = Some(cached.fetched_at);
        }
        if self.client.token_present() && self.starred.iter().any(|repo| repo.starred_at.is_none())
        {
            self.fetched_starred_at = None;
        }
        self.clamp_selection();
        self.schedule_selected_detail();
    }

    pub fn drain_messages(&mut self) -> bool {
        let mut any = false;
        while let Ok(message) = self.rx.try_recv() {
            any = true;
            self.handle_message(message);
        }
        any
    }

    fn handle_message(&mut self, message: Msg) {
        match message {
            Msg::User(result) => {
                self.user_loading = false;
                match result {
                    Ok(user) => {
                        let login = user.login.clone();
                        let changed = self.login.as_deref() != Some(login.as_str());
                        self.user = Some(user);
                        self.login = Some(login.clone());
                        let _ = self.cache.save("user", self.user.as_ref().unwrap());
                        if changed {
                            self.repos.clear();
                            self.starred.clear();
                            self.repo_selected = 0;
                            self.star_selected = 0;
                            self.fetched_repos_at = None;
                            self.fetched_starred_at = None;
                            self.detail = None;
                            self.detail_for = None;
                            self.releases.clear();
                            self.load_account_cache();
                        }
                        self.set_status(
                            StatusKind::Ok,
                            &format!("已经连上 GitHub，当前账号是 {}喵~", login),
                        );
                        if self.repos.is_empty() || self.repos_stale() {
                            self.fetch_repos_if_needed(false);
                        }
                        if self.starred.is_empty() || self.starred_stale() {
                            self.fetch_starred_if_needed(false);
                        }
                    }
                    Err(error) => {
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::Repos { login, result } => {
                if self.login.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.repos_loading = false;
                match result {
                    Ok(repos) => {
                        let selected_name =
                            self.selected_repo().map(|repo| repo.display_full_name());
                        self.repos = repos;
                        self.fetched_repos_at = Some(now_epoch());
                        let _ = self.cache.save(&repos_cache_key(&login), &self.repos);
                        self.restore_selection(selected_name);
                        self.clamp_selection();
                        self.schedule_selected_detail();
                        self.refresh_cache_stats();
                        self.set_status(
                            StatusKind::Ok,
                            &format!("仓库都搬过来啦，一共 {} 个呢喵~", self.repos.len()),
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Starred { login, result } => {
                if self.login.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.starred_loading = false;
                match result {
                    Ok(repos) => {
                        let selected_name =
                            self.selected_repo().map(|repo| repo.display_full_name());
                        self.starred = repos;
                        self.fetched_starred_at = Some(now_epoch());
                        let _ = self.cache.save(&starred_cache_key(&login), &self.starred);
                        self.restore_selection(selected_name);
                        self.clamp_selection();
                        self.schedule_selected_detail();
                        self.refresh_cache_stats();
                        self.set_status(
                            StatusKind::Ok,
                            &format!("星星都整理好啦，一共 {} 个哦喵~", self.starred.len()),
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Search {
                query,
                sort,
                result,
            } => {
                if self.search_submitted.as_deref() != Some(query.as_str())
                    || self.search_sort != sort
                    || self.search_scope != SearchScope::Repositories
                {
                    return;
                }
                self.search_loading = false;
                match result {
                    Ok(outcome) => {
                        self.search_results = outcome.items;
                        self.search_total = Some(outcome.total);
                        self.search_selected = 0;
                        self.list_offset = 0;
                        let key = repo_search_key(&query, sort, self.config.search_forks);
                        let response = SearchResponse {
                            total_count: outcome.total,
                            incomplete_results: false,
                            items: self.search_results.clone(),
                        };
                        let _ = self.cache.save(&key, &response);
                        self.refresh_cache_stats();
                        self.schedule_selected_detail();
                        if self.search_results.is_empty() {
                            self.set_status(
                                StatusKind::Info,
                                "没有找到符合条件的仓库呢，换个词试试嘛喵~",
                            );
                        } else {
                            self.set_status(
                                StatusKind::Ok,
                                &format!(
                                    "找到 {} 个仓库，人家先摆出前 100 个，可以分页翻喵~",
                                    outcome.total
                                ),
                            );
                        }
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::SearchUsers {
                query,
                sort,
                result,
            } => {
                if self.search_submitted.as_deref() != Some(query.as_str())
                    || self.search_user_sort != sort
                    || self.search_scope != SearchScope::Users
                {
                    return;
                }
                self.search_user_loading = false;
                match result {
                    Ok(outcome) => {
                        self.search_users = outcome.items;
                        self.search_user_total = Some(outcome.total);
                        self.search_user_selected = 0;
                        self.clamp_selection();
                        self.hydrate_search_users();
                        let key = user_search_key(&query, sort);
                        let response = UserSearchResponse {
                            total_count: outcome.total,
                            incomplete_results: false,
                            items: self.search_users.clone(),
                        };
                        let _ = self.cache.save(&key, &response);
                        self.refresh_cache_stats();
                        if self.search_users.is_empty() {
                            self.set_status(
                                StatusKind::Info,
                                "没有找到符合条件的用户呢，换个词试试嘛喵~",
                            );
                        } else {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("找到 {} 个用户，人家先摆出前 100 个喵~", outcome.total),
                            );
                        }
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::SearchUserDetails { result } => match result {
                Ok(details) => {
                    for detail in details {
                        let login = detail.login.clone();
                        if let Some(user) = self
                            .search_users
                            .iter_mut()
                            .find(|user| user.login == login)
                        {
                            user.name = detail.name;
                            user.bio = detail.bio;
                            user.company = detail.company;
                            user.location = detail.location;
                            user.followers = detail.followers;
                            user.following = detail.following;
                            user.public_repos = detail.public_repos;
                        }
                        self.search_user_details.insert(login);
                    }
                }
                Err(error) => {
                    if self.page == Page::Search
                        && self.search_scope == SearchScope::Users
                        && self.client.token_present()
                    {
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            },
            Msg::Trending { period, result } => {
                self.trending_loading = false;
                if self.trending_period != period {
                    if self.page == Page::Trending {
                        self.fetch_trending(false);
                    }
                    return;
                }
                match result {
                    Ok(outcome) => {
                        self.trending = outcome.items;
                        self.trending_total = Some(outcome.total);
                        self.trending_selected = 0;
                        if self.page == Page::Trending {
                            self.list_offset = 0;
                        }
                        let response = SearchResponse {
                            total_count: outcome.total,
                            incomplete_results: false,
                            items: self.trending.clone(),
                        };
                        let _ = self.cache.save(&trending_key(period), &response);
                        self.refresh_cache_stats();
                        if self.page == Page::Trending {
                            self.schedule_selected_detail();
                        }
                        if self.trending.is_empty() {
                            self.set_status(
                                StatusKind::Info,
                                "这段时间没有热门仓库喵~换个时段看看嘛~",
                            );
                        } else {
                            self.set_status(
                                StatusKind::Ok,
                                &format!(
                                    "{}的热门仓库前 100 个已经摆好啦喵~",
                                    period.short_label()
                                ),
                            );
                        }
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Commits {
                name,
                branch,
                page,
                result,
            } => {
                // 旧仓库 / 旧分支 / 被刷新顶替的响应直接丢掉，别把新列表搅乱喵~
                let matches_loading = self.commits_loading.as_ref().is_some_and(
                    |(loading_name, loading_branch, loading_page)| {
                        loading_name == &name && loading_branch == &branch && *loading_page == page
                    },
                );
                if !matches_loading {
                    return;
                }
                self.commits_loading = None;
                let current = self.commit_repo.as_ref().map(Repo::display_full_name);
                if current.as_deref() != Some(name.as_str()) || self.commit_branch != branch {
                    return;
                }
                match result {
                    Ok(mut items) => {
                        sort_commits_by_date(&mut items);
                        let count = items.len();
                        let previous_sha = if page <= 1 {
                            self.selected_commit().map(|commit| commit.sha)
                        } else {
                            None
                        };
                        let added;
                        if page <= 1 {
                            added = items.len();
                            self.commits = items;
                            self.commits_page = 1;
                        } else {
                            // 下一页接在后面，重复的提交只留一份喵~
                            let known: std::collections::HashSet<String> = self
                                .commits
                                .iter()
                                .map(|commit| commit.sha.clone())
                                .collect();
                            let before = self.commits.len();
                            self.commits.extend(
                                items
                                    .into_iter()
                                    .filter(|commit| !known.contains(&commit.sha)),
                            );
                            added = self.commits.len().saturating_sub(before);
                            sort_commits_by_date(&mut self.commits);
                            self.commits_page = page;
                        }
                        let page_size = self.config.commit_limit.clamp(10, 100);
                        self.commits_has_more = count >= page_size && (page <= 1 || added > 0);
                        self.commits_fetched_at = Some(now_epoch());
                        let _ = self
                            .cache
                            .save(&commits_cache_key(&name, &branch), &self.commits);
                        if let Some(sha) = previous_sha.as_deref() {
                            let filtered = self.commit_indices();
                            let restored = filtered.iter().position(|index| {
                                self.commits
                                    .get(*index)
                                    .is_some_and(|commit| commit.sha.as_str() == sha)
                            });
                            if let Some(position) = restored {
                                self.commit_selected = position;
                            } else {
                                self.clamp_commit_selection();
                            }
                        } else {
                            self.clamp_commit_selection();
                        }
                        if page <= 1 {
                            self.commit_scroll = 0;
                            self.commit_scroll_max = 0;
                        }
                        self.refresh_cache_stats();
                        self.fetch_commit_statuses();
                        if matches!(
                            self.page,
                            Page::Commits | Page::CommitDetail | Page::CommitFile
                        ) {
                            if page <= 1 {
                                self.schedule_commit_detail(false);
                                self.set_status(
                                    StatusKind::Ok,
                                    &format!("{} 个提交已经摆好啦喵~", self.commits.len()),
                                );
                            } else if added > 0 {
                                self.set_status(
                                    StatusKind::Ok,
                                    &format!("又接上啦，现在一共 {} 个提交喵~", self.commits.len()),
                                );
                            } else {
                                self.set_status(StatusKind::Info, "已经到底啦，没有更多提交了喵~");
                            }
                        }
                    }
                    Err(error) => {
                        self.commits_has_more = false;
                        if matches!(
                            self.page,
                            Page::Commits | Page::CommitDetail | Page::CommitFile
                        ) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Branches { name, result } => {
                if self.branches_loading.as_deref() == Some(name.as_str()) {
                    self.branches_loading = None;
                }
                match result {
                    Ok(branches) => {
                        let _ = self.cache.save(&branches_cache_key(&name), &branches);
                        self.branches = branches;
                        self.branches_fetched_at = Some(now_epoch());
                        self.clamp_branch_selection();
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if self.page == Page::Branches
                            || self
                                .page_repo
                                .as_ref()
                                .map(Repo::display_full_name)
                                .as_deref()
                                == Some(name.as_str())
                        {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Detail { name, result } => {
                if self.detail_loading.as_deref() == Some(name.as_str()) {
                    self.detail_loading = None;
                }
                match result {
                    Ok(repo) => {
                        let key = repo.cache_key();
                        let _ = self.cache.save(&key, &repo);
                        self.refresh_cache_stats();
                        if self.matches_current_repo(&name) {
                            let extra_repo = repo.clone();
                            self.detail = Some(repo);
                            self.detail_for = Some(name);
                            self.detail_fetched_at = Some(now_epoch());
                            if self.page == Page::Repo {
                                self.schedule_repo_extras(&extra_repo, false);
                            }
                        }
                    }
                    Err(error) => {
                        if self.matches_current_repo(&name) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::UserStars { login, result } => {
                if self.user_stars_loading.as_deref() == Some(login.as_str()) {
                    self.user_stars_loading = None;
                }
                if self.user_stars_login.as_deref() != Some(login.as_str()) {
                    return;
                }
                match result {
                    Ok(repos) => {
                        let _ = self.cache.save(&user_stars_cache_key(&login), &repos);
                        self.user_stars = repos;
                        self.user_stars_fetched_at = Some(now_epoch());
                        self.clamp_user_star_selection();
                        self.refresh_cache_stats();
                        if self.page == Page::UserStars {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("星标仓库拿来啦，一共 {} 个喵~", self.user_stars.len()),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::UserStars {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Stargazers { name, result } => {
                if self.stargazers_loading.as_deref() == Some(name.as_str()) {
                    self.stargazers_loading = None;
                }
                if self
                    .stargazers_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name())
                    .as_deref()
                    != Some(name.as_str())
                {
                    return;
                }
                match result {
                    Ok(users) => {
                        let _ = self.cache.save(&stargazers_cache_key(&name), &users);
                        self.stargazers = users;
                        self.stargazers_fetched_at = Some(now_epoch());
                        self.clamp_stargazer_selection();
                        self.refresh_cache_stats();
                        if self.page == Page::Stargazers {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("找到 {} 位星标者喵~", self.stargazers.len()),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Stargazers {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Releases { name, page, result } => {
                if self.releases_loading.as_deref() == Some(name.as_str()) {
                    self.releases_loading = None;
                    self.releases_loading_page = 0;
                }
                match result {
                    Ok(releases) => {
                        let count = releases.len();
                        let has_more = count >= 10;
                        if self.matches_current_repo(&name) {
                            if page <= 1 {
                                self.releases = releases;
                            } else {
                                let known: std::collections::HashSet<u64> =
                                    self.releases.iter().map(|release| release.id).collect();
                                self.releases.extend(
                                    releases
                                        .into_iter()
                                        .filter(|release| !known.contains(&release.id)),
                                );
                            }
                            self.releases_page = page;
                            self.releases_has_more = has_more;
                            self.releases_fetched_at = Some(now_epoch());
                            self.clamp_release_selection();
                            let key = format!("releases_{}", key_part(&name));
                            let _ = self.cache.save(&key, &self.releases);
                            self.refresh_cache_stats();
                        }
                    }
                    Err(error) => {
                        if page > 1 {
                            self.releases_has_more = false;
                        }
                        if self.matches_current_repo(&name) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Tags { name, result } => {
                if self.tags_loading.as_deref() == Some(name.as_str()) {
                    self.tags_loading = None;
                }
                if self
                    .tag_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name())
                    .as_deref()
                    != Some(name.as_str())
                {
                    return;
                }
                match result {
                    Ok(tags) => {
                        if let Some(repo) = self.tag_repo.clone() {
                            let _ = self.cache.save(&repo.tags_cache_key(), &tags);
                        }
                        self.tags = tags;
                        self.tags_fetched_at = Some(now_epoch());
                        self.clamp_tag_selection();
                        self.refresh_cache_stats();
                        if self.page == Page::Tags {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("标签都拿来啦，一共 {} 个喵~", self.tags.len()),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Tags {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::CommitTags { name, result } => {
                if self.commit_tags_loading.as_deref() == Some(name.as_str()) {
                    self.commit_tags_loading = None;
                }
                if self
                    .commit_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name())
                    .as_deref()
                    != Some(name.as_str())
                {
                    return;
                }
                if let Ok(tags) = result {
                    if let Some(repo) = self.commit_repo.clone() {
                        let _ = self.cache.save(&repo.tags_cache_key(), &tags);
                    }
                    self.commit_tags = build_tag_map(&tags);
                    self.commit_tags_fetched_at = Some(now_epoch());
                }
            }
            Msg::Forks { name, page, result } => {
                if self
                    .forks_loading
                    .as_ref()
                    .is_some_and(|(loading, loading_page)| {
                        loading == &name && *loading_page == page
                    })
                {
                    self.forks_loading = None;
                }
                if self
                    .forks_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name())
                    .as_deref()
                    != Some(name.as_str())
                {
                    return;
                }
                match result {
                    Ok(items) => {
                        let count = items.len();
                        if page <= 1 {
                            self.forks = items;
                            self.forks_selected = 0;
                        } else {
                            self.forks.extend(items);
                        }
                        self.forks_page = self.forks_page.max(page);
                        self.forks_has_more = count >= FORKS_PER_PAGE;
                        self.forks_fetched_at = Some(now_epoch());
                        self.forks_error = None;
                        self.clamp_forks_selection();
                        if self.page == Page::Forks {
                            if page <= 1 {
                                self.set_status(
                                    StatusKind::Ok,
                                    &format!(
                                        "Fork 都拿来啦，先给 {} 个，往下滚继续抓喵~",
                                        self.forks.len()
                                    ),
                                );
                            } else {
                                self.set_status(
                                    StatusKind::Ok,
                                    &format!("又接上啦，现在一共 {} 个 Fork 喵~", self.forks.len()),
                                );
                            }
                        }
                    }
                    Err(error) => {
                        self.forks_has_more = false;
                        self.forks_error = Some(error.clone());
                        if self.page == Page::Forks {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Tree {
                name,
                branch,
                dir,
                result,
            } => {
                let was_loading = self.tree_loading.as_ref() == Some(&(name.clone(), dir.clone()));
                if was_loading {
                    self.tree_loading = None;
                }
                match result {
                    Ok(tree) => {
                        let _ = self
                            .cache
                            .save(&tree_dir_cache_key(&name, &branch, &dir), &tree);
                        self.refresh_cache_stats();
                        if self.matches_current_repo(&name) && branch == self.tree_branch {
                            let fetched_at = now_epoch();
                            self.tree_dirs.insert(dir.clone(), tree.tree.clone());
                            self.tree_dirs_fetched_at.insert(dir.clone(), fetched_at);
                            if self.tree_dir == dir {
                                self.tree = Some(tree);
                                self.tree_for = Some(name);
                                self.tree_fetched_at = Some(fetched_at);
                                let rows = self.tree_row_count();
                                self.tree_selected = self.tree_selected.min(rows.saturating_sub(1));
                                if was_loading {
                                    let label = if dir.is_empty() {
                                        "根目录".to_string()
                                    } else {
                                        format!("{}/", format::clean_text(&dir))
                                    };
                                    self.set_status(
                                        StatusKind::Ok,
                                        &format!("{label}的文件到啦喵~"),
                                    );
                                }
                            }
                        }
                    }
                    Err(error) => {
                        if self.matches_current_repo(&name)
                            && branch == self.tree_branch
                            && self.tree_dir == dir
                        {
                            self.tree = None;
                            self.tree_fetched_at = None;
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::TreeSearch {
                name,
                branch,
                result,
            } => {
                if self
                    .tree_search_loading
                    .as_ref()
                    .is_some_and(|(loading_name, loading_branch)| {
                        loading_name == &name && loading_branch == &branch
                    })
                {
                    self.tree_search_loading = None;
                }
                if self.tree_search_for.as_ref() != Some(&(name.clone(), branch.clone())) {
                    return;
                }
                match result {
                    Ok(tree) => {
                        let _ = self.cache.save(
                            &tree_recursive_cache_key(&name, &branch),
                            &tree,
                        );
                        self.tree_search_error = None;
                        self.tree_search_entries = tree.tree;
                        self.tree_search_fetched_at = Some(now_epoch());
                        self.refresh_tree_search_filter();
                        self.reset_tree_search_selection();
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        // 失败也要记下来，不然画帧时又会立刻重发请求变成死循环喵~
                        self.tree_search_error = Some(error.clone());
                        if self.page == Page::Repo {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Readme {
                name,
                branch,
                result,
            } => {
                if self.readme_loading.as_deref() == Some(name.as_str()) {
                    self.readme_loading = None;
                }
                match result {
                    Ok(readme) => {
                        let _ = self.cache.save(&readme_cache_key(&name, &branch), &readme);
                        self.refresh_cache_stats();
                        if self.matches_current_repo(&name) && branch == self.readme_branch {
                            self.readme = Some(readme);
                            self.readme_for = Some(name);
                            self.readme_fetched_at = Some(now_epoch());
                        }
                    }
                    Err(error) => {
                        if self.matches_current_repo(&name) && branch == self.readme_branch {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::StarToggled {
                name,
                starred,
                result,
            } => {
                if self.star_loading.as_deref() == Some(name.as_str()) {
                    self.star_loading = None;
                }
                match result {
                    Ok(()) => {
                        if starred {
                            if let Some(repo) = self
                                .page_repo
                                .clone()
                                .or_else(|| self.selected_repo())
                                .or_else(|| self.detail.clone())
                                && !self
                                    .starred
                                    .iter()
                                    .any(|item| item.display_full_name() == name)
                            {
                                self.starred.insert(0, repo);
                            }
                        } else {
                            self.starred.retain(|item| item.display_full_name() != name);
                        }
                        let kept_in_folders = self.repo_in_any_star_folder(&name);
                        if let Some(login) = self.login.clone() {
                            let _ = self.cache.save(&starred_cache_key(&login), &self.starred);
                        }
                        self.clamp_selection();
                        self.refresh_cache_stats();
                        let message = if starred {
                            "收藏好啦，这颗星星已经记在人家的小本本上啦喵~".to_string()
                        } else if kept_in_folders {
                            "取消收藏啦，收藏夹里的分类还留着喵~".to_string()
                        } else {
                            "取消收藏啦，星星还给 GitHub 了喵~".to_string()
                        };
                        self.set_status(StatusKind::Ok, &message);
                        self.schedule_selected_detail();
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::ProfileUser { login, result } => {
                if self.profile_login.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.profile_user_loading = false;
                match result {
                    Ok(user) => {
                        self.profile_user = Some(user);
                        self.profile_error = None;
                    }
                    Err(error) => {
                        self.profile_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::ProfileRepos { login, result } => {
                if self.profile_login.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.profile_repos_loading = false;
                match result {
                    Ok(repos) => {
                        self.profile_repos = repos;
                        self.clamp_selection();
                        self.follow_selection();
                    }
                    Err(error) => {
                        self.profile_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::RepoForked { name, result } => {
                if self.fork_loading.as_deref() == Some(name.as_str()) {
                    self.fork_loading = None;
                }
                match result {
                    Ok(repo) => {
                        self.overlay = None;
                        self.fork_repo = None;
                        let own = self
                            .login
                            .as_deref()
                            .is_some_and(|login| login.eq_ignore_ascii_case(repo.owner_name()));
                        if own {
                            if let Some(existing) = self.repos.iter_mut().find(|item| {
                                item.id == repo.id
                                    || item.display_full_name() == repo.display_full_name()
                            }) {
                                *existing = repo.clone();
                            } else {
                                self.repos.insert(0, repo.clone());
                            }
                            if let Some(login) = self.login.clone() {
                                let _ = self.cache.save(&repos_cache_key(&login), &self.repos);
                            }
                            let _ = self.cache.save(&repo.cache_key(), &repo);
                            self.refresh_cache_stats();
                        }
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "Fork 好啦：{} 已经放进你的仓库列表喵~",
                                repo.display_full_name()
                            ),
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::RepoDeleted { name, result } => {
                if self.delete_loading.as_deref() == Some(name.as_str()) {
                    self.delete_loading = None;
                }
                match result {
                    Ok(()) => {
                        self.overlay = None;
                        self.delete_repo = None;
                        self.finish_deleted_repo(&name);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::RateLimit(result) => {
                self.rate_loading = false;
                match result {
                    Ok(rate) => {
                        self.rate_limit = Some(rate.clone());
                        self.rate_fetched_at = Some(now_epoch());
                        let _ = self.cache.save("rate_limit", &rate);
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if self.page == Page::Account {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::RepoUpdated(result) => {
                if let Some(edit) = self.repo_edit.as_mut() {
                    edit.saving = false;
                }
                match result {
                    Ok(repo) => {
                        self.apply_updated_repo(repo);
                        self.repo_edit = None;
                        self.overlay = None;
                        self.set_status(StatusKind::Ok, "仓库信息改好啦，GitHub 那边已经记上了喵~");
                    }
                    Err(error) => {
                        if let Some(edit) = self.repo_edit.as_mut() {
                            edit.error = Some(error.clone());
                        } else {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::ReleasePublished { repo, result } => {
                let repo_obj = self.release_draft.as_ref().map(|draft| draft.repo.clone());
                if let Some(draft) = self.release_draft.as_mut() {
                    draft.publishing = false;
                }
                match result {
                    Ok((release, uploaded, _deleted, asset_error)) => {
                        self.release_draft = None;
                        self.overlay = None;
                        if let Some(repo_obj) = repo_obj.or_else(|| self.repo_by_name(&repo)) {
                            self.fetch_releases(&repo_obj);
                        }
                        if let Some(error) = asset_error {
                            self.set_status(StatusKind::Error, &format!("发行版建好啦，但{error}"));
                        } else if uploaded == 0 {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("{} {} 发布好啦喵~", repo, release.tag_name),
                            );
                        } else {
                            self.set_status(
                                StatusKind::Ok,
                                &format!(
                                    "{} {} 发布好啦，{uploaded} 个附件也传上去啦喵~",
                                    repo, release.tag_name
                                ),
                            );
                        }
                    }
                    Err(error) => {
                        if let Some(draft) = self.release_draft.as_mut() {
                            draft.error = Some(error.clone());
                        }
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::ReleaseUpdated { repo, result } => {
                let repo_obj = self.release_draft.as_ref().map(|draft| draft.repo.clone());
                if let Some(draft) = self.release_draft.as_mut() {
                    draft.publishing = false;
                }
                match result {
                    Ok((release, uploaded, deleted, asset_error)) => {
                        self.release_draft = None;
                        self.overlay = None;
                        if let Some(repo_obj) = repo_obj.or_else(|| self.repo_by_name(&repo)) {
                            self.fetch_releases(&repo_obj);
                        }
                        if let Some(error) = asset_error {
                            self.set_status(StatusKind::Error, &format!("发行版改好啦，但{error}"));
                        } else {
                            let mut notes = Vec::new();
                            if uploaded > 0 {
                                notes.push(format!("又传了 {uploaded} 个附件"));
                            }
                            if deleted > 0 {
                                notes.push(format!("删掉 {deleted} 个附件"));
                            }
                            let suffix = if notes.is_empty() {
                                String::new()
                            } else {
                                format!("，{}", notes.join("，"))
                            };
                            self.set_status(
                                StatusKind::Ok,
                                &format!("{} {} 改好啦{suffix}喵~", repo, release.tag_name),
                            );
                        }
                    }
                    Err(error) => {
                        if let Some(draft) = self.release_draft.as_mut() {
                            draft.error = Some(error.clone());
                        }
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::ReleaseAssetDeleted {
                repo,
                asset_name,
                asset_id,
                result,
            } => {
                self.release_asset_deleting = false;
                match result {
                    Ok(()) => {
                        if let Some(release) = self.releases.get_mut(self.release_selected) {
                            release.assets.retain(|asset| asset.id != asset_id);
                        }
                        self.clamp_release_asset_selection();
                        self.overlay = None;
                        self.release_asset_delete = None;
                        self.release_asset_error = None;
                        if let Some(repo_obj) = self.repo_by_name(&repo) {
                            self.fetch_releases(&repo_obj);
                        }
                        self.set_status(StatusKind::Ok, &format!("附件 {asset_name} 删掉啦喵~"));
                    }
                    Err(error) => {
                        self.release_asset_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::ActionRuns { name, result } => {
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                self.action_runs_loading = false;
                match result {
                    Ok(runs) => {
                        let _ = self.cache.save(&actions_cache_key(&name), &runs);
                        let selected_id = self.selected_action_run().map(|run| run.id);
                        let tracked_id = self
                            .action_run_detail
                            .as_ref()
                            .map(|run| run.id)
                            .or(selected_id);
                        let before = tracked_id.and_then(|id| {
                            self.action_runs
                                .iter()
                                .find(|run| run.id == id)
                                .map(|run| (run.status.clone(), run.updated_at.clone()))
                        });
                        self.action_runs = runs;
                        self.action_runs_fetched_at = Some(now_epoch());
                        self.action_selected = self
                            .action_selected
                            .min(self.action_runs.len().saturating_sub(1));
                        // 详情里看的 run 也要换成最新状态，别让页面停在旧数据喵~
                        let mut synced = false;
                        if let Some(detail) = self.action_run_detail.as_mut()
                            && let Some(updated) = self
                                .action_runs
                                .iter()
                                .find(|run| run.id == detail.id)
                        {
                            *detail = updated.clone();
                            if let Some(index) =
                                self.action_runs.iter().position(|run| run.id == detail.id)
                            {
                                self.action_selected = index;
                            }
                            synced = true;
                        }
                        // 刷新后新记录插到前面时，按 id 找回原来挑中的那条喵~
                        if !synced
                            && let Some(index) = selected_id.and_then(|id| {
                                self.action_runs.iter().position(|run| run.id == id)
                            })
                        {
                            self.action_selected = index;
                        }
                        let changed = tracked_id
                            .and_then(|id| {
                                self.action_runs
                                    .iter()
                                    .find(|run| run.id == id)
                                    .map(|run| (run.status.clone(), run.updated_at.clone()))
                            })
                            .zip(before)
                            .is_some_and(|(now, old)| now != old);
                        if changed {
                            self.action_jobs_fetched_at = None;
                            self.action_artifacts_fetched_at = None;
                        }
                        self.refresh_cache_stats();
                        self.schedule_action_jobs(false);
                        if self.page == Page::ActionRunDetail {
                            self.schedule_action_artifacts(false);
                        }
                    }
                    Err(error) => {
                        if matches!(self.page, Page::Actions | Page::ActionRunDetail) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::ActionJobs {
                name,
                run_id,
                result,
            } => {
                if self.action_jobs_loading == Some(run_id) {
                    self.action_jobs_loading = None;
                }
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(jobs) => {
                        let _ = self.cache.save(&action_jobs_cache_key(run_id), &jobs);
                        let current = if self.page == Page::ActionRunDetail {
                            self.action_run_detail
                                .as_ref()
                                .map(|run| run.id)
                                .or_else(|| self.selected_action_run().map(|run| run.id))
                        } else {
                            self.selected_action_run()
                                .map(|run| run.id)
                                .or_else(|| self.action_run_detail.as_ref().map(|run| run.id))
                        };
                        if current == Some(run_id) {
                            let same_run = self.action_jobs_for == Some(run_id);
                            self.action_jobs = jobs;
                            self.action_jobs_for = Some(run_id);
                            self.action_jobs_fetched_at = Some(now_epoch());
                            if !same_run {
                                self.action_jobs_scroll = 0;
                                self.action_jobs_scroll_max = 0;
                            }
                            // 日志页上的任务快照也顺手更新，别留着旧状态喵~
                            if let Some(log_job) = self.action_log_job.as_mut()
                                && let Some(updated) =
                                    self.action_jobs.iter().find(|job| job.id == log_job.id)
                            {
                                *log_job = updated.clone();
                            }
                        }
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if matches!(self.page, Page::Actions | Page::ActionRunDetail) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::ActionArtifacts {
                name,
                run_id,
                result,
            } => {
                if self.action_artifacts_loading == Some(run_id) {
                    self.action_artifacts_loading = None;
                }
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(artifacts) => {
                        let _ = self
                            .cache
                            .save(&action_artifacts_cache_key(run_id), &artifacts);
                        let current = self
                            .action_run_detail
                            .as_ref()
                            .map(|run| run.id)
                            .or_else(|| self.selected_action_run().map(|run| run.id));
                        if current == Some(run_id) {
                            let same_run = self.action_artifacts_for == Some(run_id);
                            let previous = self.action_artifact_selected;
                            self.action_artifacts = artifacts;
                            self.action_artifacts_for = Some(run_id);
                            self.action_artifacts_fetched_at = Some(now_epoch());
                            self.action_artifact_selected = if same_run {
                                previous.min(self.action_artifacts.len().saturating_sub(1))
                            } else {
                                0
                            };
                        }
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if matches!(self.page, Page::Actions | Page::ActionRunDetail) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::ActionJobLog { job_id, result } => {
                if self.action_log_loading == Some(job_id) {
                    self.action_log_loading = None;
                }
                if self.action_log_job.as_ref().map(|job| job.id) != Some(job_id) {
                    return;
                }
                match result {
                    Ok(text) => {
                        self.action_log_text = text;
                        self.action_log_error = None;
                        self.action_log_scroll = 0;
                        self.action_log_scroll_x = 0;
                        self.recompute_action_log_matches();
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "任务日志读好啦，一共 {} 行喵~ j/k 慢慢翻~",
                                self.action_log_line_count()
                            ),
                        );
                    }
                    Err(error) => {
                        self.action_log_text.clear();
                        self.action_log_error = Some(error.clone());
                        self.action_log_matches.clear();
                        if self.page == Page::ActionJobLog {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::Workflows { name, result } => {
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                self.action_workflows_loading = false;
                match result {
                    Ok(workflows) => {
                        let _ = self.cache.save(&workflows_cache_key(&name), &workflows);
                        self.action_workflows = workflows;
                        self.action_workflows_fetched_at = Some(now_epoch());
                        self.workflow_selected = self
                            .workflow_selected
                            .min(self.action_workflows.len().saturating_sub(1));
                        self.workflow_error = None;
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        self.workflow_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::WorkflowDispatched {
                name,
                workflow,
                git_ref,
                result,
            } => {
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                self.workflow_running = false;
                match result {
                    Ok(()) => {
                        if self.overlay == Some(Overlay::RunWorkflow) {
                            self.overlay = None;
                        }
                        self.workflow_ref_editing = false;
                        self.workflow_error = None;
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "{workflow} 已经在 {git_ref} 上出发啦喵~等几秒按 r 刷新记录喵~"
                            ),
                        );
                        self.fetch_action_runs(true);
                    }
                    Err(error) => {
                        self.workflow_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::ActionRunRerun {
                name,
                run_id,
                result,
            } => {
                if self.action_rerun_loading == Some(run_id) {
                    self.action_rerun_loading = None;
                }
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(()) => {
                        if matches!(self.page, Page::Actions | Page::ActionRunDetail) {
                            self.set_status(StatusKind::Ok, "重新跑起来啦喵~");
                        }
                        self.fetch_action_runs(true);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::ActionRunCancelled { name, result } => {
                if self.action_repo.as_deref() != Some(name.as_str()) {
                    return;
                }
                self.cancel_loading = false;
                match result {
                    Ok(()) => {
                        self.set_status(StatusKind::Ok, "这次运行已经取消啦喵~");
                        self.cancel_run = None;
                        self.overlay = None;
                        self.fetch_action_runs(true);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Issues {
                name,
                state,
                result,
            } => {
                let key = (name.clone(), state);
                if self.issues_loading.as_ref() == Some(&key) {
                    self.issues_loading = None;
                }
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str()) || self.issue_state != state {
                    return;
                }
                match result {
                    Ok(issues) => {
                        let _ = self.cache.save(&issues_cache_key(&name, state), &issues);
                        self.issues = issues;
                        self.issues_fetched_at = Some(now_epoch());
                        self.clamp_issue_selection();
                        self.refresh_cache_stats();
                        if self.page == Page::Issues {
                            self.set_status(
                                StatusKind::Ok,
                                &format!(
                                    "议题与合并请求更新好啦，当前筛选下有 {} 条喵~",
                                    self.issue_indices().len()
                                ),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Issues {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::IssueCreated { name, result } => {
                self.new_issue_saving = false;
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(issue) => {
                        self.overlay = None;
                        self.new_issue_title = TextInput::new("");
                        self.new_issue_body = TextInput::new("");
                        self.new_issue_error = None;
                        if self.issue_state != IssueState::Open {
                            self.issue_state = IssueState::Open;
                            self.issues.clear();
                            self.issues_fetched_at = None;
                            self.issue_selected = 0;
                        }
                        if self.issue_kind == IssueKind::PullRequests {
                            self.issue_kind = IssueKind::All;
                        }
                        if self.issue_state == IssueState::Open
                            && self.issue_kind.matches(&issue)
                            && !self.issues.iter().any(|item| item.id == issue.id)
                        {
                            self.issues.insert(0, issue.clone());
                            let _ = self
                                .cache
                                .save(&issues_cache_key(&name, IssueState::Open), &self.issues);
                            self.clamp_issue_selection();
                        }
                        self.set_status(
                            StatusKind::Ok,
                            &format!("议题 #{} 建好啦喵~", issue.number),
                        );
                        self.fetch_issues(true);
                    }
                    Err(error) => {
                        self.new_issue_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::RepoLanguages { name, result } => {
                if self.repo_languages_loading.as_deref() == Some(name.as_str()) {
                    self.repo_languages_loading = None;
                }
                let current = self.context_repo().map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(languages) => {
                        let _ = self.cache.save(&languages_cache_key(&name), &languages);
                        self.repo_languages = languages;
                        self.repo_languages_fetched_at = Some(now_epoch());
                        self.repo_language_offset = 0;
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if self.page == Page::RepoStats {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::CommitDetail { repo, sha, result } => {
                if self.commit_detail_loading.as_deref() == Some(sha.as_str()) {
                    self.commit_detail_loading = None;
                }
                let current_repo = self.commit_repo.as_ref().map(Repo::display_full_name);
                let current_sha = self.selected_commit().map(|commit| commit.sha);
                if current_repo.as_deref() != Some(repo.as_str())
                    || current_sha.as_deref() != Some(sha.as_str())
                {
                    return;
                }
                match result {
                    Ok(detail) => {
                        let _ = self
                            .cache
                            .save(&commit_detail_cache_key(&repo, &sha), &detail);
                        self.commit_detail = Some(detail);
                        self.commit_detail_for = Some(sha);
                        if matches!(self.page, Page::CommitDetail | Page::CommitFile) {
                            let files_len = self
                                .commit_detail
                                .as_ref()
                                .map(|detail| detail.files.len())
                                .unwrap_or(0);
                            if files_len == 0 {
                                self.commit_file = None;
                            } else {
                                self.commit_file = Some(
                                    self.commit_file.unwrap_or(0).min(files_len - 1),
                                );
                            }
                        }
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if self.commit_detail_for.as_deref() != Some(sha.as_str()) {
                            self.commit_detail = None;
                            self.commit_detail_for = None;
                        }
                        if matches!(
                            self.page,
                            Page::Commits | Page::CommitDetail | Page::CommitFile
                        ) {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::CommitStatuses {
                name,
                branch,
                result,
            } => {
                let current = self.commit_repo.as_ref().map(Repo::display_full_name);
                if current.as_deref() != Some(name.as_str()) || self.commit_branch != branch {
                    return;
                }
                // CI 状态只是装饰，失败就保持灰球，分批回来也合并着用不互相盖掉喵~
                if let Ok(statuses) = result {
                    self.commit_statuses.extend(statuses);
                }
            }
            Msg::Notifications { all, result } => {
                if self.notifications_loading == Some(all) {
                    self.notifications_loading = None;
                }
                if self.notifications_all != all {
                    return;
                }
                match result {
                    Ok(items) => {
                        let _ = self.cache.save(&notifications_cache_key(all), &items);
                        self.notifications = items;
                        self.notifications_fetched_at = Some(now_epoch());
                        self.clamp_notification_selection();
                        self.refresh_cache_stats();
                        if self.page == Page::Notifications {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("通知都拿来啦，一共 {} 条喵~", self.notifications.len()),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Notifications {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::NotificationRead { id, result } => {
                if self.notification_marking.as_deref() == Some(id.as_str()) {
                    self.notification_marking = None;
                }
                match result {
                    Ok(()) => {
                        if let Some(item) = self.notifications.iter_mut().find(|item| item.id == id)
                        {
                            item.unread = false;
                        }
                        if !self.notifications_all {
                            self.notifications.retain(|item| item.id != id);
                        }
                        self.clamp_notification_selection();
                        self.save_notifications_cache();
                        self.set_status(StatusKind::Ok, "这条通知已经读过啦喵~");
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::NotificationsRead { result } => {
                self.notifications_clearing = false;
                match result {
                    Ok(()) => {
                        for item in &mut self.notifications {
                            item.unread = false;
                        }
                        if !self.notifications_all {
                            self.notifications.clear();
                        }
                        self.clamp_notification_selection();
                        self.save_notifications_cache();
                        self.set_status(StatusKind::Ok, "所有通知都标成已读啦喵~");
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::PinnedRepo { name, result } => {
                self.pin_loading
                    .retain(|item| !item.eq_ignore_ascii_case(&name));
                if !self
                    .config
                    .pinned_repos
                    .iter()
                    .any(|item| item.eq_ignore_ascii_case(&name))
                {
                    return;
                }
                match result {
                    Ok(repo) => {
                        if !self
                            .pin_cache
                            .iter()
                            .any(|item| item.display_full_name().eq_ignore_ascii_case(&name))
                        {
                            self.pin_cache.push(repo);
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Home {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::DownloadProgress {
                id,
                received,
                total,
            } => {
                if let Some(job) = self.download_jobs.iter_mut().find(|job| job.id == id) {
                    job.received = received;
                    job.total = total;
                }
            }
            Msg::IssueDetail {
                name,
                number,
                result,
            } => {
                if self.issue_detail_loading == Some(number) {
                    self.issue_detail_loading = None;
                }
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(issue) => {
                        let _ = self
                            .cache
                            .save(&issue_detail_cache_key(&name, number), &issue);
                        self.issue_open = Some(issue);
                        self.issue_action_loading = false;
                    }
                    Err(error) => {
                        self.issue_action_loading = false;
                        if self.page == Page::IssueDetail {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::IssueComments {
                name,
                number,
                result,
            } => {
                if self.issue_comments_loading == Some(number) {
                    self.issue_comments_loading = None;
                }
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(comments) => {
                        let _ = self
                            .cache
                            .save(&issue_comments_cache_key(&name, number), &comments);
                        self.issue_comments = comments;
                    }
                    Err(error) => {
                        if self.page == Page::IssueDetail {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::IssueTimeline {
                name,
                number,
                result,
            } => {
                if self.issue_timeline_loading == Some(number) {
                    self.issue_timeline_loading = None;
                }
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(events) => {
                        let _ = self
                            .cache
                            .save(&issue_timeline_cache_key(&name, number), &events);
                        self.issue_timeline = events;
                    }
                    Err(error) => {
                        if self.page == Page::IssueDetail {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::IssueCommentCreated {
                name,
                number,
                result,
            } => {
                self.issue_comment_saving = false;
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(comment) => {
                        self.issue_comments.push(comment);
                        self.issue_comment_input = TextInput::new("");
                        self.issue_comment_focus = false;
                        if let Some(issue) = self.issue_open.as_mut() {
                            issue.comments = issue.comments.saturating_add(1);
                        }
                        // 评论和计数都要写回缓存，不然重进详情又会看到旧的喵~
                        if let Some(issue) = self.issue_open.as_ref() {
                            let _ = self
                                .cache
                                .save(&issue_detail_cache_key(&name, number), issue);
                        }
                        let _ = self.cache.save(
                            &issue_comments_cache_key(&name, number),
                            &self.issue_comments,
                        );
                        if let Some(item) = self.issues.iter_mut().find(|item| item.number == number)
                        {
                            item.comments = item.comments.saturating_add(1);
                        }
                        let _ = self
                            .cache
                            .save(&issues_cache_key(&name, self.issue_state), &self.issues);
                        self.refresh_cache_stats();
                        self.issue_scroll = u16::MAX;
                        self.set_status(StatusKind::Ok, "评论发出去啦喵~");
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::IssueStateChanged {
                name,
                number,
                result,
            } => {
                self.issue_action_loading = false;
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(issue) => {
                        if let Some(item) =
                            self.issues.iter_mut().find(|item| item.number == number)
                        {
                            *item = issue.clone();
                        }
                        // 详情缓存也要跟着改，不然缓存还没过期时会翻出旧状态喵~
                        let _ = self
                            .cache
                            .save(&issue_detail_cache_key(&name, number), &issue);
                        self.set_status(
                            StatusKind::Ok,
                            &format!("议题 #{} 现在是「{}」喵~", number, issue.state_label()),
                        );
                        self.issue_open = Some(issue);
                        self.fetch_issue_timeline(true);
                        let _ = self
                            .cache
                            .save(&issues_cache_key(&name, self.issue_state), &self.issues);
                        self.fetch_issues(true);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::PullFiles {
                name,
                number,
                result,
            } => {
                if self.issue_pr_files_loading == Some(number) {
                    self.issue_pr_files_loading = None;
                }
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(files) => {
                        let _ = self
                            .cache
                            .save(&pull_files_cache_key(&name, number), &files);
                        self.issue_pr_files = files;
                        self.issue_pr_files_fetched_at = Some(now_epoch());
                        self.issue_pr_files_scroll = 0;
                        self.refresh_cache_stats();
                    }
                    Err(error) => {
                        if self.page == Page::IssueDetail {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::PullMerged {
                name,
                number,
                result,
            } => {
                self.issue_action_loading = false;
                let current = self
                    .issue_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.issue_open_number != Some(number)
                {
                    return;
                }
                match result {
                    Ok(message) => {
                        self.set_status(StatusKind::Ok, &format!("{message} 喵~"));
                        // 合并完马上把本地状态抹成已合并，列表也跟着刷新喵~
                        if let Some(issue) = self.issue_open.as_mut() {
                            issue.state = "closed".to_string();
                            if let Some(link) = issue.pull_request.as_mut() {
                                link.merged_at = Some("merged".to_string());
                            }
                        }
                        for issue in self.issues.iter_mut().filter(|item| item.number == number) {
                            issue.state = "closed".to_string();
                            if let Some(link) = issue.pull_request.as_mut() {
                                link.merged_at = Some("merged".to_string());
                            }
                        }
                        if let Some(issue) = self.issue_open.as_ref() {
                            let _ = self
                                .cache
                                .save(&issue_detail_cache_key(&name, number), issue);
                        }
                        let _ = self
                            .cache
                            .save(&issues_cache_key(&name, self.issue_state), &self.issues);
                        self.fetch_issues(true);
                        self.fetch_issue_detail(true);
                        self.fetch_issue_timeline(true);
                        self.fetch_pull_files(true);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Gists { result } => {
                self.gists_loading = false;
                match result {
                    Ok(gists) => {
                        let selected = self.selected_gist().map(|gist| gist.id);
                        self.gists = gists;
                        self.gists_fetched_at = Some(now_epoch());
                        let _ = self.cache.save("gists", &self.gists);
                        self.refresh_cache_stats();
                        if let Some(id) = selected
                            && let Some(index) = self.gists.iter().position(|gist| gist.id == id)
                        {
                            self.gist_selected = index;
                        }
                        self.clamp_gist_selection();
                        self.gist_error = None;
                        self.schedule_gist_detail(true);
                        if self.page == Page::Gists {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("Gist 都拿来啦，一共 {} 个喵~", self.gists.len()),
                            );
                        }
                    }
                    Err(error) => {
                        self.gist_error = Some(error.clone());
                        if self.page == Page::Gists {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::GistDetail { id, result } => {
                if self.gist_detail_loading.as_deref() == Some(id.as_str()) {
                    self.gist_detail_loading = None;
                }
                if self.selected_gist().map(|gist| gist.id).as_deref() != Some(id.as_str()) {
                    return;
                }
                match result {
                    Ok(gist) => {
                        self.gist_detail_for = Some(id);
                        self.gist_detail = Some(gist);
                        let count = self.gist_file_names().len();
                        if self.gist_file_selected >= count {
                            self.gist_file_selected = 0;
                        }
                    }
                    Err(error) => {
                        self.gist_error = Some(error.clone());
                        if self.page == Page::Gists {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::GistCreated { result } => {
                self.gist_saving = false;
                match result {
                    Ok(gist) => {
                        self.overlay = None;
                        self.gist_create_error = None;
                        self.gists.insert(0, gist.clone());
                        self.gist_selected = 0;
                        self.gist_file_selected = 0;
                        self.gist_scroll = 0;
                        self.gist_detail = Some(gist);
                        self.gist_detail_for = self.selected_gist().map(|gist| gist.id);
                        self.set_status(StatusKind::Ok, "Gist 建好啦喵~");
                        self.fetch_gists(true);
                    }
                    Err(error) => {
                        self.gist_create_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::GistDeleted { id, result } => {
                self.gist_deleting = false;
                match result {
                    Ok(()) => {
                        self.gists.retain(|gist| gist.id != id);
                        self.overlay = None;
                        self.gist_delete = None;
                        self.gist_detail = None;
                        self.gist_detail_for = None;
                        self.clamp_gist_selection();
                        self.schedule_gist_detail(false);
                        let _ = self.cache.save("gists", &self.gists);
                        self.set_status(StatusKind::Ok, "Gist 删掉啦喵~");
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::Compare {
                name,
                base,
                head,
                result,
            } => {
                self.compare_loading = false;
                let current = self
                    .compare_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str())
                    || self.compare_base != base
                    || self.compare_head != head
                {
                    return;
                }
                match result {
                    Ok(compare) => {
                        self.compare_result = Some(compare);
                        self.compare_error = None;
                        self.compare_fetched_for = Some((name, base, head));
                        self.compare_selected = 0;
                        self.compare_scroll = 0;
                        self.pull_created = None;
                        if self.page == Page::Compare {
                            let (ahead, files) = self
                                .compare_result
                                .as_ref()
                                .map(|result| (result.ahead_by, result.files.len()))
                                .unwrap_or((0, 0));
                            self.set_status(
                                StatusKind::Ok,
                                &format!("对比好啦：领先 {ahead} 个提交，动了 {files} 个文件喵~"),
                            );
                        }
                    }
                    Err(error) => {
                        self.compare_error = Some(error.clone());
                        if self.page == Page::Compare {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::PullCreated { name, result } => {
                self.pull_saving = false;
                let current = self
                    .compare_repo
                    .as_ref()
                    .map(|repo| repo.display_full_name());
                if current.as_deref() != Some(name.as_str()) {
                    return;
                }
                match result {
                    Ok(pull) => {
                        self.overlay = None;
                        self.pull_error = None;
                        self.pull_created = Some(pull.html_url.clone());
                        self.set_status(
                            StatusKind::Ok,
                            &format!("合并请求 #{} 建好啦喵~ {}", pull.number, pull.html_url),
                        );
                    }
                    Err(error) => {
                        self.pull_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::FileContent {
                name,
                path,
                branch,
                result,
            } => {
                if self.file_loading.as_deref() == Some(path.as_str()) {
                    self.file_loading = None;
                }
                let current = self.file_repo.as_ref().map(Repo::display_full_name);
                if current.as_deref() != Some(name.as_str())
                    || self.file_path != path
                    || self.file_branch != branch
                {
                    return;
                }
                match result {
                    Ok(file) => {
                        self.file_error = None;
                        self.file_view = Some(file);
                        self.file_scroll = 0;
                        self.file_h_scroll = 0;
                        self.file_md_matches.clear();
                        self.file_md_match_index = 0;
                        if self.file_path_is_markdown() {
                            self.file_markdown = true;
                        }
                        self.set_status(StatusKind::Ok, "文件读出来啦喵~");
                    }
                    Err(error) => {
                        self.file_view = None;
                        self.file_error = Some(error.clone());
                        self.set_status(StatusKind::Error, &error);
                    }
                }
            }
            Msg::NetworkUsers { login, tab, result } => {
                if self.network_loading == Some(tab) {
                    self.network_loading = None;
                }
                if self.network_login.as_deref() != Some(login.as_str()) || self.network_tab != tab
                {
                    return;
                }
                match result {
                    Ok(users) => {
                        if tab == NetworkTab::Following {
                            self.network_known_following =
                                users.iter().map(|user| user.login.clone()).collect();
                        }
                        self.network_users = users;
                        self.network_details.clear();
                        self.network_selected = 0;
                        self.network_following = None;
                        let logins: Vec<String> = self
                            .network_users
                            .iter()
                            .map(|user| user.login.clone())
                            .collect();
                        if !logins.is_empty() && self.client.token_present() {
                            let tx = self.tx.clone();
                            let client = self.client.clone();
                            // 每 5 个一批慢慢补资料，一批到手就先画上去喵~
                            std::thread::spawn(move || {
                                for chunk in logins.chunks(SOCIAL_DETAIL_CHUNK) {
                                    let result = client.user_summaries(chunk, SOCIAL_DETAIL_CHUNK);
                                    let failed = result.is_err();
                                    let _ = tx.send(Msg::NetworkUserDetails {
                                        login: login.clone(),
                                        tab,
                                        result,
                                    });
                                    if failed {
                                        break;
                                    }
                                }
                            });
                        }
                        if self.page == Page::Network {
                            self.set_status(
                                StatusKind::Ok,
                                &format!("{} 页已经摆好啦喵~", tab.label()),
                            );
                        }
                    }
                    Err(error) => {
                        if self.page == Page::Network {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::NetworkUserDetails { login, tab, result } => {
                if self.network_login.as_deref() != Some(login.as_str()) || self.network_tab != tab
                {
                    return;
                }
                match result {
                    Ok(details) => {
                        for detail in details {
                            let login = detail.login.clone();
                            let Some(user) = self
                                .network_users
                                .iter_mut()
                                .find(|user| user.login == login)
                            else {
                                continue;
                            };
                            user.name = detail.name;
                            user.bio = detail.bio;
                            user.followers = detail.followers;
                            user.following = detail.following;
                            user.public_repos = detail.public_repos;
                            self.network_details.insert(login);
                        }
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::NetworkOrgs { login, result } => {
                if self.network_loading == Some(NetworkTab::Orgs) {
                    self.network_loading = None;
                }
                if self.network_login.as_deref() != Some(login.as_str())
                    || self.network_tab != NetworkTab::Orgs
                {
                    return;
                }
                match result {
                    Ok(orgs) => {
                        self.network_orgs = orgs;
                        self.network_selected = 0;
                    }
                    Err(error) => {
                        if self.page == Page::Network {
                            self.set_status(StatusKind::Error, &error);
                        }
                    }
                }
            }
            Msg::FollowChecked { login, result } => {
                if self.network_follow_loading.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.network_follow_loading = None;
                if self.selected_network_login().as_deref() != Some(login.as_str()) {
                    return;
                }
                match result {
                    Ok(following) => {
                        self.network_following = Some(following);
                        self.apply_follow(login, !following);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::FollowToggled {
                login,
                following,
                result,
            } => {
                if self.network_follow_loading.as_deref() == Some(login.as_str()) {
                    self.network_follow_loading = None;
                }
                match result {
                    Ok(()) => {
                        if following {
                            self.network_known_following.insert(login.clone());
                        } else {
                            self.network_known_following.remove(&login);
                        }
                        if self.selected_network_login().as_deref() == Some(login.as_str()) {
                            self.network_following = Some(following);
                        }
                        if !following && self.network_tab == NetworkTab::Following {
                            self.network_users.retain(|user| user.login != login);
                            let count = self.network_users.len();
                            self.network_selected =
                                self.network_selected.min(count.saturating_sub(1));
                        }
                        self.set_status(
                            StatusKind::Ok,
                            if following {
                                "关注好啦喵~"
                            } else {
                                "取消关注啦喵~"
                            },
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::ProfileFollowChecked { login, result } => {
                if self.profile_follow_loading.as_deref() != Some(login.as_str()) {
                    return;
                }
                self.profile_follow_loading = None;
                if self.profile_login.as_deref() != Some(login.as_str()) {
                    return;
                }
                match result {
                    Ok(following) => {
                        self.profile_following = Some(following);
                        self.apply_profile_follow(login, !following);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::ProfileFollowToggled {
                login,
                following,
                result,
            } => {
                if self.profile_follow_loading.as_deref() == Some(login.as_str()) {
                    self.profile_follow_loading = None;
                }
                match result {
                    Ok(()) => {
                        if self.profile_login.as_deref() == Some(login.as_str()) {
                            self.profile_following = Some(following);
                            if let Some(user) = self
                                .profile_user
                                .as_mut()
                                .filter(|user| user.login == login)
                            {
                                if following {
                                    user.followers = user.followers.saturating_add(1);
                                } else {
                                    user.followers = user.followers.saturating_sub(1);
                                }
                            }
                        }
                        self.set_status(
                            StatusKind::Ok,
                            if following {
                                "关注好啦喵~"
                            } else {
                                "取消关注啦喵~"
                            },
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::DownloadDone {
                id,
                label,
                source,
                url,
                result,
            } => {
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(path) => {
                        self.record_download(&label, &path, &source, &url);
                        let remaining = self.download_jobs.len();
                        let note = if remaining == 0 {
                            String::new()
                        } else {
                            format!("还有 {remaining} 个在后台喵~")
                        };
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "{label} 下载好啦，人家放在 {} 啦喵~{note}",
                                format::display_path(&path)
                            ),
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::RepoCloned {
                id,
                name,
                full_name,
                result,
            } => {
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(path) => {
                        let url = format!("https://github.com/{full_name}");
                        self.record_clone(&full_name, &path, &full_name, &url);
                        let remaining = self.download_jobs.len();
                        let note = if remaining == 0 {
                            String::new()
                        } else {
                            format!("还有 {remaining} 个任务在后台喵~")
                        };
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "{name} 克隆好啦，人家放在 {} 啦喵~{note}",
                                format::display_path(&path)
                            ),
                        );
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalClonesLoaded(result) => {
                self.local_clone_loading = false;
                match result {
                    Ok(clones) => {
                        self.local_clones = clones;
                        self.clamp_local_clone_selection();
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalCloneCloned {
                id,
                name,
                full_name,
                result,
            } => {
                self.local_clone_busy = None;
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(path) => {
                        let url = format!("https://github.com/{full_name}");
                        self.record_clone(&full_name, &path, &full_name, &url);
                        self.set_status(
                            StatusKind::Ok,
                            &format!(
                                "{name} 克隆到本地啦，人家放在 {} 喵~",
                                format::display_path(&path)
                            ),
                        );
                        if self.page == Page::LocalClones {
                            self.refresh_local_clones(true);
                        }
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalCloneChecked { id, result } => {
                self.local_clone_busy = None;
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(clone) => {
                        let name = clone.name.clone();
                        let behind = clone.behind;
                        let ahead = clone.ahead;
                        self.replace_local_clone(clone);
                        let text = if behind > 0 {
                            format!("{name} 有 {behind} 个新提交可以拉取喵~")
                        } else if ahead > 0 {
                            format!("{name} 已经是最新的啦，本地领先 {ahead} 个提交喵~")
                        } else {
                            format!("{name} 已经是最新的啦喵~")
                        };
                        self.set_status(StatusKind::Ok, &text);
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalClonePulled { id, result } => {
                self.local_clone_busy = None;
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(clone) => {
                        let name = clone.name.clone();
                        self.replace_local_clone(clone);
                        self.set_status(StatusKind::Ok, &format!("{name} Pull 好啦喵~"));
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalCloneBranches { path, result } => {
                self.local_clone_branch_loading = false;
                let current = self.selected_local_clone().map(|clone| clone.path);
                if current.as_deref() != Some(path.as_path()) {
                    return;
                }
                match result {
                    Ok(branches) => {
                        self.local_clone_branches = branches;
                        self.local_clone_branch_selected = self
                            .local_clone_branch_selected
                            .min(self.local_clone_branches.len().saturating_sub(1));
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalCloneBranchSwitched { id, result } => {
                self.local_clone_busy = None;
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(clone) => {
                        let name = clone.name.clone();
                        let branch = clone.branch.clone();
                        self.replace_local_clone(clone);
                        self.overlay = None;
                        self.set_status(StatusKind::Ok, &format!("{name} 切到分支 {branch} 啦喵~"));
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::LocalCloneDeleted { id, path, result } => {
                self.local_clone_busy = None;
                self.download_jobs.retain(|job| job.id != id);
                match result {
                    Ok(()) => {
                        self.local_clones.retain(|clone| clone.path != path);
                        self.clamp_local_clone_selection();
                        self.overlay = None;
                        self.local_clone_delete = None;
                        self.set_status(StatusKind::Ok, "本地克隆删掉啦喵~");
                    }
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
            Msg::RecentRepo { name, result } => {
                self.pin_loading
                    .retain(|item| !item.eq_ignore_ascii_case(&name));
                match result {
                    Ok(repo) => self.open_repo(repo),
                    Err(error) => self.set_status(StatusKind::Error, &error),
                }
            }
        }
    }

    fn matches_current_repo(&self, name: &str) -> bool {
        self.page_repo
            .as_ref()
            .map(|repo| repo.display_full_name() == name)
            .unwrap_or(false)
            || self
                .selected_repo()
                .map(|repo| repo.display_full_name() == name)
                .unwrap_or(false)
    }

    fn apply_updated_repo(&mut self, repo: Repo) {
        let name = repo.display_full_name();
        let old_name = self
            .page_repo
            .as_ref()
            .or(self.detail.as_ref())
            .map(Repo::display_full_name)
            .unwrap_or_else(|| name.clone());
        let key = repo.cache_key();
        let _ = self.cache.save(&key, &repo);
        for list in [
            &mut self.repos,
            &mut self.starred,
            &mut self.search_results,
            &mut self.trending,
            &mut self.pin_cache,
        ] {
            for item in list.iter_mut() {
                if item.id == repo.id || item.display_full_name() == old_name {
                    *item = repo.clone();
                }
            }
        }
        if self
            .detail
            .as_ref()
            .is_some_and(|detail| detail.id == repo.id || detail.display_full_name() == old_name)
        {
            self.detail = Some(repo.clone());
            self.detail_fetched_at = Some(now_epoch());
        }
        if self.page_repo.as_ref().is_some_and(|page_repo| {
            page_repo.id == repo.id || page_repo.display_full_name() == old_name
        }) {
            self.page_repo = Some(repo.clone());
        }
        if self.issue_repo.as_ref().is_some_and(|issue_repo| {
            issue_repo.id == repo.id || issue_repo.display_full_name() == old_name
        }) {
            self.issue_repo = Some(repo.clone());
        }
        if self.commit_repo.as_ref().is_some_and(|commit_repo| {
            commit_repo.id == repo.id || commit_repo.display_full_name() == old_name
        }) {
            self.commit_repo = Some(repo.clone());
        }
        if self.action_repo.as_deref() == Some(old_name.as_str()) {
            self.action_repo = Some(name.clone());
        }
        if let Some(login) = self.login.clone() {
            let _ = self.cache.save(&repos_cache_key(&login), &self.repos);
            let _ = self.cache.save(&starred_cache_key(&login), &self.starred);
        }
        if name != old_name {
            self.tree = None;
            self.tree_dirs.clear();
            self.tree_dirs_fetched_at.clear();
            self.tree_dir.clear();
            self.tree_selected = 0;
            self.tree_scroll = 0;
            self.tree_search_entries.clear();
            self.tree_search_filtered.clear();
            self.tree_search_for = None;
            self.tree_search_loading = None;
            self.tree_search_fetched_at = None;
            self.tree_search_error = None;
            self.tree_search = TextInput::new("");
            self.tree_search_focus = false;
            self.tree_search_selected = 0;
            self.tree_search_viewport = 0;
            self.readme = None;
            self.commits.clear();
            self.commits_page = 0;
            self.commits_has_more = true;
            self.branches.clear();
            self.branches_fetched_at = None;
            self.tree_fetched_at = None;
            self.readme_fetched_at = None;
            self.commits_fetched_at = None;
            if self.page == Page::Repo {
                self.schedule_repo_extras(&repo, true);
            }
            if matches!(
                self.page,
                Page::Commits | Page::CommitDetail | Page::CommitFile
            ) {
                self.fetch_commits(true);
            }
        }
        self.refresh_cache_stats();
        self.clamp_selection();
        self.schedule_selected_detail();
    }

    fn fetch_rate_limit(&mut self, force: bool) {
        if self.rate_loading {
            return;
        }
        if !force
            && self
                .rate_fetched_at
                .map(|at| now_epoch() - at <= 60)
                .unwrap_or(false)
        {
            return;
        }
        self.rate_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::RateLimit(client.rate_limit()));
        });
    }

    fn repo_by_name(&self, name: &str) -> Option<Repo> {
        let matches = |repo: &&Repo| repo.display_full_name() == name;
        self.page_repo
            .as_ref()
            .filter(|repo| repo.display_full_name() == name)
            .cloned()
            .or_else(|| {
                self.detail
                    .as_ref()
                    .filter(|repo| repo.display_full_name() == name)
                    .cloned()
            })
            .or_else(|| {
                self.repos
                    .iter()
                    .chain(self.starred.iter())
                    .chain(self.search_results.iter())
                    .find(matches)
                    .cloned()
            })
    }

    fn context_repo(&self) -> Option<Repo> {
        match self.page {
            Page::Tags => self
                .tag_repo
                .clone()
                .or_else(|| self.page_repo.clone())
                .or_else(|| self.detail.clone()),
            Page::Repo | Page::ReleaseDetail => {
                self.page_repo.clone().or_else(|| self.detail.clone())
            }
            Page::Actions | Page::ActionRunDetail | Page::ActionJobLog => self
                .action_repo
                .as_deref()
                .and_then(|name| self.repo_by_name(name))
                .or_else(|| self.page_repo.clone()),
            Page::Issues | Page::IssueDetail => self.issue_repo.clone(),
            Page::Commits | Page::CommitDetail | Page::CommitFile => self.commit_repo.clone(),
            Page::Branches => self.branch_repo.clone(),
            Page::Compare => self.compare_repo.clone(),
            Page::Forks => self.forks_repo.clone(),
            Page::RepoStats => self.page_repo.clone().or_else(|| self.detail.clone()),
            Page::Files => self.file_repo.clone(),
            Page::Gists | Page::Network | Page::LocalClones => None,
            Page::Notifications | Page::Settings | Page::Home | Page::Insights => None,
            _ => self
                .detail
                .clone()
                .filter(|detail| {
                    self.selected_repo()
                        .map(|repo| repo.display_full_name() == detail.display_full_name())
                        .unwrap_or(false)
                })
                .or_else(|| self.selected_repo()),
        }
    }

    pub fn open_actions(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(
                StatusKind::Info,
                "先挑一个仓库嘛，人家才知道看哪个工作流喵~",
            );
            return;
        };
        let name = repo.display_full_name();
        if self.action_repo.as_deref() != Some(name.as_str()) {
            self.action_runs.clear();
            self.action_runs_fetched_at = None;
            self.action_selected = 0;
            self.action_jobs.clear();
            self.action_jobs_for = None;
            self.action_jobs_fetched_at = None;
            self.action_jobs_scroll = 0;
            self.action_jobs_scroll_max = 0;
            self.action_workflows.clear();
            self.action_workflows_loading = false;
            self.action_workflows_fetched_at = None;
            self.workflow_selected = 0;
            self.workflow_error = None;
            self.workflow_running = false;
            self.workflow_ref_editing = false;
            self.workflow_inputs_editing = false;
            // 换仓库时把上一家的请求状态也清清，不然新仓库会被卡住不加载喵~
            self.action_runs_loading = false;
            self.action_rerun_loading = None;
            self.action_jobs_loading = None;
            self.action_artifacts_loading = None;
            self.action_artifacts.clear();
            self.action_artifacts_for = None;
            self.action_artifacts_fetched_at = None;
            self.action_artifact_selected = 0;
            self.action_log_job = None;
            self.action_log_text.clear();
            self.action_log_loading = None;
            self.action_log_error = None;
            self.action_log_matches.clear();
            self.action_log_match_index = 0;
            self.action_log_view_rows = 10;
            self.cancel_loading = false;
            self.cancel_run = None;
            self.action_run_detail = None;
            self.action_detail_job = 0;
            self.action_detail_scroll = 0;
            self.action_detail_scroll_max = 0;
            self.action_detail_focus = ActionDetailFocus::Jobs;
        }
        self.action_repo = Some(name.clone());
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Actions;
        self.load_actions_cache();
        // 缓存里还有“进行中”的记录就马上重新拉，别骗主人说它还卡着喵~
        if self.action_runs.iter().any(|run| run.status != "completed") {
            self.action_runs_fetched_at = None;
            self.action_jobs_fetched_at = None;
        }
        let selected_running = self
            .selected_action_run()
            .is_some_and(|run| run.status != "completed");
        self.fetch_action_runs(false);
        if selected_running {
            self.schedule_action_jobs(true);
        }
    }

    fn load_actions_cache(&mut self) {
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        if let Some(cached) = self
            .cache
            .load::<Vec<crate::model::WorkflowRun>>(&actions_cache_key(&name))
        {
            self.action_runs = cached.data;
            self.action_runs_fetched_at = Some(cached.fetched_at);
        }
        self.action_selected = self
            .action_selected
            .min(self.action_runs.len().saturating_sub(1));
        self.schedule_action_jobs(false);
    }

    fn fetch_action_runs(&mut self, force: bool) {
        if self.action_runs_loading {
            return;
        }
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        let fresh = self
            .action_runs_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        self.action_runs_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.action_runs(&name, private);
            let _ = tx.send(Msg::ActionRuns { name, result });
        });
    }

    pub fn selected_action_run(&self) -> Option<crate::model::WorkflowRun> {
        self.action_runs.get(self.action_selected).cloned()
    }

    fn schedule_action_jobs(&mut self, force: bool) {
        let run = if self.page == Page::ActionRunDetail {
            self.action_run_detail
                .clone()
                .or_else(|| self.selected_action_run())
        } else {
            self.selected_action_run()
        };
        let Some(run) = run else {
            self.action_jobs.clear();
            self.action_jobs_for = None;
            self.action_jobs_fetched_at = None;
            return;
        };
        if self.action_jobs_for != Some(run.id) {
            self.action_jobs.clear();
            self.action_jobs_for = Some(run.id);
            self.action_jobs_fetched_at = None;
            self.action_jobs_scroll = 0;
            self.action_jobs_scroll_max = 0;
            if let Some(cached) = self
                .cache
                .load::<Vec<crate::model::WorkflowJob>>(&action_jobs_cache_key(run.id))
            {
                self.action_jobs = cached.data;
                self.action_jobs_fetched_at = Some(cached.fetched_at);
            }
        }
        let fresh = self
            .action_jobs_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        let running = run.status != "completed";
        if force || running || !fresh {
            self.fetch_action_jobs(run.id);
        }
    }

    fn fetch_action_jobs(&mut self, run_id: u64) {
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        if self.action_jobs_loading == Some(run_id) {
            return;
        }
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        self.action_jobs_loading = Some(run_id);
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.action_jobs(&name, run_id, private);
            let _ = tx.send(Msg::ActionJobs {
                name,
                run_id,
                result,
            });
        });
    }

    pub fn move_action_selection(&mut self, delta: i32) {
        if self.action_runs.is_empty() {
            return;
        }
        let next = (self.action_selected as i32 + delta).clamp(0, self.action_runs.len() as i32 - 1)
            as usize;
        if next != self.action_selected {
            self.action_selected = next;
            self.schedule_action_jobs(false);
        }
    }

    pub fn select_action_run(&mut self, index: usize) {
        if index < self.action_runs.len() {
            self.action_selected = index;
            self.schedule_action_jobs(false);
        }
    }

    /// 进全屏运行详情喵~ 整屏看任务、步骤和耗时
    pub fn open_action_run_detail(&mut self) {
        let Some(run) = self.selected_action_run() else {
            self.set_status(StatusKind::Info, "先挑一条运行记录嘛喵~");
            return;
        };
        self.action_run_detail = Some(run.clone());
        self.action_detail_job = 0;
        self.action_detail_scroll = 0;
        self.action_detail_scroll_max = 0;
        self.action_detail_focus = ActionDetailFocus::Jobs;
        self.action_artifacts_for = None;
        self.action_artifacts_fetched_at = None;
        self.page = Page::ActionRunDetail;
        self.schedule_action_jobs(false);
        self.schedule_action_artifacts(false);
        self.set_status(StatusKind::Info, "人家把运行详情摊开啦喵~");
    }

    pub fn refresh_action_run_detail(&mut self) {
        self.sync_action_selection_to_detail();
        self.fetch_action_runs(true);
        if let Some(run_id) = self.action_run_detail.as_ref().map(|run| run.id) {
            self.action_jobs_fetched_at = None;
            self.fetch_action_jobs(run_id);
            self.action_artifacts_fetched_at = None;
            self.fetch_action_artifacts(run_id);
        }
    }

    /// 运行详情里 Tab 换焦点：任务 → 步骤 → 产物 → 任务喵~
    fn cycle_action_detail_focus(&mut self) {
        self.action_detail_focus = self.action_detail_focus.next();
        self.set_status(
            StatusKind::Info,
            &format!(
                "焦点跑到「{}」上啦喵~ j/k 挑，Enter 看日志/下载~",
                self.action_detail_focus.label()
            ),
        );
    }

    fn sync_action_selection_to_detail(&mut self) {
        if let Some(detail) = self.action_run_detail.clone()
            && let Some(index) = self
                .action_runs
                .iter()
                .position(|run| run.id == detail.id)
        {
            self.action_selected = index;
        }
    }

    fn scroll_action_detail(&mut self, delta: i32) {
        let max = self.action_detail_scroll_max as i32;
        self.action_detail_scroll =
            (self.action_detail_scroll as i32 + delta).clamp(0, max) as u16;
    }

    fn select_action_detail_job(&mut self, index: usize) {
        let last = self.action_jobs.len().saturating_sub(1);
        let next = index.min(last);
        if next != self.action_detail_job {
            self.action_detail_job = next;
            self.action_detail_scroll = 0;
        }
    }

    fn move_action_detail_job(&mut self, delta: i32) {
        let last = self.action_jobs.len().saturating_sub(1) as i32;
        let next = (self.action_detail_job as i32 + delta).clamp(0, last.max(0)) as usize;
        if next != self.action_detail_job {
            self.action_detail_job = next;
            self.action_detail_scroll = 0;
        }
    }

    fn open_action_detail_job(&mut self) {
        // Enter 直接进应用内的日志页喵~想开网页按 O 啦~
        let Some(job) = self.action_jobs.get(self.action_detail_job).cloned() else {
            self.set_status(StatusKind::Info, "先挑一个任务嘛喵~");
            return;
        };
        self.open_action_job_log(job);
    }

    fn open_action_detail_job_page(&mut self) {
        let url = self
            .action_jobs
            .get(self.action_detail_job)
            .map(|job| job.html_url.clone())
            .unwrap_or_default();
        if !url.is_empty() {
            self.open_url(&url);
        }
    }

    /// 把任务日志摊成整屏页面喵~
    pub fn open_action_job_log(&mut self, job: crate::model::WorkflowJob) {
        self.action_log_job = Some(job.clone());
        self.action_log_text.clear();
        self.action_log_error = None;
        self.action_log_scroll = 0;
        self.action_log_scroll_max = 0;
        self.action_log_scroll_x = 0;
        self.action_log_view_rows = 10;
        self.action_log_search = TextInput::new("");
        self.action_log_search_focus = false;
        self.action_log_matches.clear();
        self.action_log_match_index = 0;
        self.page = Page::ActionJobLog;
        self.set_status(
            StatusKind::Info,
            &format!(
                "人家去取「{}」的日志啦喵~日志大了要等一小会儿哦~",
                format::clean_text(&job.name)
            ),
        );
        self.fetch_action_job_log(false);
    }

    fn fetch_action_job_log(&mut self, force: bool) {
        let Some(job) = self.action_log_job.clone() else {
            return;
        };
        if !force && !self.action_log_text.is_empty() {
            return;
        }
        if self.action_log_loading == Some(job.id) {
            return;
        }
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        self.action_log_loading = Some(job.id);
        self.action_log_error = None;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.action_job_logs(&name, job.id, private);
            let _ = tx.send(Msg::ActionJobLog {
                job_id: job.id,
                result,
            });
        });
    }

    pub fn refresh_action_job_log(&mut self) {
        self.action_log_text.clear();
        self.fetch_action_job_log(true);
    }

    pub fn action_log_line_count(&self) -> usize {
        self.action_log_text.lines().count()
    }

    pub fn scroll_action_log(&mut self, delta: i32) {
        let max = self.action_log_scroll_max as i32;
        self.action_log_scroll = (self.action_log_scroll as i32 + delta).clamp(0, max) as u16;
    }

    pub fn scroll_action_log_x(&mut self, delta: i32) {
        self.action_log_scroll_x =
            (self.action_log_scroll_x as i32 + delta).max(0) as u16;
    }

    pub fn focus_action_log_search(&mut self) {
        self.action_log_search_focus = true;
    }

    /// 日志搜索：只记匹配到哪几行，跳转和跳动都由行号来喵~
    pub fn recompute_action_log_matches(&mut self) {
        let query = self.action_log_search.value.trim().to_lowercase();
        self.action_log_matches.clear();
        self.action_log_match_index = 0;
        if query.is_empty() {
            return;
        }
        for (index, line) in self.action_log_text.lines().enumerate() {
            if line.to_lowercase().contains(&query) {
                self.action_log_matches.push(index);
            }
        }
    }

    pub fn move_action_log_match(&mut self, delta: i32) {
        if self.action_log_matches.is_empty() {
            return;
        }
        let len = self.action_log_matches.len() as i32;
        let next = (self.action_log_match_index as i32 + delta).rem_euclid(len);
        self.action_log_match_index = next as usize;
        self.scroll_to_action_log_match();
    }

    fn scroll_to_action_log_match(&mut self) {
        let Some(line) = self.action_log_matches.get(self.action_log_match_index) else {
            return;
        };
        let line = *line;
        let view = self.action_log_view_rows.max(1);
        let scroll = self.action_log_scroll as usize;
        let next = if line < scroll {
            line
        } else if line >= scroll + view {
            line.saturating_sub(view / 2)
        } else {
            scroll
        };
        let max = self.action_log_scroll_max as usize;
        let next = next.min(max.max(scroll)).min(u16::MAX as usize);
        self.action_log_scroll = next as u16;
    }

    fn select_action_artifact(&mut self, index: usize) {
        let last = self.action_artifacts.len().saturating_sub(1);
        let next = index.min(last);
        if self.action_artifacts.is_empty() {
            self.action_artifact_selected = 0;
        } else if next != self.action_artifact_selected {
            self.action_artifact_selected = next;
        }
    }

    fn move_action_artifact_selection(&mut self, delta: i32) {
        if self.action_artifacts.is_empty() {
            return;
        }
        let last = self.action_artifacts.len() as i32 - 1;
        self.action_artifact_selected =
            (self.action_artifact_selected as i32 + delta).clamp(0, last) as usize;
    }

    fn selected_action_artifact(&self) -> Option<crate::model::WorkflowArtifact> {
        self.action_artifacts
            .get(self.action_artifact_selected)
            .cloned()
    }

    /// 产物包里装的就是一次运行的成果喵~下载前先确认没过期~
    fn download_selected_action_artifact(&mut self) {
        let Some(artifact) = self.selected_action_artifact() else {
            self.set_status(StatusKind::Info, "这次运行没有产物喵~");
            return;
        };
        if artifact.expired {
            self.set_status(
                StatusKind::Info,
                "这个产物已经过期啦，GitHub 不让人家下载了喵~",
            );
            return;
        }
        if artifact.archive_download_url.trim().is_empty() {
            self.set_status(StatusKind::Info, "这个产物没有下载链接喵~");
            return;
        }
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        let filename = artifact.file_name();
        self.start_download(
            artifact.name.clone(),
            artifact.archive_download_url.clone(),
            private,
            Some(artifact.size_in_bytes),
            filename,
            name,
        );
    }

    pub fn open_action_log_page(&mut self) {
        let Some(job) = self.action_log_job.clone() else {
            return;
        };
        if !job.html_url.is_empty() {
            self.open_url(&job.html_url);
        }
    }

    fn schedule_action_artifacts(&mut self, force: bool) {
        let Some(run_id) = self
            .action_run_detail
            .as_ref()
            .map(|run| run.id)
            .or_else(|| self.selected_action_run().map(|run| run.id))
        else {
            self.action_artifacts.clear();
            self.action_artifacts_for = None;
            self.action_artifacts_fetched_at = None;
            return;
        };
        if self.action_artifacts_for != Some(run_id) {
            self.action_artifacts.clear();
            self.action_artifacts_for = Some(run_id);
            self.action_artifacts_fetched_at = None;
            self.action_artifact_selected = 0;
            if let Some(cached) = self
                .cache
                .load::<Vec<crate::model::WorkflowArtifact>>(&action_artifacts_cache_key(run_id))
            {
                self.action_artifacts = cached.data;
                self.action_artifacts_fetched_at = Some(cached.fetched_at);
            }
        }
        let fresh = self
            .action_artifacts_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        let running = self
            .action_run_detail
            .as_ref()
            .filter(|run| run.id == run_id)
            .or_else(|| self.action_runs.iter().find(|run| run.id == run_id))
            .is_some_and(|run| run.status != "completed");
        if force || running || !fresh {
            self.fetch_action_artifacts(run_id);
        }
    }

    fn fetch_action_artifacts(&mut self, run_id: u64) {
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        if self.action_artifacts_loading == Some(run_id) {
            return;
        }
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        self.action_artifacts_loading = Some(run_id);
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.action_artifacts(&name, run_id, private);
            let _ = tx.send(Msg::ActionArtifacts {
                name,
                run_id,
                result,
            });
        });
    }

    pub fn open_action_run(&mut self, index: Option<usize>) {
        let run = index
            .and_then(|index| self.action_runs.get(index).cloned())
            .or_else(|| self.selected_action_run());
        if let Some(run) = run {
            self.open_url(&run.html_url);
        }
    }

    /// 详情页操作详情里正在看的那条 run，列表页才用选中的那条喵~
    fn action_target_run(&self) -> Option<crate::model::WorkflowRun> {
        if self.page == Page::ActionRunDetail {
            self.action_run_detail
                .clone()
                .or_else(|| self.selected_action_run())
        } else {
            self.selected_action_run()
        }
    }

    pub fn rerun_action_run(&mut self) {
        if self.action_rerun_loading.is_some() {
            self.set_status(StatusKind::Info, "上一次重跑还在路上喵~稍等一下嘛~");
            return;
        }
        let Some(run) = self.action_target_run() else {
            self.set_status(StatusKind::Info, "先挑一次工作流运行嘛喵~");
            return;
        };
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        let Some(repo) = self.repo_by_name(&name) else {
            self.set_status(StatusKind::Error, "找不到这个仓库的凭据喵~");
            return;
        };
        if run.status != "completed" {
            self.set_status(StatusKind::Info, "这次运行还没结束，先别重跑喵~");
            return;
        }
        self.action_rerun_loading = Some(run.id);
        self.set_status(StatusKind::Info, "人家正在重新运行这次工作流喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        let run_id = run.id;
        std::thread::spawn(move || {
            let result = client.rerun_action_run(&name, run_id, repo.private);
            let _ = tx.send(Msg::ActionRunRerun {
                name,
                run_id,
                result,
            });
        });
    }

    pub fn open_cancel_action_run(&mut self) {
        let Some(run) = self.action_target_run() else {
            self.set_status(StatusKind::Info, "先挑一次工作流运行嘛喵~");
            return;
        };
        if run.status == "completed" {
            self.set_status(StatusKind::Info, "这次运行已经结束了，不用取消喵~");
            return;
        }
        self.cancel_loading = false;
        self.cancel_run = Some(run);
        self.overlay = Some(Overlay::CancelRun);
    }

    pub fn confirm_cancel_action_run(&mut self) {
        if self.cancel_loading {
            return;
        }
        let Some(run) = self.cancel_run.clone() else {
            self.overlay = None;
            return;
        };
        let Some(name) = self.action_repo.clone() else {
            self.overlay = None;
            return;
        };
        let Some(repo) = self.repo_by_name(&name) else {
            self.set_status(StatusKind::Error, "找不到这个仓库的凭据喵~");
            return;
        };
        self.cancel_loading = true;
        self.set_status(StatusKind::Info, "人家正在取消这次运行喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        let run_id = run.id;
        std::thread::spawn(move || {
            let result = client.cancel_action_run(&name, run_id, repo.private);
            let _ = tx.send(Msg::ActionRunCancelled { name, result });
        });
    }

    pub fn open_workflow_runner(&mut self) {
        if self.action_repo.is_none() {
            self.set_status(StatusKind::Info, "先打开一个仓库的工作流页嘛喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(
                StatusKind::Error,
                "还没有登录 GitHub，跑不了工作流哦喵~先运行 gh auth login 吧喵~",
            );
            return;
        }
        // 提交中再按 x 只把弹窗叫回来，绝不重置 running 状态导致重复 dispatch 喵~
        if self.workflow_running {
            self.overlay = Some(Overlay::RunWorkflow);
            self.set_status(StatusKind::Info, "工作流还在提交中喵~稍等一下下~");
            return;
        }
        let repo = self
            .action_repo
            .as_deref()
            .and_then(|name| self.repo_by_name(name))
            .or_else(|| self.context_repo());
        let branch = repo
            .as_ref()
            .map(|repo| repo.default_branch.clone())
            .filter(|branch| !branch.trim().is_empty())
            .or_else(|| {
                self.selected_action_run().and_then(|run| {
                    let branch = run.branch().to_string();
                    (!branch.is_empty()).then_some(branch)
                })
            })
            .unwrap_or_else(|| "main".to_string());
        self.workflow_ref = TextInput::new(&branch);
        self.workflow_ref_editing = false;
        self.workflow_inputs = TextInput::new("{}");
        self.workflow_inputs_editing = false;
        self.workflow_error = None;
        self.overlay = Some(Overlay::RunWorkflow);
        self.load_workflows_cache();
        self.fetch_workflows(false);
    }

    fn load_workflows_cache(&mut self) {
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        match self
            .cache
            .load::<Vec<Workflow>>(&workflows_cache_key(&name))
        {
            Some(cached) => {
                self.action_workflows = cached.data;
                self.action_workflows_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.action_workflows.clear();
                self.action_workflows_fetched_at = None;
            }
        }
        self.workflow_selected = self
            .workflow_selected
            .min(self.action_workflows.len().saturating_sub(1));
    }

    fn fetch_workflows(&mut self, force: bool) {
        if self.action_workflows_loading {
            return;
        }
        let Some(name) = self.action_repo.clone() else {
            return;
        };
        let fresh = self
            .action_workflows_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        let private = self
            .repo_by_name(&name)
            .map(|repo| repo.private)
            .unwrap_or(false);
        self.action_workflows_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.workflows(&name, private);
            let _ = tx.send(Msg::Workflows { name, result });
        });
    }

    pub fn move_workflow_selection(&mut self, delta: i32) {
        if self.action_workflows.is_empty() {
            return;
        }
        self.workflow_selected = (self.workflow_selected as i32 + delta)
            .clamp(0, self.action_workflows.len() as i32 - 1)
            as usize;
    }

    pub fn selected_workflow(&self) -> Option<Workflow> {
        self.action_workflows.get(self.workflow_selected).cloned()
    }

    pub fn dispatch_selected_workflow(&mut self) {
        if self.workflow_running {
            return;
        }
        let Some(name) = self.action_repo.clone() else {
            self.set_status(StatusKind::Info, "先打开一个仓库的工作流页嘛喵~");
            return;
        };
        let Some(workflow) = self.selected_workflow() else {
            let error = if self.action_workflows_loading {
                "工作流列表还在路上喵~稍等一下再按 Enter 吧喵~".to_string()
            } else {
                "这里还没有能运行的工作流喵~先往 .github/workflows 放一个吧喵~".to_string()
            };
            self.workflow_error = Some(error.clone());
            self.set_status(StatusKind::Error, &error);
            return;
        };
        if workflow.state != "active" {
            let error = format!(
                "这个工作流现在是「{}」状态，不能手动运行喵~先到 GitHub 启用它吧喵~",
                workflow.state_label()
            );
            self.workflow_error = Some(error.clone());
            self.set_status(StatusKind::Error, &error);
            return;
        }
        let git_ref = self.workflow_ref.value.trim().to_string();
        if git_ref.is_empty() {
            self.workflow_error = Some("分支或标签不能空着喵~".to_string());
            self.workflow_ref_editing = true;
            return;
        }
        let inputs = match parse_workflow_inputs(&self.workflow_inputs.value) {
            Ok(inputs) => inputs,
            Err(error) => {
                self.workflow_error = Some(error.clone());
                self.workflow_inputs_editing = true;
                return;
            }
        };
        let workflow_name = if workflow.name.trim().is_empty() {
            workflow.file_name().to_string()
        } else {
            workflow.name.clone()
        };
        self.workflow_running = true;
        self.workflow_error = None;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.dispatch_workflow(&name, workflow.id, &git_ref, inputs);
            let _ = tx.send(Msg::WorkflowDispatched {
                name,
                workflow: workflow_name,
                git_ref,
                result,
            });
        });
    }

    fn handle_workflow_key(&mut self, key: KeyEvent) {
        if self.workflow_running {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) {
                self.overlay = None;
            }
            return;
        }
        if self.workflow_ref_editing {
            match key.code {
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.workflow_ref_editing = false;
                }
                KeyCode::Tab => {
                    self.workflow_ref_editing = false;
                    self.workflow_inputs_editing = true;
                }
                KeyCode::Esc => self.workflow_ref_editing = false,
                KeyCode::Backspace => self.workflow_ref.backspace(),
                KeyCode::Delete => self.workflow_ref.delete(),
                KeyCode::Left => self.workflow_ref.left(),
                KeyCode::Right => self.workflow_ref.right(),
                KeyCode::Home => self.workflow_ref.home(),
                KeyCode::End => self.workflow_ref.end(),
                KeyCode::Char(ch) => self.workflow_ref.insert(ch),
                _ => {}
            }
            return;
        }
        if self.workflow_inputs_editing {
            match key.code {
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.workflow_inputs_editing = false;
                }
                KeyCode::Tab => {
                    self.workflow_inputs_editing = false;
                    self.workflow_ref_editing = true;
                }
                KeyCode::Esc => self.workflow_inputs_editing = false,
                KeyCode::Backspace => self.workflow_inputs.backspace(),
                KeyCode::Delete => self.workflow_inputs.delete(),
                KeyCode::Left => self.workflow_inputs.left(),
                KeyCode::Right => self.workflow_inputs.right(),
                KeyCode::Home => self.workflow_inputs.home(),
                KeyCode::End => self.workflow_inputs.end(),
                KeyCode::Char(ch) => self.workflow_inputs.insert(ch),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                self.workflow_error = None;
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_workflow_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_workflow_selection(1),
            KeyCode::Home | KeyCode::Char('g') => self.workflow_selected = 0,
            KeyCode::End | KeyCode::Char('G') => {
                self.workflow_selected = self.action_workflows.len().saturating_sub(1);
            }
            KeyCode::Tab | KeyCode::Char('i') => {
                self.workflow_ref_editing = true;
                self.workflow_inputs_editing = false;
            }
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                self.dispatch_selected_workflow();
            }
            KeyCode::Char('r') => self.fetch_workflows(true),
            KeyCode::Char('o') => {
                if let Some(workflow) = self.selected_workflow() {
                    self.open_external_url(&workflow.html_url);
                }
            }
            _ => {}
        }
    }

    pub fn open_cache_manager(&mut self) {
        self.cache_row = 0;
        self.cache_file_scroll = 0;
        if self.page != Page::Cache {
            self.return_page = self.page;
        }
        self.page = Page::Cache;
        self.overlay = None;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.refresh_cache_page();
    }

    /// 缓存管理页打开或刷新时，把统计和文件清单都重新翻一遍喵~
    pub fn refresh_cache_page(&mut self) {
        self.refresh_cache_stats_now();
        self.cache_entries = self.cache.entries_prefixes(&[""]);
    }

    pub fn move_cache_row(&mut self, delta: i32) {
        let len = cache_groups().len();
        self.cache_row = (self.cache_row as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn clear_cache_group(&mut self, index: usize) {
        let groups = cache_groups();
        let Some(group) = groups.get(index) else {
            return;
        };
        let result = if group.prefixes.contains(&"") {
            let stats = self.cache.stats();
            self.cache.clear().map(|()| stats)
        } else {
            self.cache.clear_prefixes(group.prefixes)
        };
        match result {
            Ok(removed) => {
                self.cache_file_scroll = 0;
                if self.page == Page::Cache {
                    self.refresh_cache_page();
                } else {
                    self.refresh_cache_stats_now();
                }
                self.set_status(
                    StatusKind::Ok,
                    &format!(
                        "{}清掉啦，删了 {} 个文件、{} 喵~",
                        group.label,
                        removed.files,
                        format::format_size(removed.bytes)
                    ),
                );
            }
            Err(error) => self.set_status(StatusKind::Error, &format!("缓存没清掉呢：{error}喵~")),
        }
    }

    pub fn prune_cache_group(&mut self, index: usize) {
        let groups = cache_groups();
        let Some(group) = groups.get(index) else {
            return;
        };
        match self.cache.prune_prefixes(group.prefixes, STALE_CACHE_SECS) {
            Ok(removed) => {
                self.cache_file_scroll = 0;
                if self.page == Page::Cache {
                    self.refresh_cache_page();
                } else {
                    self.refresh_cache_stats_now();
                }
                self.set_status(
                    StatusKind::Ok,
                    &format!(
                        "{}里 7 天前的旧缓存删了 {} 个文件、{} 喵~",
                        group.label,
                        removed.files,
                        format::format_size(removed.bytes)
                    ),
                );
            }
            Err(error) => {
                self.set_status(StatusKind::Error, &format!("旧缓存没清掉呢：{error}喵~"))
            }
        }
    }

    pub fn prune_all_cache(&mut self) {
        match self.cache.prune_prefixes(&[""], STALE_CACHE_SECS) {
            Ok(removed) => {
                self.cache_file_scroll = 0;
                if self.page == Page::Cache {
                    self.refresh_cache_page();
                } else {
                    self.refresh_cache_stats_now();
                }
                self.set_status(
                    StatusKind::Ok,
                    &format!(
                        "全部旧缓存删了 {} 个文件、{} 喵~",
                        removed.files,
                        format::format_size(removed.bytes)
                    ),
                );
            }
            Err(error) => {
                self.set_status(StatusKind::Error, &format!("旧缓存没清掉呢：{error}喵~"))
            }
        }
    }

    pub fn copy_cache_dir(&mut self) {
        let dir = self.cache.dir().display().to_string();
        self.copy_text(&dir, "缓存目录");
    }

    pub fn open_cache_dir(&mut self) {
        let dir = self.cache.dir().display().to_string();
        match open_external(&dir) {
            Ok(()) => self.set_status(StatusKind::Ok, "缓存目录已经打开啦喵~"),
            Err(error) => self.set_status(StatusKind::Error, &error),
        }
    }

    fn load_notifications_cache(&mut self) {
        let all = self.notifications_all;
        match self
            .cache
            .load::<Vec<Notification>>(&notifications_cache_key(all))
        {
            Some(cached) => {
                self.notifications = cached.data;
                self.notifications_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.notifications.clear();
                self.notifications_fetched_at = None;
            }
        }
        self.clamp_notification_selection();
    }

    fn save_notifications_cache(&mut self) {
        let all = self.notifications_all;
        let _ = self
            .cache
            .save(&notifications_cache_key(all), &self.notifications);
        self.refresh_cache_stats();
    }

    fn fetch_notifications(&mut self, force: bool) {
        let all = self.notifications_all;
        if self.notifications_loading == Some(all) {
            return;
        }
        if !self.client.token_present() {
            if self.page == Page::Notifications {
                self.set_status(
                    StatusKind::Error,
                    "还没登录 GitHub，看不到通知喵~先运行 gh auth login 吧喵~",
                );
            }
            return;
        }
        let fresh = self
            .notifications_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.notifications_loading = Some(all);
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.notifications(all);
            let _ = tx.send(Msg::Notifications { all, result });
        });
    }

    pub fn set_notification_filter(&mut self, all: bool) {
        if self.notifications_all == all {
            return;
        }
        self.notifications_all = all;
        self.notifications.clear();
        self.notifications_fetched_at = None;
        self.notification_selected = 0;
        self.load_notifications_cache();
        self.fetch_notifications(false);
        self.set_status(
            StatusKind::Info,
            if all {
                "现在看全部通知喵~"
            } else {
                "现在只看未读通知喵~"
            },
        );
    }

    pub fn toggle_notification_filter(&mut self) {
        self.set_notification_filter(!self.notifications_all);
    }

    pub fn move_notification_selection(&mut self, delta: i32) {
        if self.notifications.is_empty() {
            return;
        }
        self.notification_selected = (self.notification_selected as i32 + delta)
            .clamp(0, self.notifications.len() as i32 - 1)
            as usize;
    }

    pub fn select_notification(&mut self, index: usize) {
        if index < self.notifications.len() {
            self.notification_selected = index;
        }
    }

    fn clamp_notification_selection(&mut self) {
        if self.notifications.is_empty() {
            self.notification_selected = 0;
        } else {
            self.notification_selected =
                self.notification_selected.min(self.notifications.len() - 1);
        }
    }

    pub fn selected_notification(&self) -> Option<Notification> {
        self.notifications.get(self.notification_selected).cloned()
    }

    pub fn open_selected_notification(&mut self) {
        let Some(item) = self.selected_notification() else {
            self.set_status(StatusKind::Info, "先挑一条通知嘛喵~");
            return;
        };
        let url = item.html_url();
        self.open_url(&url);
    }

    pub fn open_selected_notification_detail(&mut self) {
        let Some(item) = self.selected_notification() else {
            self.set_status(StatusKind::Info, "先挑一条通知嘛喵~");
            return;
        };
        let Some((repo, issue)) = notification_issue(&item) else {
            // 没有 TUI 正文的类型也先摊开通知档案，别直接跳浏览器喵~
            self.overlay = Some(Overlay::NotificationDetail);
            return;
        };
        self.issue_repo = Some(repo);
        self.return_page = Page::Notifications;
        self.open_issue_detail_at(issue);
    }

    pub fn mark_selected_notification_read(&mut self) {
        let Some(item) = self.selected_notification() else {
            self.set_status(StatusKind::Info, "先挑一条通知嘛喵~");
            return;
        };
        if self.notification_marking.is_some() {
            self.set_status(StatusKind::Info, "人家还在改上一条通知喵~等一下下嘛喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录 GitHub，改不了通知喵~");
            return;
        }
        if !item.unread {
            self.set_status(StatusKind::Info, "这条通知已经读过啦喵~");
            return;
        }
        let id = item.id;
        self.notification_marking = Some(id.clone());
        self.set_status(StatusKind::Info, "人家正在把通知标成已读喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.mark_notification_read(&id);
            let _ = tx.send(Msg::NotificationRead { id, result });
        });
    }

    pub fn mark_all_notifications_read(&mut self) {
        if self.notifications_clearing {
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录 GitHub，改不了通知喵~");
            return;
        }
        if self.notifications.is_empty() {
            self.set_status(StatusKind::Info, "这里没有要处理的通知喵~");
            return;
        }
        self.notifications_clearing = true;
        self.set_status(StatusKind::Info, "人家正在把通知全都标成已读喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.mark_all_notifications_read();
            let _ = tx.send(Msg::NotificationsRead { result });
        });
    }

    pub fn open_issues(&mut self, kind: IssueKind) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道看哪个议题喵~");
            return;
        };
        let name = repo.display_full_name();
        let changed = self
            .issue_repo
            .as_ref()
            .map(|current| current.display_full_name() != name)
            .unwrap_or(true);
        if changed {
            self.issues.clear();
            self.issues_fetched_at = None;
            self.issue_selected = 0;
            self.issue_filter = TextInput::new("");
        }
        self.issue_filter_focus = false;
        self.issue_repo = Some(repo);
        self.issue_kind = kind;
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Issues;
        self.load_issues_cache();
        self.fetch_issues(false);
    }

    fn load_issues_cache(&mut self) {
        let Some(repo) = self.issue_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        let state = self.issue_state;
        match self
            .cache
            .load::<Vec<Issue>>(&issues_cache_key(&name, state))
        {
            Some(cached) => {
                self.issues = cached.data;
                self.issues_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.issues.clear();
                self.issues_fetched_at = None;
            }
        }
        self.clamp_issue_selection();
    }

    fn fetch_issues(&mut self, force: bool) {
        let Some(repo) = self.issue_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        let state = self.issue_state;
        let key = (name.clone(), state);
        if self.issues_loading.as_ref() == Some(&key) {
            return;
        }
        let fresh = self
            .issues_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.issues_loading = Some(key);
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.issues(&name, state, repo.private);
            let _ = tx.send(Msg::Issues {
                name,
                state,
                result,
            });
        });
    }

    pub fn issue_indices(&self) -> Vec<usize> {
        let query = self.issue_filter.value.trim().to_lowercase();
        self.issues
            .iter()
            .enumerate()
            .filter(|(_, issue)| self.issue_kind.matches(issue))
            .filter(|(_, issue)| {
                if query.is_empty() {
                    return true;
                }
                let number = format!("#{}", issue.number);
                issue.title.to_lowercase().contains(&query)
                    || issue.author().to_lowercase().contains(&query)
                    || issue.labels_label().to_lowercase().contains(&query)
                    || number == query
                    || number[1..] == query
                    || issue.state_label().to_lowercase().contains(&query)
                    || issue.kind_label().to_lowercase().contains(&query)
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_issue(&self) -> Option<Issue> {
        self.issue_indices()
            .get(self.issue_selected)
            .and_then(|index| self.issues.get(*index))
            .cloned()
    }

    pub fn issue_repo_label(&self) -> String {
        self.issue_repo
            .as_ref()
            .map(|repo| repo.display_full_name())
            .unwrap_or_else(|| "还没有选仓库".to_string())
    }

    fn clamp_issue_selection(&mut self) {
        let len = self.issue_indices().len();
        if len == 0 {
            self.issue_selected = 0;
        } else {
            self.issue_selected = self.issue_selected.min(len - 1);
        }
    }

    pub fn move_issue_selection(&mut self, delta: i32) {
        let len = self.issue_indices().len();
        if len == 0 {
            return;
        }
        self.issue_selected =
            (self.issue_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn select_issue(&mut self, index: usize) {
        let len = self.issue_indices().len();
        if len == 0 {
            return;
        }
        self.issue_selected = index.min(len - 1);
    }

    pub fn open_selected_issue(&mut self) {
        self.open_issue_detail();
    }

    pub fn open_selected_issue_browser(&mut self) {
        let Some(issue) = self.selected_issue() else {
            self.set_status(StatusKind::Info, "先挑一个议题嘛喵~");
            return;
        };
        self.open_url(&issue.html_url);
    }

    pub fn set_issue_kind(&mut self, kind: IssueKind) {
        if self.issue_kind == kind {
            return;
        }
        self.issue_kind = kind;
        self.issue_selected = 0;
        self.clamp_issue_selection();
    }

    pub fn cycle_issue_kind(&mut self) {
        self.set_issue_kind(self.issue_kind.next());
        self.set_status(
            StatusKind::Info,
            &format!("现在只看{}", self.issue_kind.label()),
        );
    }

    pub fn set_issue_state(&mut self, state: IssueState) {
        if self.issue_state == state {
            return;
        }
        self.issue_state = state;
        self.issue_selected = 0;
        self.issues.clear();
        self.issues_fetched_at = None;
        self.load_issues_cache();
        self.fetch_issues(false);
    }

    pub fn cycle_issue_state(&mut self) {
        self.set_issue_state(self.issue_state.next());
        self.set_status(
            StatusKind::Info,
            &format!("状态筛成{}", self.issue_state.label()),
        );
    }

    pub fn open_new_issue(&mut self) {
        if self.issue_repo.is_none() {
            self.set_status(StatusKind::Info, "先打开一个仓库的议题页嘛喵~");
            return;
        }
        self.overlay = Some(Overlay::NewIssue);
        self.new_issue_title = TextInput::new("");
        self.new_issue_body = TextInput::new("");
        self.new_issue_body_focus = false;
        self.new_issue_saving = false;
        self.new_issue_error = None;
    }

    fn active_new_issue_input(&mut self) -> &mut TextInput {
        if self.new_issue_body_focus {
            &mut self.new_issue_body
        } else {
            &mut self.new_issue_title
        }
    }

    fn handle_new_issue_key(&mut self, key: KeyEvent) {
        if self.new_issue_saving {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.new_issue_error = None;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.new_issue_body_focus = !self.new_issue_body_focus;
            }
            KeyCode::Enter => {
                if self.new_issue_body_focus {
                    self.new_issue_body.insert('\n');
                } else {
                    self.new_issue_body_focus = true;
                }
            }
            KeyCode::Backspace => self.active_new_issue_input().backspace(),
            KeyCode::Delete => self.active_new_issue_input().delete(),
            KeyCode::Left => self.active_new_issue_input().left(),
            KeyCode::Right => self.active_new_issue_input().right(),
            KeyCode::Home => self.active_new_issue_input().home(),
            KeyCode::End => self.active_new_issue_input().end(),
            KeyCode::Char(ch) if !ch.is_control() => self.active_new_issue_input().insert(ch),
            _ => {}
        }
    }

    fn submit_new_issue(&mut self) {
        if self.new_issue_saving {
            return;
        }
        let Some(repo) = self.issue_repo.clone() else {
            self.set_status(StatusKind::Info, "先打开一个仓库的议题页嘛喵~");
            return;
        };
        let title = self.new_issue_title.value.trim().to_string();
        if title.is_empty() {
            self.new_issue_body_focus = false;
            self.new_issue_error = Some("标题不能空着喵~".to_string());
            return;
        }
        let body = self.new_issue_body.value.clone();
        let name = repo.display_full_name();
        self.new_issue_saving = true;
        self.new_issue_error = None;
        self.set_status(StatusKind::Info, "正在把新议题送去 GitHub 喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.create_issue(&name, &title, &body);
            let _ = tx.send(Msg::IssueCreated { name, result });
        });
    }

    pub fn open_topics(&mut self) {
        self.topics_scroll = 0;
        self.topics_scroll_max = 0;
        self.overlay = Some(Overlay::Topics);
    }

    /// 全屏的仓库总统计页：语言占比 + 一堆小数字，旧的语言弹窗就退休啦喵~
    pub fn open_repo_stats(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        let name = repo.display_full_name();
        self.page_repo = Some(repo.clone());
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::RepoStats;
        self.repo_language_offset = 0;
        match self
            .cache
            .load::<Vec<LanguageStat>>(&languages_cache_key(&name))
        {
            Some(cached) => {
                self.repo_languages = cached.data;
                self.repo_languages_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.repo_languages.clear();
                self.repo_languages_fetched_at = None;
            }
        }
        self.fetch_repo_languages(false);
    }

    /// 打开某个用户的星标仓库：从主页点进来，整屏慢慢逛喵~
    pub fn open_user_stars(&mut self) {
        let login = self
            .profile_login
            .clone()
            .or_else(|| self.user.as_ref().map(|user| user.login.clone()))
            .unwrap_or_default();
        let login = login.trim().to_string();
        if login.is_empty() {
            self.set_status(StatusKind::Info, "先打开一个用户主页嘛喵~");
            return;
        }
        let changed = self.user_stars_login.as_deref() != Some(login.as_str());
        if changed {
            self.user_stars.clear();
            self.user_stars_selected = 0;
            self.user_stars_fetched_at = None;
        }
        self.user_stars_login = Some(login.clone());
        self.user_stars_filter = TextInput::new("");
        self.user_stars_filter_focus = false;
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::UserStars;
        self.search_focus = false;
        self.list_filter_focus = false;
        if changed {
            self.load_user_stars_cache();
        }
        self.fetch_user_stars(false);
    }

    fn load_user_stars_cache(&mut self) {
        let Some(login) = self.user_stars_login.clone() else {
            return;
        };
        match self.cache.load::<Vec<Repo>>(&user_stars_cache_key(&login)) {
            Some(cached) => {
                self.user_stars = cached.data;
                self.user_stars_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.user_stars.clear();
                self.user_stars_fetched_at = None;
            }
        }
        self.clamp_user_star_selection();
    }

    fn fetch_user_stars(&mut self, force: bool) {
        let Some(login) = self.user_stars_login.clone() else {
            return;
        };
        if self.user_stars_loading.as_deref() == Some(login.as_str()) {
            return;
        }
        let fresh = self
            .user_stars_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.user_stars_loading = Some(login.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UserStars {
                login: login.clone(),
                result: client.user_starred(&login),
            });
        });
    }

    pub fn user_star_indices(&self) -> Vec<usize> {
        let query = self.user_stars_filter.value.trim().to_lowercase();
        self.user_stars
            .iter()
            .enumerate()
            .filter(|(_, repo)| {
                query.is_empty()
                    || format!(
                        "{} {} {} {}",
                        repo.display_full_name(),
                        repo.description_text(),
                        repo.language_label(),
                        repo.topics.join(" ")
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn clamp_user_star_selection(&mut self) {
        self.user_stars_selected = self
            .user_stars_selected
            .min(self.user_stars.len().saturating_sub(1));
    }

    pub fn select_user_star(&mut self, index: usize) {
        let indices = self.user_star_indices();
        if indices.is_empty() {
            return;
        }
        self.user_stars_selected = if indices.contains(&index) {
            index
        } else {
            indices[0]
        };
    }

    pub fn move_user_star_selection(&mut self, delta: i32) {
        let indices = self.user_star_indices();
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|index| *index == self.user_stars_selected)
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, indices.len() as i32 - 1) as usize;
        self.user_stars_selected = indices[next];
    }

    pub fn open_selected_user_star(&mut self) {
        let Some(repo) = self.user_stars.get(self.user_stars_selected).cloned() else {
            self.set_status(StatusKind::Info, "先挑一个星标仓库嘛喵~");
            return;
        };
        self.open_repo(repo);
    }

    pub fn open_selected_user_star_page(&mut self) {
        let Some(repo) = self.user_stars.get(self.user_stars_selected).cloned() else {
            self.set_status(StatusKind::Info, "先挑一个星标仓库嘛喵~");
            return;
        };
        let url = if repo.html_url.trim().is_empty() {
            format!("https://github.com/{}", repo.display_full_name())
        } else {
            repo.html_url
        };
        self.open_url(&url);
    }

    /// 打开当前仓库的星标者名单，整屏看谁偷偷点了星星喵~
    pub fn open_stargazers(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        // 星标者名单只有自己的仓库能查喵~
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "星标者名单只有自己的仓库才能看哦喵~");
            return;
        }
        let name = repo.display_full_name();
        let changed = self
            .stargazers_repo
            .as_ref()
            .map(|current| current.display_full_name() != name)
            .unwrap_or(true);
        if changed {
            self.stargazers.clear();
            self.stargazers_selected = 0;
            self.stargazers_fetched_at = None;
        }
        self.stargazers_repo = Some(repo.clone());
        self.stargazers_filter = TextInput::new("");
        self.stargazers_filter_focus = false;
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Stargazers;
        self.page_repo = Some(repo);
        self.search_focus = false;
        self.list_filter_focus = false;
        if changed {
            self.load_stargazers_cache();
        }
        self.fetch_stargazers(false);
    }

    fn load_stargazers_cache(&mut self) {
        let Some(repo) = self.stargazers_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        match self.cache.load::<Vec<User>>(&stargazers_cache_key(&name)) {
            Some(cached) => {
                self.stargazers = cached.data;
                self.stargazers_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.stargazers.clear();
                self.stargazers_fetched_at = None;
            }
        }
        self.clamp_stargazer_selection();
    }

    fn fetch_stargazers(&mut self, force: bool) {
        let Some(repo) = self.stargazers_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        if self.stargazers_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        let fresh = self
            .stargazers_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.stargazers_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Stargazers {
                name: name.clone(),
                result: client.stargazers(&name),
            });
        });
    }

    pub fn stargazer_indices(&self) -> Vec<usize> {
        let query = self.stargazers_filter.value.trim().to_lowercase();
        self.stargazers
            .iter()
            .enumerate()
            .filter(|(_, user)| {
                query.is_empty()
                    || format!(
                        "{} {} {}",
                        user.login,
                        user.display_name(),
                        user.bio.as_deref().unwrap_or("")
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn clamp_stargazer_selection(&mut self) {
        self.stargazers_selected = self
            .stargazers_selected
            .min(self.stargazers.len().saturating_sub(1));
    }

    pub fn select_stargazer(&mut self, index: usize) {
        let indices = self.stargazer_indices();
        if indices.is_empty() {
            return;
        }
        self.stargazers_selected = if indices.contains(&index) {
            index
        } else {
            indices[0]
        };
    }

    pub fn move_stargazer_selection(&mut self, delta: i32) {
        let indices = self.stargazer_indices();
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|index| *index == self.stargazers_selected)
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, indices.len() as i32 - 1) as usize;
        self.stargazers_selected = indices[next];
    }

    pub fn open_selected_stargazer(&mut self) {
        let Some(user) = self.stargazers.get(self.stargazers_selected).cloned() else {
            self.set_status(StatusKind::Info, "先挑一位星标者嘛喵~");
            return;
        };
        self.open_user_profile(user.login);
    }

    pub fn open_selected_stargazer_page(&mut self) {
        let Some(user) = self.stargazers.get(self.stargazers_selected).cloned() else {
            self.set_status(StatusKind::Info, "先挑一位星标者嘛喵~");
            return;
        };
        let url = if user.html_url.trim().is_empty() {
            format!("https://github.com/{}", user.login)
        } else {
            user.html_url
        };
        self.open_url(&url);
    }

    fn fetch_repo_languages(&mut self, force: bool) {
        let Some(repo) = self.context_repo() else {
            return;
        };
        let name = repo.display_full_name();
        if self.repo_languages_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        let fresh = self
            .repo_languages_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.repo_languages_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.languages(&name, private);
            let _ = tx.send(Msg::RepoLanguages { name, result });
        });
    }

    fn schedule_commit_detail(&mut self, force: bool) {
        let (Some(repo), Some(commit)) = (self.commit_repo.clone(), self.selected_commit()) else {
            self.commit_detail = None;
            self.commit_detail_for = None;
            self.commit_detail_loading = None;
            self.pending_commit_detail = None;
            return;
        };
        let sha = commit.sha.clone();
        if sha.is_empty() {
            return;
        }
        let name = repo.display_full_name();
        if self.commit_detail_for.as_deref() != Some(sha.as_str()) {
            self.commit_detail = None;
            self.commit_detail_for = None;
        }
        let key = commit_detail_cache_key(&name, &sha);
        if let Some(cached) = self.cache.load::<CommitDetail>(&key) {
            let fresh = cached.is_fresh(self.config.detail_ttl_secs);
            if self.commit_detail_for.as_deref() != Some(sha.as_str()) {
                self.commit_detail = Some(cached.data);
                self.commit_detail_for = Some(sha.clone());
            }
            if !force && fresh {
                return;
            }
        }
        if self.commit_detail_loading.as_deref() == Some(sha.as_str()) {
            return;
        }
        self.pending_commit_detail = Some(PendingCommitDetail {
            repo: name,
            sha,
            private: repo.private,
            at: Instant::now(),
        });
    }

    fn fetch_pending_commit_detail(&mut self, pending: PendingCommitDetail) {
        let current_repo = self.commit_repo.as_ref().map(Repo::display_full_name);
        let current_sha = self.selected_commit().map(|commit| commit.sha);
        if current_repo.as_deref() != Some(pending.repo.as_str())
            || current_sha.as_deref() != Some(pending.sha.as_str())
        {
            return;
        }
        if self.commit_detail_loading.as_deref() == Some(pending.sha.as_str()) {
            return;
        }
        self.commit_detail_loading = Some(pending.sha.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.commit_detail(&pending.repo, &pending.sha, pending.private);
            let _ = tx.send(Msg::CommitDetail {
                repo: pending.repo,
                sha: pending.sha,
                result,
            });
        });
    }

    pub fn open_account(&mut self) {
        self.navigate(Page::Account);
        self.fetch_rate_limit(false);
    }

    pub fn is_own_repo(&self, repo: &Repo) -> bool {
        self.login
            .as_deref()
            .map(|login| login.eq_ignore_ascii_case(repo.owner_name()))
            .unwrap_or(false)
    }

    pub fn open_repo_edit(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道要改哪个喵~");
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "这个仓库不是你的哦，人家只能帮你看看喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，改不了仓库喵~");
            return;
        }
        self.repo_edit = Some(RepoEdit::from_repo(&repo));
        self.overlay = Some(Overlay::EditRepo);
    }

    pub fn move_repo_edit_row(&mut self, delta: i32) {
        let Some(edit) = self.repo_edit.as_mut() else {
            return;
        };
        let next = (edit.row as i32 + delta).clamp(0, REPO_EDIT_LAST_ROW as i32) as usize;
        edit.row = next;
    }

    pub fn toggle_repo_visibility(&mut self) {
        if let Some(edit) = self.repo_edit.as_mut() {
            edit.private = !edit.private;
        }
    }

    pub fn toggle_repo_archived(&mut self) {
        if let Some(edit) = self.repo_edit.as_mut() {
            edit.archived = !edit.archived;
        }
    }

    pub fn toggle_repo_flag(&mut self, row: usize) {
        let Some(edit) = self.repo_edit.as_mut() else {
            return;
        };
        match row {
            7 => edit.has_issues = !edit.has_issues,
            8 => edit.has_discussions = !edit.has_discussions,
            9 => edit.has_wiki = !edit.has_wiki,
            10 => edit.has_projects = !edit.has_projects,
            11 => edit.is_template = !edit.is_template,
            12 => edit.allow_forking = !edit.allow_forking,
            13 => edit.allow_squash_merge = !edit.allow_squash_merge,
            14 => edit.allow_merge_commit = !edit.allow_merge_commit,
            15 => edit.allow_rebase_merge = !edit.allow_rebase_merge,
            16 => edit.allow_auto_merge = !edit.allow_auto_merge,
            17 => edit.delete_branch_on_merge = !edit.delete_branch_on_merge,
            18 => edit.allow_update_branch = !edit.allow_update_branch,
            19 => edit.web_commit_signoff_required = !edit.web_commit_signoff_required,
            20 => edit.cycle_squash_title(),
            21 => edit.cycle_squash_message(),
            22 => edit.cycle_merge_title(),
            23 => edit.cycle_merge_message(),
            24 => edit.use_squash_pr_title_as_default = !edit.use_squash_pr_title_as_default,
            _ => {}
        }
    }

    pub fn save_repo_edit(&mut self) {
        let Some(edit) = self.repo_edit.as_mut() else {
            return;
        };
        if edit.saving {
            return;
        }
        edit.editing = false;
        edit.error = None;
        edit.saving = true;
        let full_name = edit.full_name.clone();
        let name = edit.name.value.trim().to_string();
        if name.is_empty() {
            edit.saving = false;
            edit.error = Some("仓库名不能空着呀喵~".to_string());
            return;
        }
        let default_branch = edit.default_branch.value.trim().to_string();
        if default_branch.is_empty() {
            edit.saving = false;
            edit.error = Some("默认分支不能空着呀喵~".to_string());
            return;
        }
        let base = &edit.base;
        let mut patch = serde_json::Map::new();
        let mut set = |key: &str, changed: bool, value: serde_json::Value| {
            if changed {
                patch.insert(key.to_string(), value);
            }
        };
        let description = edit.description.value.trim().to_string();
        let base_description = base.description.clone().unwrap_or_default();
        set("name", name != base.name, serde_json::Value::String(name));
        set(
            "description",
            description != base_description.trim(),
            if description.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::Value::String(description)
            },
        );
        let homepage = edit.homepage.value.trim().to_string();
        let base_homepage = base.homepage.clone().unwrap_or_default();
        set(
            "homepage",
            homepage != base_homepage.trim(),
            if homepage.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::Value::String(homepage)
            },
        );
        let topics = edit.topics_list();
        let base_topics: Vec<String> = base
            .topics
            .iter()
            .map(|topic| topic.to_ascii_lowercase())
            .collect();
        set("topics", topics != base_topics, serde_json::json!(topics));
        set(
            "default_branch",
            default_branch != base.default_branch.trim(),
            serde_json::Value::String(default_branch),
        );
        // 只提交改过的字段：列表缓存可能缺字段，整包提交会触发 422。
        set(
            "private",
            edit.private != base.private,
            serde_json::json!(edit.private),
        );
        set(
            "archived",
            edit.archived != base.archived,
            serde_json::json!(edit.archived),
        );
        set(
            "has_issues",
            edit.has_issues != base.has_issues,
            serde_json::json!(edit.has_issues),
        );
        set(
            "has_discussions",
            edit.has_discussions != base.has_discussions,
            serde_json::json!(edit.has_discussions),
        );
        set(
            "has_wiki",
            edit.has_wiki != base.has_wiki,
            serde_json::json!(edit.has_wiki),
        );
        set(
            "has_projects",
            edit.has_projects != base.has_projects,
            serde_json::json!(edit.has_projects),
        );
        set(
            "is_template",
            edit.is_template != base.is_template,
            serde_json::json!(edit.is_template),
        );
        set(
            "allow_forking",
            edit.allow_forking != base.allow_forking,
            serde_json::json!(edit.allow_forking),
        );
        set(
            "allow_squash_merge",
            edit.allow_squash_merge != base.allow_squash_merge,
            serde_json::json!(edit.allow_squash_merge),
        );
        set(
            "allow_merge_commit",
            edit.allow_merge_commit != base.allow_merge_commit,
            serde_json::json!(edit.allow_merge_commit),
        );
        set(
            "allow_rebase_merge",
            edit.allow_rebase_merge != base.allow_rebase_merge,
            serde_json::json!(edit.allow_rebase_merge),
        );
        set(
            "allow_auto_merge",
            edit.allow_auto_merge != base.allow_auto_merge,
            serde_json::json!(edit.allow_auto_merge),
        );
        set(
            "delete_branch_on_merge",
            edit.delete_branch_on_merge != base.delete_branch_on_merge,
            serde_json::json!(edit.delete_branch_on_merge),
        );
        set(
            "allow_update_branch",
            edit.allow_update_branch != base.allow_update_branch,
            serde_json::json!(edit.allow_update_branch),
        );
        set(
            "web_commit_signoff_required",
            edit.web_commit_signoff_required != base.web_commit_signoff_required,
            serde_json::json!(edit.web_commit_signoff_required),
        );
        set(
            "use_squash_pr_title_as_default",
            edit.use_squash_pr_title_as_default != base.use_squash_pr_title_as_default,
            serde_json::json!(edit.use_squash_pr_title_as_default),
        );
        set(
            "squash_merge_commit_title",
            edit.squash_merge_commit_title != base.squash_merge_commit_title,
            serde_json::json!(edit.squash_merge_commit_title),
        );
        set(
            "squash_merge_commit_message",
            edit.squash_merge_commit_message != base.squash_merge_commit_message,
            serde_json::json!(edit.squash_merge_commit_message),
        );
        set(
            "merge_commit_title",
            edit.merge_commit_title != base.merge_commit_title,
            serde_json::json!(edit.merge_commit_title),
        );
        set(
            "merge_commit_message",
            edit.merge_commit_message != base.merge_commit_message,
            serde_json::json!(edit.merge_commit_message),
        );
        if patch.is_empty() {
            self.repo_edit = None;
            self.overlay = None;
            self.set_status(StatusKind::Info, "什么都没改呀，人家就不打扰 GitHub 啦喵~");
            return;
        }
        let patch = serde_json::Value::Object(patch);
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.update_repository(&full_name, &patch);
            let _ = tx.send(Msg::RepoUpdated(result));
        });
    }

    pub fn open_publish_release(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道发哪个喵~");
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "只能给自己的仓库发发行版哦喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，发不了发行版喵~");
            return;
        }
        self.release_draft = Some(ReleaseDraft::from_config(repo, &self.config));
        self.overlay = Some(Overlay::PublishRelease);
    }

    pub fn open_edit_release(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道改哪个喵~");
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "只能改自己仓库的发行版哦喵~");
            return;
        }
        let Some(release) = self.selected_release() else {
            self.set_status(StatusKind::Info, "先挑一个发行版嘛喵~");
            return;
        };
        if release.id == 0 {
            self.fetch_releases(&repo);
            self.set_status(
                StatusKind::Info,
                "发行版缓存太旧啦，人家正在刷新，刷好再按 e 喵~",
            );
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，改不了发行版喵~");
            return;
        }
        let latest = self.release_selected == 0;
        self.release_draft = Some(ReleaseDraft::edit(repo, &release, latest));
        self.overlay = Some(Overlay::PublishRelease);
    }

    pub fn edit_selected_release(&mut self) {
        if self.page == Page::Repo {
            if self.repo_pane != RepoPane::Releases {
                self.set_status(StatusKind::Info, "先切到发行版面板再按 e 喵~");
                return;
            }
            let index = self.release_selected;
            if index >= self.releases.len() {
                self.set_status(StatusKind::Info, "先挑一个发行版嘛喵~");
                return;
            }
            self.open_release_detail(index);
        }
        self.open_edit_release();
    }

    pub fn open_delete_release_asset(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "只能删自己仓库的附件哦喵~");
            return;
        }
        let Some(asset) = self.selected_release_asset() else {
            self.set_status(StatusKind::Info, "先挑一个附件嘛喵~");
            return;
        };
        if asset.id == 0 {
            self.set_status(StatusKind::Error, "这个附件没有 ID，删不了喵~");
            return;
        }
        self.release_asset_delete = Some(asset);
        self.release_asset_deleting = false;
        self.release_asset_error = None;
        self.overlay = Some(Overlay::DeleteReleaseAsset);
    }

    pub fn confirm_delete_release_asset(&mut self) {
        if self.release_asset_deleting {
            return;
        }
        let Some(asset) = self.release_asset_delete.clone() else {
            return;
        };
        let Some(repo) = self.effective_repo() else {
            return;
        };
        let repo_name = repo.display_full_name();
        self.release_asset_deleting = true;
        self.release_asset_error = None;
        self.set_status(
            StatusKind::Error,
            &format!("正在删掉附件 {}，这个操作不能撤销喵~", asset.name),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.delete_release_asset(&repo_name, asset.id);
            let _ = tx.send(Msg::ReleaseAssetDeleted {
                repo: repo_name,
                asset_name: asset.name,
                asset_id: asset.id,
                result,
            });
        });
    }

    fn toggle_release_field(&mut self, field: ReleaseField) {
        let Some(draft) = self.release_draft.as_mut() else {
            return;
        };
        draft.field = field;
        match field {
            ReleaseField::Draft => draft.draft = !draft.draft,
            ReleaseField::Prerelease => draft.prerelease = !draft.prerelease,
            ReleaseField::GenerateNotes => draft.generate_notes = !draft.generate_notes,
            ReleaseField::Latest => draft.latest = !draft.latest,
            _ => {}
        }
    }

    pub fn handle_release_key(&mut self, key: KeyEvent) {
        let Some(draft) = self.release_draft.as_mut() else {
            self.overlay = None;
            return;
        };
        if draft.publishing {
            return;
        }
        if draft.confirming {
            match key.code {
                KeyCode::Enter => self.confirm_release(),
                KeyCode::Esc => {
                    draft.confirming = false;
                    self.set_status(StatusKind::Info, "取消发布啦喵~");
                }
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.release_draft = None;
                return;
            }
            KeyCode::Tab => {
                draft.field = draft.field.next_allowed(draft.editing());
                return;
            }
            KeyCode::BackTab => {
                draft.field = draft.field.prev_allowed(draft.editing());
                return;
            }
            _ => {}
        }
        let field = draft.field;
        match field {
            ReleaseField::ExistingAssets => match key.code {
                KeyCode::Down | KeyCode::Char('j') => draft.move_existing_asset_selection(1),
                KeyCode::Up | KeyCode::Char('k') => draft.move_existing_asset_selection(-1),
                KeyCode::Home | KeyCode::Char('g') => draft.asset_selected = 0,
                KeyCode::End | KeyCode::Char('G') => {
                    draft.asset_selected = draft.existing_assets.len().saturating_sub(1);
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    let index = draft.asset_selected;
                    draft.toggle_existing_asset_delete(index);
                }
                _ => {}
            },
            ReleaseField::Draft
            | ReleaseField::Prerelease
            | ReleaseField::GenerateNotes
            | ReleaseField::Latest => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.toggle_release_field(field);
                }
            }
            _ => {
                if key.code == KeyCode::Enter && field != ReleaseField::Notes {
                    draft.field = field.next_allowed(draft.editing());
                    return;
                }
                let Some(input) = field.text_input_mut(draft) else {
                    return;
                };
                match key.code {
                    KeyCode::Enter => input.insert('\n'),
                    KeyCode::Backspace => input.backspace(),
                    KeyCode::Delete => input.delete(),
                    KeyCode::Left => input.left(),
                    KeyCode::Right => input.right(),
                    KeyCode::Home => input.home(),
                    KeyCode::End => input.end(),
                    KeyCode::Char(ch) if !ch.is_control() => input.insert(ch),
                    _ => {}
                }
            }
        }
    }

    pub fn submit_release(&mut self) {
        let Some(draft) = self.release_draft.as_mut() else {
            return;
        };
        if draft.publishing {
            return;
        }
        let tag = draft.tag.value.trim().to_string();
        if tag.is_empty() {
            draft.field = ReleaseField::Tag;
            draft.error = Some("标签不能空着喵~".to_string());
            return;
        }
        if tag.chars().any(char::is_whitespace) {
            draft.field = ReleaseField::Tag;
            draft.error = Some("标签里不能有空格喵~".to_string());
            return;
        }
        if !draft.editing() && draft.notes.value.trim().is_empty() && !draft.generate_notes {
            draft.field = ReleaseField::GenerateNotes;
            draft.error = Some("说明空着时要打开「自动生成说明」喵~".to_string());
            return;
        }
        for asset in draft.assets_list() {
            if !std::path::Path::new(&asset).is_file() {
                draft.field = ReleaseField::Assets;
                draft.error = Some(format!("附件找不到喵~：{asset}（要写本地文件路径哦）"));
                return;
            }
        }
        draft.error = None;
        draft.confirming = true;
        let repo = draft.repo.display_full_name();
        let action = if draft.editing() { "保存" } else { "发布" };
        self.set_status(
            StatusKind::Info,
            &format!("要{action} {repo} {tag} 吗？Enter 确认，Esc 取消喵~"),
        );
    }

    pub fn confirm_release(&mut self) {
        let Some(draft) = self.release_draft.clone() else {
            return;
        };
        if draft.publishing {
            return;
        }
        let repo = draft.repo.display_full_name();
        let tag = draft.tag.value.trim().to_string();
        let payload = draft.payload();
        let assets = draft.assets_list();
        let deleted_assets = draft.deleted_assets.clone();
        let editing_id = draft.editing_id;
        if let Some(current) = self.release_draft.as_mut() {
            current.publishing = true;
            current.confirming = false;
            current.error = None;
        }
        self.set_status(
            StatusKind::Info,
            &format!(
                "正在给 {repo} {} {tag} 喵~...",
                if editing_id.is_some() {
                    "保存"
                } else {
                    "发布"
                }
            ),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let created = editing_id.is_none();
            let result = match editing_id {
                Some(id) => client.update_release(&repo, id, &payload),
                None => client.create_release(&repo, &payload),
            };
            let result = result.map(|release| {
                let mut uploaded = 0;
                let mut deleted = 0;
                let mut asset_error = None;
                for asset in &assets {
                    match client.upload_release_asset(
                        &repo,
                        release.id,
                        std::path::Path::new(asset),
                    ) {
                        Ok(()) => uploaded += 1,
                        Err(error) => {
                            asset_error = Some(format!("附件 {asset} 没传上：{error}"));
                            break;
                        }
                    }
                }
                if asset_error.is_none() && !created {
                    for asset_id in &deleted_assets {
                        match client.delete_release_asset(&repo, *asset_id) {
                            Ok(()) => deleted += 1,
                            Err(error) => {
                                asset_error = Some(format!("旧附件没删掉：{error}"));
                                break;
                            }
                        }
                    }
                }
                (release, uploaded, deleted, asset_error)
            });
            let _ = tx.send(if created {
                Msg::ReleasePublished { repo, result }
            } else {
                Msg::ReleaseUpdated { repo, result }
            });
        });
    }

    fn clear_release_draft(&mut self) {
        let defaults = (
            self.config.release_default_draft,
            self.config.release_default_prerelease,
            self.config.release_default_generate_notes,
            self.config.release_default_latest,
        );
        let Some(draft) = self.release_draft.as_mut() else {
            return;
        };
        if draft.publishing {
            return;
        }
        let target = draft.target.value.clone();
        draft.tag = TextInput::new("");
        draft.title = TextInput::new("");
        draft.assets = TextInput::new("");
        draft.notes = TextInput::new("");
        draft.target = TextInput::new(target);
        draft.draft = defaults.0;
        draft.prerelease = defaults.1;
        draft.generate_notes = defaults.2;
        draft.latest = defaults.3;
        draft.field = ReleaseField::Tag;
        draft.confirming = false;
        draft.error = None;
        self.set_status(StatusKind::Info, "发布表单清空啦喵~");
    }

    fn handle_repo_edit_key(&mut self, key: KeyEvent) {
        let Some(edit) = self.repo_edit.as_mut() else {
            self.overlay = None;
            return;
        };
        if edit.saving {
            return;
        }
        if edit.editing {
            let row = edit.row;
            match key.code {
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    edit.editing = false;
                    if row < 3 {
                        edit.row += 1;
                    }
                }
                KeyCode::Esc => edit.editing = false,
                KeyCode::Backspace => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.backspace();
                    }
                }
                KeyCode::Delete => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.delete();
                    }
                }
                KeyCode::Left => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.left();
                    }
                }
                KeyCode::Right => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.right();
                    }
                }
                KeyCode::Home => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.home();
                    }
                }
                KeyCode::End => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.end();
                    }
                }
                KeyCode::Char(ch) => {
                    if let Some(input) = repo_edit_input(edit, row) {
                        input.insert(ch);
                    }
                }
                _ => {}
            }
            return;
        }
        let row = edit.row;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                self.repo_edit = None;
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_repo_edit_row(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_repo_edit_row(1),
            KeyCode::Char('g') | KeyCode::Home => {
                if let Some(edit) = self.repo_edit.as_mut() {
                    edit.row = 0;
                }
            }
            KeyCode::Char('G') | KeyCode::End => {
                if let Some(edit) = self.repo_edit.as_mut() {
                    edit.row = REPO_EDIT_LAST_ROW;
                }
            }
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => match row {
                0..=4 => {
                    if let Some(edit) = self.repo_edit.as_mut() {
                        edit.editing = true;
                    }
                }
                5 => self.toggle_repo_visibility(),
                6 => self.toggle_repo_archived(),
                7..=REPO_EDIT_LAST_ROW => self.toggle_repo_flag(row),
                _ => {}
            },
            KeyCode::Left | KeyCode::Right => match row {
                5 => self.toggle_repo_visibility(),
                6 => self.toggle_repo_archived(),
                7..=REPO_EDIT_LAST_ROW => self.toggle_repo_flag(row),
                _ => {}
            },
            KeyCode::Char('s') => self.save_repo_edit(),
            _ => {}
        }
    }

    pub fn tick(&mut self) {
        self.sync_overlay_animation();
        self.tick_action_auto_refresh();
        if self.page == Page::ReleaseDetail
            && self
                .selected_release_asset()
                .is_some_and(|asset| format::text_width(&asset.name) > 20)
        {
            self.release_asset_scroll = self.release_asset_scroll.wrapping_add(1);
        }
        if let Some(pending) = self.pending_detail.take() {
            if pending.at.elapsed() >= Duration::from_millis(220) {
                self.fetch_detail_if_needed(pending.repo, false);
            } else {
                self.pending_detail = Some(pending);
            }
        }
        if let Some(pending) = self.pending_commit_detail.take() {
            if pending.at.elapsed() >= Duration::from_millis(220) {
                self.fetch_pending_commit_detail(pending);
            } else {
                self.pending_commit_detail = Some(pending);
            }
        }
    }

    /// 工作流还在跑的时候，静静每几秒自己刷新一次，别让页面停在“进行中”喵~
    fn tick_action_auto_refresh(&mut self) {
        if !matches!(self.page, Page::Actions | Page::ActionRunDetail) {
            self.action_auto_refresh_at = None;
            return;
        }
        let active = if self.page == Page::Actions {
            self.action_runs.iter().any(|run| run.status != "completed")
                || self
                    .selected_action_run()
                    .is_some_and(|run| run.status != "completed")
        } else {
            self.action_run_detail
                .as_ref()
                .is_some_and(|run| run.status != "completed")
                || self.action_jobs.iter().any(|job| job.status != "completed")
        };
        if !active {
            self.action_auto_refresh_at = None;
            return;
        }
        let ready = self
            .action_auto_refresh_at
            .map(|at| at.elapsed() >= Duration::from_secs(4))
            .unwrap_or(true);
        if !ready {
            return;
        }
        self.action_auto_refresh_at = Some(Instant::now());
        if self.page == Page::Actions {
            self.fetch_action_runs(true);
            if let Some(run) = self.selected_action_run()
                && run.status != "completed"
            {
                self.fetch_action_jobs(run.id);
            }
        } else {
            self.sync_action_selection_to_detail();
            self.fetch_action_runs(true);
            if let Some(run_id) = self.action_run_detail.as_ref().map(|run| run.id) {
                let detail_running = self
                    .action_run_detail
                    .as_ref()
                    .is_some_and(|run| run.status != "completed");
                let jobs_running = self
                    .action_jobs
                    .iter()
                    .any(|job| job.status != "completed");
                if detail_running || jobs_running {
                    self.fetch_action_jobs(run_id);
                }
                if detail_running {
                    self.fetch_action_artifacts(run_id);
                }
            }
        }
    }

    /// 有转圈、滚动或弹窗动画时才需要连续重绘喵~
    pub fn needs_animation(&self) -> bool {
        if !self.download_jobs.is_empty() || self.busy_text().is_some() {
            return true;
        }
        if self.overlay.is_some() && self.overlay_progress() < 1.0 {
            return true;
        }
        if self.page == Page::ReleaseDetail
            && self
                .selected_release_asset()
                .is_some_and(|asset| format::text_width(&asset.name) > 20)
        {
            return true;
        }
        if self.overlay.is_some_and(|overlay| {
            matches!(overlay, Overlay::Languages)
                && self.language_overlay_since.elapsed().as_millis() as f32
                    <= LANGUAGE_OVERLAY_ANIM_MS
        }) {
            return true;
        }
        self.language_overlay_closing
            .is_some_and(|(_, at)| at.elapsed().as_millis() as f32 <= LANGUAGE_OVERLAY_ANIM_MS)
    }

    /// 弹窗换了就重新计时，让开启动效从头播喵~
    fn sync_overlay_animation(&mut self) {
        if self.overlay_anim_key != self.overlay {
            self.overlay_anim_key = self.overlay;
            self.overlay_since = Instant::now();
        }
    }

    /// 通用弹窗开启动效进度：0 是刚开，1 是完全展开喵~
    pub fn overlay_progress(&self) -> f32 {
        if matches!(self.overlay, Some(Overlay::Languages)) {
            return 1.0;
        }
        (self.overlay_since.elapsed().as_millis() as f32 / OVERLAY_ANIM_MS).clamp(0.0, 1.0)
    }

    /// 这一帧要不要播开启动效（第一帧先完整画，之后才卷喵~）
    pub fn overlay_animating(&self) -> bool {
        self.overlay_anim_key == self.overlay && self.overlay_progress() < 1.0
    }

    pub fn busy_text(&self) -> Option<&'static str> {
        if self.user_loading {
            return Some("人家正在确认身份喵~...");
        }
        if self.page == Page::Account && self.rate_loading {
            return Some("人家正在数 API 额度喵~...");
        }
        if self.page == Page::Notifications && self.notifications_loading.is_some() {
            return Some("人家正在收通知喵~...");
        }
        if self.notifications_clearing {
            return Some("人家正在把通知全都标成已读喵~...");
        }
        if self.notification_marking.is_some() {
            return Some("人家正在把通知标成已读喵~...");
        }
        if self.page == Page::Issues && self.issues_loading.is_some() {
            return Some("人家正在翻议题和合并请求喵~...");
        }
        if self.page == Page::Actions && self.action_runs_loading {
            return Some("人家正在翻工作流记录喵~...");
        }
        if self.page == Page::Actions
            && self
                .selected_action_run()
                .is_some_and(|run| self.action_jobs_loading == Some(run.id))
        {
            return Some("人家正在读任务详情喵~...");
        }
        if self.page == Page::ActionRunDetail
            && self
                .action_run_detail
                .as_ref()
                .is_some_and(|run| self.action_jobs_loading == Some(run.id))
        {
            return Some("人家正在翻任务和步骤喵~...");
        }
        if self.page == Page::ActionRunDetail
            && self
                .action_run_detail
                .as_ref()
                .is_some_and(|run| self.action_artifacts_loading == Some(run.id))
        {
            return Some("人家正在点构建产物喵~...");
        }
        if self.action_rerun_loading.is_some() && self.page != Page::Home {
            return Some("人家正在把这次运行重新送上去喵~...");
        }
        if self.page == Page::ActionJobLog && self.action_log_loading.is_some() {
            return Some("人家正在把任务日志抱回来喵~...");
        }
        if self.workflow_running {
            return Some("人家正在把工作流交给 GitHub 喵~...");
        }
        if self.action_workflows_loading && self.overlay == Some(Overlay::RunWorkflow) {
            return Some("人家正在取工作流列表喵~...");
        }
        if self.repo_edit.as_ref().is_some_and(|edit| edit.saving) {
            return Some("人家正在把改动递给 GitHub 喵~...");
        }
        if self.repos_loading && self.page == Page::Repositories {
            return Some("人家正在一页一页搬仓库列表喵~...");
        }
        if self.starred_loading && self.page == Page::Starred {
            return Some("人家正在把全部收藏都整理出来喵~...");
        }
        if self.page == Page::Profile && (self.profile_user_loading || self.profile_repos_loading) {
            return Some("人家正在翻这个人的主页喵~...");
        }
        if self.fork_loading.is_some() {
            return Some("人家正在帮你 Fork 仓库喵~...");
        }
        if self.delete_loading.is_some() {
            return Some("人家正在删除仓库喵~...");
        }
        if self.local_clone_busy.is_some() {
            return Some("人家正在本地仓库上忙活喵~...");
        }
        if self.page == Page::LocalClones && self.local_clone_loading {
            return Some("人家正在数本地克隆喵~...");
        }
        if self.search_loading && self.page == Page::Search {
            return Some("人家正在翻找仓库喵~...");
        }
        if self.search_user_loading && self.page == Page::Search {
            return Some("人家正在翻找用户喵~...");
        }
        if self.commits_loading.is_some()
            && matches!(
                self.page,
                Page::Commits | Page::CommitDetail | Page::CommitFile
            )
        {
            return Some("人家正在翻提交记录喵~...");
        }
        if self.branches_loading.is_some() && self.page == Page::Branches {
            return Some("人家正在取分支列表喵~...");
        }
        if self.trending_loading && self.page == Page::Trending {
            return Some("人家正在打听最近的热门仓库喵~...");
        }
        if self.star_loading.is_some() {
            return Some("人家正在改星星喵~...");
        }
        if self.page == Page::Repo && self.tree_loading.is_some() {
            return Some("人家正在翻仓库的文件树喵~...");
        }
        if self.page == Page::Repo && self.readme_loading.is_some() {
            return Some("人家正在读 README 喵~...");
        }
        if matches!(self.page, Page::Repo | Page::ReleaseDetail) && self.releases_loading.is_some()
        {
            return Some("人家正在取发行版喵~...");
        }
        if self.detail_loading.is_some()
            && matches!(
                self.page,
                Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Repo
            )
        {
            return Some("人家正在读仓库详情喵~...");
        }
        None
    }

    pub fn download_summary(&self) -> Option<String> {
        let count = self.download_jobs.len();
        if count == 0 {
            return None;
        }
        if count == 1 {
            let job = &self.download_jobs[0];
            return Some(format!(
                "{} 开始{} {}喵~ 9 键看后台",
                icons::DOWNLOAD,
                job.kind.label(),
                format::truncate(&job.label, 32)
            ));
        }
        Some(format!(
            "{} {} 个后台任务在跑喵~ 9 键看后台页",
            icons::DOWNLOAD, count
        ))
    }


    pub fn download_path_label(&self) -> String {
        format::display_path(&self.config.expanded_download_dir())
    }

    pub fn spinner(&self) -> &'static str {
        format::spinner(self.started_at.elapsed().as_millis() as u64 / 120)
    }

    pub fn set_status(&mut self, kind: StatusKind, text: &str) {
        self.status = Status {
            text: text.to_string(),
            kind,
        };
    }

    pub fn refresh_cache_stats(&mut self) {
        if self
            .cache_stats_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        self.cache_stats = self.cache.stats();
        self.cache_stats_at = Some(Instant::now());
    }

    fn refresh_cache_stats_now(&mut self) {
        self.cache_stats_at = None;
        self.refresh_cache_stats();
    }

    pub fn current_list_page(&self) -> Page {
        if self.page.is_repo_page() {
            self.return_page
        } else {
            self.page
        }
    }

    fn raw_list(&self, page: Page) -> &[Repo] {
        match page {
            Page::Starred => &self.starred,
            Page::Profile => &self.profile_repos,
            Page::Search => &self.search_results,
            Page::Trending => &self.trending,
            _ => &self.repos,
        }
    }

    pub fn visible_indices(&self) -> Vec<usize> {
        self.visible_indices_for(self.current_list_page())
    }

    fn filter_for(&self, page: Page) -> &TextInput {
        match page {
            Page::Starred => &self.star_filter,
            Page::Search => &self.search_filter,
            Page::Trending => &self.trending_filter,
            Page::Profile => &self.profile_filter,
            _ => &self.repo_filter,
        }
    }

    fn filter_for_mut(&mut self, page: Page) -> &mut TextInput {
        match page {
            Page::Starred => &mut self.star_filter,
            Page::Search => &mut self.search_filter,
            Page::Trending => &mut self.trending_filter,
            Page::Profile => &mut self.profile_filter,
            _ => &mut self.repo_filter,
        }
    }

    pub fn current_filter(&self) -> &TextInput {
        self.filter_for(self.page)
    }

    pub fn list_filter_active(&self) -> bool {
        let page = self.page;
        if !matches!(
            page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Profile
        ) {
            return false;
        }
        let language_active = matches!(page, Page::Repositories | Page::Trending)
            || (page == Page::Search && self.search_scope == SearchScope::Repositories);
        (language_active && self.language_filter.is_some())
            || !self.current_filter().value.trim().is_empty()
            || (page == Page::Starred && self.star_folder_filter_active())
    }

    pub fn focus_list_filter(&mut self) {
        if !matches!(
            self.page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Profile
        ) {
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = true;
    }

    pub fn focus_user_star_filter(&mut self) {
        if self.page != Page::UserStars {
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.user_stars_filter_focus = true;
    }

    pub fn focus_stargazer_filter(&mut self) {
        if self.page != Page::Stargazers {
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.stargazers_filter_focus = true;
    }

    pub fn focus_release_filter(&mut self) {
        if self.page != Page::Repo || self.repo_pane != RepoPane::Releases {
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = true;
        self.release_asset_filter_focus = false;
    }

    pub fn focus_release_asset_filter(&mut self) {
        if self.page != Page::ReleaseDetail {
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.release_asset_filter_focus = true;
    }

    fn release_matches_filter(release: &Release, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let haystack = format!("{} {}", release.tag_name, release.title()).to_lowercase();
        haystack.contains(query)
    }

    pub fn visible_release_indices(&self) -> Vec<usize> {
        let query = self.release_filter.value.trim().to_lowercase();
        self.releases
            .iter()
            .enumerate()
            .filter(|(_, release)| Self::release_matches_filter(release, &query))
            .map(|(index, _)| index)
            .collect()
    }

    fn repo_matches_filter(repo: &Repo, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {} {}",
            repo.display_full_name(),
            repo.description_text(),
            repo.language_label(),
            repo.topics.join(" ")
        )
        .to_lowercase();
        haystack.contains(query)
    }

    fn visible_indices_for(&self, page: Page) -> Vec<usize> {
        let raw = self.raw_list(page);
        let language = if matches!(
            page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending
        ) {
            self.language_filter.as_deref()
        } else {
            None
        };
        let query = if matches!(
            page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Profile
        ) {
            self.filter_for(page).value.trim().to_lowercase()
        } else {
            String::new()
        };
        let mut indices: Vec<usize> = raw
            .iter()
            .enumerate()
            .filter(|(_, repo)| {
                language
                    .map(|language| repo.language_label().eq_ignore_ascii_case(language))
                    .unwrap_or(true)
                    && (page != Page::Starred || self.repo_in_star_folder_filter(repo))
                    && Self::repo_matches_filter(repo, &query)
            })
            .map(|(index, _)| index)
            .collect();
        match page {
            Page::Repositories => sort_indices(raw, &mut indices, self.repo_sort),
            Page::Starred => sort_star_indices(raw, &mut indices, self.star_sort),
            _ => {}
        }
        indices
    }

    pub fn search_user_indices(&self) -> Vec<usize> {
        let query = self.search_filter.value.trim().to_lowercase();
        self.search_users
            .iter()
            .enumerate()
            .filter(|(_, user)| Self::user_matches_filter(user, &query))
            .map(|(index, _)| index)
            .collect()
    }

    fn user_matches_filter(user: &User, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {} {} {}",
            user.login,
            user.name.as_deref().unwrap_or_default(),
            user.bio.as_deref().unwrap_or_default(),
            user.company.as_deref().unwrap_or_default(),
            user.location.as_deref().unwrap_or_default()
        )
        .to_lowercase();
        haystack.contains(query)
    }

    pub fn selected_search_user(&self) -> Option<User> {
        let indices = self.search_user_indices();
        indices
            .get(self.search_user_selected)
            .and_then(|index| self.search_users.get(*index))
            .cloned()
    }

    pub fn move_search_user(&mut self, delta: i32) {
        let len = self.search_user_indices().len();
        if len == 0 {
            self.search_user_selected = 0;
            return;
        }
        self.search_user_selected =
            (self.search_user_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn select_search_user(&mut self, index: usize) {
        let len = self.search_user_indices().len();
        self.search_user_selected = index.min(len.saturating_sub(1));
    }

    pub fn open_selected_search_user(&mut self) {
        let Some(user) = self.selected_search_user() else {
            self.set_status(StatusKind::Info, "先挑一个用户嘛喵~");
            return;
        };
        self.open_user_profile(user.login);
    }

    pub fn selected_repo(&self) -> Option<Repo> {
        let page = self.current_list_page();
        let indices = self.visible_indices_for(page);
        let selected = self.selection_for(page);
        indices
            .get(selected)
            .and_then(|index| self.raw_list(page).get(*index))
            .cloned()
    }

    pub fn raw_repo(&self, raw_index: usize) -> Repo {
        self.raw_list(self.current_list_page())
            .get(raw_index)
            .cloned()
            .unwrap_or_default()
    }

    fn selection_for(&self, page: Page) -> usize {
        match page {
            Page::Starred => self.star_selected,
            Page::Profile => self.profile_selected,
            Page::Search => self.search_selected,
            Page::Trending => self.trending_selected,
            _ => self.repo_selected,
        }
    }

    fn set_selection_for(&mut self, page: Page, value: usize) {
        match page {
            Page::Starred => self.star_selected = value,
            Page::Profile => self.profile_selected = value,
            Page::Search => self.search_selected = value,
            Page::Trending => self.trending_selected = value,
            _ => self.repo_selected = value,
        }
    }

    fn set_selected_visible(&mut self, index: usize) {
        let page = self.current_list_page();
        let len = self.visible_indices_for(page).len();
        let index = if len == 0 { 0 } else { index.min(len - 1) };
        self.set_selection_for(page, index);
        self.follow_selection();
        self.schedule_selected_detail();
    }

    pub fn select_visible(&mut self, index: usize) {
        self.set_selected_visible(index);
    }

    pub fn move_selection(&mut self, delta: i32) {
        let page = self.current_list_page();
        let len = self.visible_indices_for(page).len();
        if len == 0 {
            return;
        }
        let current = self.selection_for(page) as i32;
        let next = (current + delta).clamp(0, len as i32 - 1) as usize;
        self.set_selected_visible(next);
    }

    pub fn follow_selection(&mut self) {
        let len = self.visible_indices().len();
        if len == 0 {
            self.list_offset = 0;
            return;
        }
        let selected = self.selection_for(self.current_list_page());
        let page_size = self.page_size();
        self.list_offset = page_start(selected, page_size);
        let max_offset = ((len - 1) / page_size) * page_size;
        self.list_offset = self.list_offset.min(max_offset);
    }

    pub fn page_size(&self) -> usize {
        self.viewport_cards.max(1)
    }

    pub fn page_count_for(&self, page: Page) -> usize {
        let len = self.visible_indices_for(page).len();
        page_count(len, self.page_size())
    }

    pub fn current_page_for(&self, page: Page) -> usize {
        page_index(self.selection_for(page), self.page_size()).min(self.page_count_for(page) - 1)
    }

    pub fn page_label(&self) -> String {
        let page = self.current_list_page();
        let len = self.visible_indices_for(page).len();
        format!(
            "第 {}/{} 页 · {} 个喵~",
            self.current_page_for(page) + 1,
            self.page_count_for(page),
            len
        )
    }

    fn is_list_page(page: Page) -> bool {
        matches!(
            page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Profile
        )
    }

    pub fn next_list_page(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(5);
            return;
        }
        let page = self.current_list_page();
        if !Self::is_list_page(page) {
            return;
        }
        let current = self.current_page_for(page);
        if current + 1 >= self.page_count_for(page) {
            self.set_status(StatusKind::Info, "已经是最后一页啦喵~");
            return;
        }
        self.set_list_page(current + 1);
    }

    pub fn prev_list_page(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(-5);
            return;
        }
        let page = self.current_list_page();
        if !Self::is_list_page(page) {
            return;
        }
        let current = self.current_page_for(page);
        if current == 0 {
            self.set_status(StatusKind::Info, "已经是第一页啦喵~");
            return;
        }
        self.set_list_page(current - 1);
    }

    pub fn first_list_page(&mut self) {
        if Self::is_list_page(self.current_list_page()) {
            self.set_list_page(0);
        }
    }

    pub fn last_list_page(&mut self) {
        let page = self.current_list_page();
        if !Self::is_list_page(page) {
            return;
        }
        let last = self.page_count_for(page).saturating_sub(1);
        self.set_list_page(last);
    }

    fn set_list_page(&mut self, target: usize) {
        let page = self.current_list_page();
        let len = self.visible_indices_for(page).len();
        if len == 0 {
            return;
        }
        let start = target.min(self.page_count_for(page) - 1) * self.page_size();
        self.set_selection_for(page, start.min(len - 1));
        self.follow_selection();
        self.schedule_selected_detail();
    }

    pub fn selected_index(&self) -> usize {
        self.selection_for(self.current_list_page())
    }

    fn clamp_selection(&mut self) {
        let stale_folder = match &self.star_folder_filter {
            StarFolderFilter::Folder(name) => !self.star_folders
                .iter()
                .any(|folder| folder.name.eq_ignore_ascii_case(name)),
            _ => false,
        };
        if stale_folder {
            self.star_folder_filter = StarFolderFilter::All;
        }
        for page in [
            Page::Repositories,
            Page::Starred,
            Page::Profile,
            Page::Search,
            Page::Trending,
        ] {
            let len = self.visible_indices_for(page).len();
            let selected = self.selection_for(page);
            if len == 0 {
                self.set_selection_for(page, 0);
            } else if selected >= len {
                self.set_selection_for(page, len - 1);
            }
        }
        self.follow_selection();
        if self.search_scope == SearchScope::Users {
            let users = self.search_user_indices().len();
            if users == 0 {
                self.search_user_selected = 0;
            } else if self.search_user_selected >= users {
                self.search_user_selected = users - 1;
            }
        }
    }

    fn restore_selection(&mut self, previous: Option<String>) {
        let Some(previous) = previous else {
            return;
        };
        let page = self.current_list_page();
        let indices = self.visible_indices_for(page);
        if let Some(position) = indices.iter().position(|index| {
            self.raw_list(page)
                .get(*index)
                .map(|repo| repo.display_full_name() == previous)
                .unwrap_or(false)
        }) {
            self.set_selection_for(page, position);
        }
    }

    pub fn language_counts(&self) -> Vec<(String, usize)> {
        let mut counts: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for repo in self.raw_list(self.current_list_page()) {
            let language = repo.language_label().to_string();
            *counts.entry(language).or_insert(0) += 1;
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by(|left, right| {
            right.1.cmp(&left.1).then_with(|| {
                left.0
                    .to_ascii_lowercase()
                    .cmp(&right.0.to_ascii_lowercase())
            })
        });
        counts
    }

    pub fn language_choices(&self) -> Vec<(Option<String>, String, usize)> {
        let mut choices = vec![(
            None,
            "全部语言喵~".to_string(),
            self.raw_list(self.current_list_page()).len(),
        )];
        for (language, count) in self.language_counts() {
            choices.push((Some(language.clone()), language, count));
        }
        choices
    }

    fn close_language_overlay(&mut self) {
        if let Some(overlay @ Overlay::Languages) = self.overlay {
            self.language_overlay_closing = Some((overlay, Instant::now()));
        }
        self.overlay = None;
    }

    pub fn open_languages(&mut self) {
        self.overlay = Some(Overlay::Languages);
        self.language_overlay_since = Instant::now();
        self.language_overlay_closing = None;
        let choices = self.language_choices();
        self.language_selected = choices
            .iter()
            .position(|(value, _, _)| value.as_deref() == self.language_filter.as_deref())
            .unwrap_or(0);
        let viewport = self.language_viewport.max(1);
        if self.language_selected >= viewport {
            self.language_offset = self.language_selected + 1 - viewport;
        } else {
            self.language_offset = 0;
        }
    }

    pub fn move_language_selection(&mut self, delta: i32) {
        let len = self.language_choices().len();
        if len == 0 {
            return;
        }
        let next = (self.language_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
        self.language_selected = next;
        let viewport = self.language_viewport.max(1);
        if next < self.language_offset {
            self.language_offset = next;
        } else if next >= self.language_offset + viewport {
            self.language_offset = next + 1 - viewport;
        }
    }

    pub fn choose_language_selection(&mut self) {
        let choices = self.language_choices();
        let Some((value, _, _)) = choices.get(self.language_selected) else {
            return;
        };
        self.set_language(value.clone());
    }

    pub fn repo_stats(&self) -> (usize, usize, usize, u64) {
        let public = self.repos.iter().filter(|repo| !repo.private).count();
        let private = self.repos.len().saturating_sub(public);
        let languages = self
            .repos
            .iter()
            .filter(|repo| repo.language.is_some())
            .map(|repo| repo.language_label().to_string())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let stars = self.repos.iter().map(|repo| repo.stargazers_count).sum();
        (public, private, languages, stars)
    }

    pub fn starred_stats(&self) -> (usize, usize, u64) {
        let languages = self
            .starred
            .iter()
            .filter(|repo| repo.language.is_some())
            .map(|repo| repo.language_label().to_string())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let stars = self.starred.iter().map(|repo| repo.stargazers_count).sum();
        (self.starred.len(), languages, stars)
    }

    fn star_folder_contains(folder: &StarFolder, name: &str) -> bool {
        folder.repos.iter().any(|repo| repo.eq_ignore_ascii_case(name))
    }

    fn repo_in_any_star_folder(&self, name: &str) -> bool {
        self.star_folders
            .iter()
            .any(|folder| Self::star_folder_contains(folder, name))
    }

    fn repo_in_star_folder_filter(&self, repo: &Repo) -> bool {
        let name = repo.display_full_name();
        match &self.star_folder_filter {
            StarFolderFilter::All => true,
            StarFolderFilter::Uncategorized => !self.repo_in_any_star_folder(&name),
            StarFolderFilter::Folder(folder_name) => self.star_folders
                .iter()
                .find(|folder| folder.name.eq_ignore_ascii_case(folder_name))
                .map(|folder| Self::star_folder_contains(folder, &name))
                .unwrap_or(true),
        }
    }

    pub fn star_folder_filter_active(&self) -> bool {
        !matches!(self.star_folder_filter, StarFolderFilter::All)
    }

    pub fn star_folder_filter_label(&self) -> String {
        match &self.star_folder_filter {
            StarFolderFilter::All => "全部收藏".to_string(),
            StarFolderFilter::Uncategorized => "未分类".to_string(),
            StarFolderFilter::Folder(name) => name.clone(),
        }
    }

    pub fn star_folders_len(&self) -> usize {
        self.star_folders.len() + 2
    }

    pub fn star_folder_name(&self, index: usize) -> String {
        match index {
            0 => "全部收藏".to_string(),
            1 => "未分类".to_string(),
            _ => self.star_folders
                .get(index - 2)
                .map(|folder| folder.name.clone())
                .unwrap_or_default(),
        }
    }

    pub fn is_repo_starred(&self, name: &str) -> bool {
        self.starred
            .iter()
            .any(|repo| repo.display_full_name().eq_ignore_ascii_case(name))
    }

    /// 收藏夹里所有仓库名，包括已经取消星星、只留在收藏夹文件里的项目喵~
    pub fn star_folder_repo_names(&self, index: usize) -> Vec<String> {
        match index {
            0 => self
                .starred
                .iter()
                .map(Repo::display_full_name)
                .collect(),
            1 => self
                .starred
                .iter()
                .filter(|repo| !self.repo_in_any_star_folder(&repo.display_full_name()))
                .map(Repo::display_full_name)
                .collect(),
            _ => self
                .star_folders
                .get(index.saturating_sub(2))
                .map(|folder| folder.repos.clone())
                .unwrap_or_default(),
        }
    }

    /// 收藏夹页右侧速览用：仓库名和已经加载到的详情；未收藏的项目详情是 None 喵~
    pub fn star_folder_repos(&self, index: usize) -> Vec<(String, Option<Repo>)> {
        match index {
            0 | 1 => self
                .star_folder_repo_names(index)
                .into_iter()
                .map(|name| {
                    let repo = self
                        .starred
                        .iter()
                        .find(|repo| repo.display_full_name().eq_ignore_ascii_case(&name))
                        .cloned();
                    (name, repo)
                })
                .collect(),
            _ => {
                let Some(folder) = self.star_folders.get(index.saturating_sub(2)) else {
                    return Vec::new();
                };
                // 收藏夹可能很大，先把星星列表做成小字典，再逐项找喵~
                let lookup: std::collections::HashMap<String, &Repo> = self
                    .starred
                    .iter()
                    .map(|repo| (repo.display_full_name().to_ascii_lowercase(), repo))
                    .collect();
                folder
                    .repos
                    .iter()
                    .map(|name| {
                        let repo = lookup
                            .get(&name.to_ascii_lowercase())
                            .map(|repo| (*repo).clone());
                        (name.clone(), repo)
                    })
                    .collect()
            }
        }
    }

    /// 星星列表没读回来之前，不要急着把收藏夹里的项目标成「未收藏」喵~
    pub fn starred_status_known(&self) -> bool {
        self.fetched_starred_at.is_some()
    }

    pub fn star_folder_unstarred_count(&self, index: usize) -> usize {
        if index < 2 || !self.starred_status_known() {
            return 0;
        }
        let starred: std::collections::HashSet<String> = self
            .starred
            .iter()
            .map(|repo| repo.display_full_name().to_ascii_lowercase())
            .collect();
        self.star_folders
            .get(index - 2)
            .map(|folder| {
                folder
                    .repos
                    .iter()
                    .filter(|name| !starred.contains(&name.to_ascii_lowercase()))
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn star_folder_filter_unstarred_count(&self) -> usize {
        if !self.starred_status_known() {
            return 0;
        }
        let StarFolderFilter::Folder(name) = &self.star_folder_filter else {
            return 0;
        };
        let Some(folder) = self
            .star_folders
            .iter()
            .find(|folder| folder.name.eq_ignore_ascii_case(name))
        else {
            return 0;
        };
        let starred: std::collections::HashSet<String> = self
            .starred
            .iter()
            .map(|repo| repo.display_full_name().to_ascii_lowercase())
            .collect();
        folder
            .repos
            .iter()
            .filter(|repo| !starred.contains(&repo.to_ascii_lowercase()))
            .count()
    }

    /// 所有收藏夹里不重复的未收藏项目数，分享 / 迁移时一眼知道带了多少喵~
    pub fn star_folder_unstarred_total(&self) -> usize {
        if !self.starred_status_known() {
            return 0;
        }
        let starred: std::collections::HashSet<String> = self
            .starred
            .iter()
            .map(|repo| repo.display_full_name().to_ascii_lowercase())
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        for folder in &self.star_folders {
            for repo in &folder.repos {
                if !starred.contains(&repo.to_ascii_lowercase()) {
                    seen.insert(repo.to_ascii_lowercase());
                }
            }
        }
        seen.len()
    }

    pub fn star_folder_membership_count(&self, index: usize) -> usize {
        self.star_folder_repo_names(index).len()
    }

    pub fn star_folder_is_active_filter(&self, index: usize) -> bool {
        match index {
            0 => matches!(self.star_folder_filter, StarFolderFilter::All),
            1 => matches!(self.star_folder_filter, StarFolderFilter::Uncategorized),
            _ => self.star_folders
                .get(index - 2)
                .is_some_and(|folder| {
                    matches!(&self.star_folder_filter, StarFolderFilter::Folder(name) if name.eq_ignore_ascii_case(&folder.name))
                }),
        }
    }

    pub fn star_folder_target_in(&self, index: usize) -> bool {
        let Some(target) = self.star_folder_target.as_deref() else {
            return false;
        };
        self.star_folders
            .get(index.saturating_sub(2))
            .is_some_and(|folder| index >= 2 && Self::star_folder_contains(folder, target))
    }

    pub fn star_folder_filter_chip_active(&self, filter: &StarFolderFilter) -> bool {
        match (filter, &self.star_folder_filter) {
            (StarFolderFilter::All, StarFolderFilter::All) => true,
            (StarFolderFilter::Uncategorized, StarFolderFilter::Uncategorized) => true,
            (StarFolderFilter::Folder(a), StarFolderFilter::Folder(b)) => {
                a.eq_ignore_ascii_case(b)
            }
            _ => false,
        }
    }

    pub fn open_star_folders(&mut self) {
        let target = match self.page {
            Page::Starred => self.selected_repo().map(|repo| repo.display_full_name()),
            Page::StarFolders => self.star_folder_target.clone(),
            page if page.is_repo_page() => self
                .context_repo()
                .map(|repo| repo.display_full_name())
                .or_else(|| self.selected_repo().map(|repo| repo.display_full_name())),
            _ => None,
        };
        if !matches!(self.page, Page::Starred | Page::StarFolders) {
            self.navigate(Page::Starred);
        }
        self.star_folder_target = target;
        self.star_folders_selected = match &self.star_folder_filter {
            StarFolderFilter::All => 0,
            StarFolderFilter::Uncategorized => 1,
            StarFolderFilter::Folder(name) => self.star_folders
                .iter()
                .position(|folder| folder.name.eq_ignore_ascii_case(name))
                .map(|index| index + 2)
                .unwrap_or(0),
        };
        self.star_folders_selected = self
            .star_folders_selected
            .min(self.star_folders_len().saturating_sub(1));
        self.star_folder_editing = None;
        self.star_folder_input = TextInput::new("");
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
        self.overlay = None;
        self.page = Page::StarFolders;
        self.return_page = Page::Starred;
        self.page_repo = None;
        self.list_filter_focus = false;
        self.pending_detail = None;
    }

    fn close_star_folders(&mut self) {
        self.page = Page::Starred;
        self.return_page = Page::Starred;
        self.nav_offset = 2;
        self.star_folder_editing = None;
        self.star_folder_input = TextInput::new("");
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn move_star_folder_selection(&mut self, delta: i32) {
        let len = self.star_folders_len();
        if len == 0 {
            return;
        }
        self.star_folders_selected = (self.star_folders_selected as i32 + delta)
            .clamp(0, len as i32 - 1) as usize;
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn select_star_folder(&mut self, index: usize) {
        let len = self.star_folders_len();
        if len == 0 {
            self.star_folders_selected = 0;
        } else {
            self.star_folders_selected = index.min(len - 1);
        }
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn set_star_folder_filter(&mut self, filter: StarFolderFilter) {
        let label = match &filter {
            StarFolderFilter::All => "全部收藏".to_string(),
            StarFolderFilter::Uncategorized => "未分类".to_string(),
            StarFolderFilter::Folder(name) => name.clone(),
        };
        self.star_folder_filter = filter;
        self.star_selected = 0;
        self.list_offset = 0;
        self.clamp_selection();
        self.schedule_selected_detail();
        self.set_status(
            StatusKind::Info,
            &format!("收藏夹切到「{label}」啦喵~按左右键还能换下一个哦喵~"),
        );
    }

    pub fn cycle_star_folder_filter(&mut self, delta: i32) {
        let len = self.star_folders_len();
        if len <= 1 {
            return;
        }
        let current = match &self.star_folder_filter {
            StarFolderFilter::All => 0,
            StarFolderFilter::Uncategorized => 1,
            StarFolderFilter::Folder(name) => self.star_folders
                .iter()
                .position(|folder| folder.name.eq_ignore_ascii_case(name))
                .map(|index| index + 2)
                .unwrap_or(0),
        };
        let next = (current as i32 + delta).rem_euclid(len as i32) as usize;
        let filter = match next {
            0 => StarFolderFilter::All,
            1 => StarFolderFilter::Uncategorized,
            index => StarFolderFilter::Folder(
                self.star_folders[index - 2].name.clone(),
            ),
        };
        self.set_star_folder_filter(filter);
    }

    pub fn start_new_star_folder(&mut self) {
        self.star_folder_editing = Some(StarFolderEdit::New);
        self.star_folder_input = TextInput::new("");
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn start_rename_star_folder(&mut self) {
        let index = self.star_folders_selected;
        if index < 2 {
            self.star_folder_error = Some("全部收藏和未分类不能改名喵~".to_string());
            return;
        }
        let Some(name) = self.star_folders.get(index - 2).map(|f| f.name.clone()) else {
            self.star_folder_error = Some("这个收藏夹不见啦喵~".to_string());
            return;
        };
        self.star_folder_editing = Some(StarFolderEdit::Rename(name.clone()));
        self.star_folder_input = TextInput::new(name);
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn start_add_star_folder_repo(&mut self) {
        let index = self.star_folders_selected;
        if index < 2 {
            self.star_folder_error =
                Some("先挑一个收藏夹，再按 a 往里面加仓库喵~".to_string());
            return;
        }
        let Some(name) = self.star_folders.get(index - 2).map(|f| f.name.clone()) else {
            self.star_folder_error = Some("这个收藏夹不见啦喵~".to_string());
            return;
        };
        self.star_folder_editing = Some(StarFolderEdit::AddRepo(name));
        self.star_folder_input = TextInput::new("");
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
    }

    pub fn delete_star_folder(&mut self) {
        let index = self.star_folders_selected;
        if index < 2 {
            self.star_folder_error = Some("全部收藏和未分类不能删哦喵~".to_string());
            return;
        }
        let Some(name) = self.star_folders.get(index - 2).map(|f| f.name.clone()) else {
            self.star_folder_error = Some("这个收藏夹已经不见啦喵~".to_string());
            return;
        };
        if self.star_folder_pending_delete.as_deref() != Some(name.as_str()) {
            self.star_folder_pending_delete = Some(name.clone());
            self.star_folder_error = Some(format!("再按一次 d 就删掉「{name}」啦喵~"));
            return;
        }
        self.star_folders.remove(index - 2);
        if matches!(&self.star_folder_filter, StarFolderFilter::Folder(current) if current.eq_ignore_ascii_case(&name))
        {
            self.star_folder_filter = StarFolderFilter::All;
            self.star_selected = 0;
        }
        self.star_folders_selected = self
            .star_folders_selected
            .min(self.star_folders_len().saturating_sub(1));
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
        if self.persist_star_folders() {
            self.clamp_selection();
            self.schedule_selected_detail();
            self.set_status(StatusKind::Ok, &format!("收藏夹「{name}」删掉啦喵~"));
        }
    }

    pub fn commit_star_folder_edit(&mut self) {
        let Some(edit) = self.star_folder_editing.clone() else {
            return;
        };

        // 手动加仓库：不要求已经点过星星，分享 / 迁移过来时可以先把清单补全喵~
        if let StarFolderEdit::AddRepo(folder_name) = &edit {
            let Some(repo) = normalize_repo_full_name(&self.star_folder_input.value) else {
                self.star_folder_error =
                    Some("仓库要写成 owner/name 或 GitHub 地址喵~".to_string());
                return;
            };
            let Some(index) = self
                .star_folders
                .iter()
                .position(|folder| folder.name.eq_ignore_ascii_case(folder_name))
            else {
                self.star_folder_editing = None;
                self.star_folder_error = Some("这个收藏夹不见啦喵~".to_string());
                return;
            };
            if self.star_folders[index]
                .repos
                .iter()
                .any(|item| item.eq_ignore_ascii_case(&repo))
            {
                self.star_folder_error =
                    Some(format!("{repo} 已经在这个收藏夹里啦喵~"));
                return;
            }
            let starred = self.is_repo_starred(&repo);
            self.star_folders[index].repos.push(repo.clone());
            self.star_folder_editing = None;
            self.star_folder_input = TextInput::new("");
            self.star_folder_error = None;
            if self.persist_star_folders() {
                self.clamp_selection();
                let message = if starred {
                    format!("把 {repo} 放进「{folder_name}」啦喵~")
                } else {
                    format!("把未收藏的 {repo} 记进「{folder_name}」啦，以后也会一直显示喵~")
                };
                self.set_status(StatusKind::Ok, &message);
            }
            return;
        }

        let name: String = self
            .star_folder_input
            .value
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(32)
            .collect();
        let name = name.trim().to_string();
        if name.is_empty() {
            self.star_folder_error = Some("收藏夹名字不能空着喵~".to_string());
            return;
        }
        match edit {
            StarFolderEdit::New => {
                if self
                    .star_folders
                    .iter()
                    .any(|folder| folder.name.eq_ignore_ascii_case(&name))
                {
                    self.star_folder_error = Some(format!("已经有叫「{name}」的收藏夹啦喵~"));
                    return;
                }
                if self.star_folders.len() >= 32 {
                    self.star_folder_error = Some("收藏夹太多啦，32 个已经够用喵~".to_string());
                    return;
                }
                let mut repos = Vec::new();
                if let Some(target) = self.star_folder_target.as_deref() {
                    if let Some(repo) = normalize_repo_full_name(target) {
                        repos.push(repo);
                    }
                }
                let added_repo = !repos.is_empty();
                self.star_folders.push(StarFolder {
                    name: name.clone(),
                    repos,
                });
                self.star_folders_selected = self.star_folders.len() + 1;
                self.star_folder_editing = None;
                self.star_folder_input = TextInput::new("");
                self.star_folder_error = None;
                if self.persist_star_folders() {
                    self.clamp_selection();
                    let message = if added_repo {
                        format!("收藏夹「{name}」建好啦，仓库也放进去啦喵~")
                    } else {
                        format!("收藏夹「{name}」建好啦喵~")
                    };
                    self.set_status(StatusKind::Ok, &message);
                }
            }
            StarFolderEdit::Rename(old) => {
                let Some(index) = self
                    .star_folders
                    .iter()
                    .position(|folder| folder.name.eq_ignore_ascii_case(&old))
                else {
                    self.star_folder_editing = None;
                    self.star_folder_error = Some("要改名的收藏夹不见啦喵~".to_string());
                    return;
                };
                if self
                    .star_folders
                    .iter()
                    .enumerate()
                    .any(|(other, folder)| {
                        other != index && folder.name.eq_ignore_ascii_case(&name)
                    })
                {
                    self.star_folder_error = Some(format!("已经有叫「{name}」的收藏夹啦喵~"));
                    return;
                }
                self.star_folders[index].name = name.clone();
                if matches!(&self.star_folder_filter, StarFolderFilter::Folder(current) if current.eq_ignore_ascii_case(&old))
                {
                    self.star_folder_filter = StarFolderFilter::Folder(name.clone());
                }
                self.star_folder_editing = None;
                self.star_folder_input = TextInput::new("");
                self.star_folder_error = None;
                if self.persist_star_folders() {
                    self.set_status(
                        StatusKind::Ok,
                        &format!("收藏夹改名叫「{name}」啦喵~"),
                    );
                }
            }
            StarFolderEdit::AddRepo(_) => {}
        }
    }

    pub fn toggle_star_folder_target(&mut self) {
        let index = self.star_folders_selected;
        if index < 2 {
            self.star_folder_error =
                Some("先挑一个收藏夹，再按空格把仓库放进去喵~".to_string());
            return;
        }
        let Some(target) = self.star_folder_target.clone() else {
            self.star_folder_error =
                Some("先在仓库页或收藏页挑一个仓库，人家才知道放哪个喵~".to_string());
            return;
        };
        let Some(folder_name) = self
            .star_folders
            .get(index - 2)
            .map(|folder| folder.name.clone())
        else {
            self.star_folder_error = Some("这个收藏夹不见啦喵~".to_string());
            return;
        };
        let starred = self.is_repo_starred(&target);
        let added = if let Some(folder) = self.star_folders.get_mut(index - 2) {
            if let Some(position) = folder
                .repos
                .iter()
                .position(|repo| repo.eq_ignore_ascii_case(&target))
            {
                folder.repos.remove(position);
                false
            } else {
                folder.repos.push(target.clone());
                true
            }
        } else {
            return;
        };
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
        if self.persist_star_folders() {
            self.clamp_selection();
            self.schedule_selected_detail();
            let message = if added {
                if starred {
                    format!("把 {target} 放进「{folder_name}」啦喵~")
                } else {
                    format!("把未收藏的 {target} 记进「{folder_name}」啦喵~")
                }
            } else {
                format!("把 {target} 从「{folder_name}」拿出来啦喵~")
            };
            self.set_status(StatusKind::Ok, &message);
        }
    }

    pub fn apply_star_folder_selection(&mut self) {
        let index = self.star_folders_selected;
        let filter = match index {
            0 => StarFolderFilter::All,
            1 => StarFolderFilter::Uncategorized,
            _ => match self.star_folders.get(index - 2) {
                Some(folder) => StarFolderFilter::Folder(folder.name.clone()),
                None => StarFolderFilter::All,
            },
        };
        self.close_star_folders();
        self.set_star_folder_filter(filter);
    }

    fn persist_star_folders(&mut self) -> bool {
        let file = StarFoldersFile {
            folders: self.star_folders.clone(),
            ..Default::default()
        };
        match file.save(&self.paths) {
            Ok(()) => true,
            Err(error) => {
                let message = format!("收藏夹没保存进去喵~：{error}");
                self.star_folder_error = Some(message.clone());
                self.set_status(StatusKind::Error, &message);
                false
            }
        }
    }

    /// 从磁盘重新读收藏夹文件，方便主人直接改文件再按 r 回来喵~
    pub fn reload_star_folders(&mut self) {
        let file = StarFoldersFile::load(&self.paths);
        self.star_folders = file.folders;
        self.star_folder_editing = None;
        self.star_folder_input = TextInput::new("");
        self.star_folder_pending_delete = None;
        self.star_folder_error = None;
        self.star_folders_selected = self
            .star_folders_selected
            .min(self.star_folders_len().saturating_sub(1));
        self.clamp_selection();
        self.set_status(
            StatusKind::Ok,
            &format!("收藏夹文件重新读好啦，一共 {} 个收藏夹喵~", self.star_folders.len()),
        );
    }

    pub fn copy_star_folder_repo_list(&mut self) {
        let index = self.star_folders_selected;
        if index < 2 {
            self.set_status(
                StatusKind::Info,
                "先挑一个具体收藏夹，再把里面的仓库清单复制走喵~",
            );
            return;
        }
        let Some(folder) = self.star_folders.get(index - 2) else {
            self.set_status(StatusKind::Info, "这个收藏夹不见啦喵~");
            return;
        };
        if folder.repos.is_empty() {
            self.set_status(StatusKind::Info, "这个收藏夹还空空的喵~");
            return;
        }
        let text = folder.repos.join("\n");
        let label = format!("「{}」的仓库清单喵~", folder.name);
        self.copy_text(&text, &label);
    }

    pub fn copy_star_folders_path(&mut self) {
        let path = self.paths.star_folders_file().display().to_string();
        self.copy_text(&path, "收藏夹文件路径喵~");
    }

    pub fn open_star_folders_file(&mut self) {
        let path = self.paths.star_folders_file();
        if !path.exists() && !self.persist_star_folders() {
            return;
        }
        match open_external(&path.display().to_string()) {
            Ok(()) => self.set_status(
                StatusKind::Ok,
                &format!("已经把 {} 交给系统打开啦喵~", path.display()),
            ),
            Err(error) => self.set_status(StatusKind::Error, &error),
        }
    }

    pub fn handle_star_folders_key(&mut self, key: KeyEvent) {
        if self.star_folder_editing.is_some() {
            match key.code {
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.commit_star_folder_edit()
                }
                KeyCode::Esc => {
                    self.star_folder_editing = None;
                    self.star_folder_input = TextInput::new("");
                    self.star_folder_error = None;
                }
                KeyCode::Backspace => self.star_folder_input.backspace(),
                KeyCode::Delete => self.star_folder_input.delete(),
                KeyCode::Left => self.star_folder_input.left(),
                KeyCode::Right => self.star_folder_input.right(),
                KeyCode::Home => self.star_folder_input.home(),
                KeyCode::End => self.star_folder_input.end(),
                KeyCode::Char(ch) if !ch.is_control() => self.star_folder_input.insert(ch),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.close_star_folders(),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('r') => {
                self.reload_star_folders();
                self.fetch_starred_if_needed(true);
            }
            KeyCode::Char('y') => self.copy_star_folder_repo_list(),
            KeyCode::Char('Y') => self.copy_star_folders_path(),
            KeyCode::Char('o') => self.open_star_folders_file(),
            KeyCode::Up | KeyCode::Char('k') => self.move_star_folder_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_star_folder_selection(1),
            KeyCode::PageUp => self.move_star_folder_selection(-5),
            KeyCode::PageDown => self.move_star_folder_selection(5),
            KeyCode::Home | KeyCode::Char('g') => self.select_star_folder(0),
            KeyCode::End | KeyCode::Char('G') => {
                let last = self.star_folders_len().saturating_sub(1);
                self.select_star_folder(last);
            }
            KeyCode::Char('n') => self.start_new_star_folder(),
            KeyCode::Char('a') => self.start_add_star_folder_repo(),
            KeyCode::Char('e') => self.start_rename_star_folder(),
            KeyCode::Char('d') => self.delete_star_folder(),
            KeyCode::Char(' ') => self.toggle_star_folder_target(),
            KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                self.apply_star_folder_selection()
            }
            _ => {}
        }
    }

    pub fn search_depth_label(&self) -> String {
        let Some(query) = self.search_submitted.as_deref() else {
            return "人家还没开始找呢喵~".to_string();
        };
        if self.search_scope == SearchScope::Users {
            let total = self
                .search_user_total
                .map(format::human_count)
                .unwrap_or_else(|| "?".to_string());
            return format!("「{query}」一共找到 {total} 个用户呢喵~");
        }
        let total = self
            .search_total
            .map(format::human_count)
            .unwrap_or_else(|| "?".to_string());
        let language = self
            .language_filter
            .as_deref()
            .map(|language| format!(" · 只看 {language}"))
            .unwrap_or_default();
        format!("「{query}」一共找到 {total} 个{language}呢喵~")
    }

    pub fn auth_label(&self) -> String {
        if !self.client.token_present() {
            "未登录喵~".to_string()
        } else {
            self.login
                .clone()
                .or_else(|| Some("读取中喵~".to_string()))
                .unwrap_or_else(|| "已登录喵~".to_string())
        }
    }

    fn repos_stale(&self) -> bool {
        if self.repos.len() == 100 {
            return true;
        }
        self.fetched_repos_at
            .map(|at| now_epoch() - at > self.config.repos_ttl_secs as i64)
            .unwrap_or(true)
    }

    fn starred_stale(&self) -> bool {
        if self.starred.len() == 100 {
            return true;
        }
        self.fetched_starred_at
            .map(|at| now_epoch() - at > self.config.repos_ttl_secs as i64)
            .unwrap_or(true)
    }

    fn fetch_user(&mut self) {
        if self.user_loading || !self.client.token_present() {
            return;
        }
        self.user_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::User(client.user()));
        });
    }

    fn fetch_repos_if_needed(&mut self, force: bool) {
        if self.repos_loading {
            return;
        }
        let Some(login) = self.login.clone() else {
            self.fetch_user();
            return;
        };
        if !force && !self.repos_stale() {
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家读不到仓库列表哦喵~");
            return;
        }
        self.repos_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Repos {
                login,
                result: client.repositories(),
            });
        });
    }

    fn fetch_starred_if_needed(&mut self, force: bool) {
        if self.starred_loading {
            return;
        }
        let Some(login) = self.login.clone() else {
            self.fetch_user();
            return;
        };
        if !force && !self.starred_stale() {
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家读不到收藏哦喵~");
            return;
        }
        self.starred_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Starred {
                login,
                result: client.starred(),
            });
        });
    }

    fn fetch_trending(&mut self, force: bool) {
        if self.trending_loading {
            return;
        }
        let period = self.trending_period;
        let key = trending_key(period);
        let cached = self.cache.load::<SearchResponse>(&key);
        let fresh = cached
            .as_ref()
            .is_some_and(|cached| cached.is_fresh(self.config.search_ttl_secs));
        if let Some(cached) = &cached {
            self.trending = cached.data.items.clone();
            self.trending_total = Some(cached.data.total_count);
        }
        if force || cached.is_none() {
            self.trending.clear();
            self.trending_total = None;
        }
        self.clamp_selection();
        if fresh && !force {
            if self.page == Page::Trending {
                self.schedule_selected_detail();
                self.set_status(StatusKind::Info, "热门列表刚从缓存里拿出来啦喵~");
            }
            return;
        }
        self.trending_loading = true;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Trending {
                period,
                result: client.trending(period),
            });
        });
    }

    fn schedule_selected_detail(&mut self) {
        // Repo/Profile pages own their detail state; rescheduling would replace the
        // releases of the repo the user is currently viewing.
        if !should_schedule_selected_detail(self.page) {
            return;
        }
        let Some(repo) = self.selected_repo() else {
            if self.page != Page::Repo {
                self.detail = None;
                self.detail_for = None;
                self.detail_fetched_at = None;
                self.releases.clear();
                self.releases_fetched_at = None;
            }
            return;
        };
        let name = repo.display_full_name();
        if self.detail_for.as_deref() != Some(name.as_str()) {
            self.load_detail_cache(&repo);
            self.detail_scroll = 0;
            self.detail_scroll_max = 0;
        }
        self.pending_detail = Some(PendingDetail {
            repo,
            at: Instant::now(),
        });
    }

    fn load_detail_cache(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        self.detail_for = Some(name.clone());
        self.detail = None;
        self.detail_fetched_at = None;
        self.releases.clear();
        self.releases_fetched_at = None;
        if let Some(cached) = self.cache.load::<Repo>(&repo.cache_key()) {
            self.detail = Some(cached.data);
            self.detail_fetched_at = Some(cached.fetched_at);
        }
        if let Some(cached) = self.cache.load::<Vec<Release>>(&repo.releases_cache_key()) {
            self.releases = cached.data;
            self.releases_fetched_at = Some(cached.fetched_at);
            self.releases_page = (self.releases.len() / 10).max(1) as u32;
            self.releases_has_more = self.releases.len() >= 10;
        }
    }

    fn fetch_detail_if_needed(&mut self, repo: Repo, force: bool) {
        let name = repo.display_full_name();
        if self.detail_for.as_deref() != Some(name.as_str()) {
            self.load_detail_cache(&repo);
        }
        let detail_fresh = self
            .detail_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        let releases_fresh = self
            .releases_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if force || !detail_fresh {
            self.fetch_detail(&repo);
        }
        if force || !releases_fresh {
            self.fetch_releases(&repo);
        }
    }

    fn fetch_detail(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        if self.detail_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        self.detail_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Detail {
                name: name.clone(),
                result: client.repository(&name, private),
            });
        });
    }

    fn fetch_releases(&mut self, repo: &Repo) {
        self.request_releases_page(repo, 1);
    }

    fn request_releases_page(&mut self, repo: &Repo, page: u32) {
        let name = repo.display_full_name();
        if self.releases_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        self.releases_loading = Some(name.clone());
        self.releases_loading_page = page;
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Releases {
                name: name.clone(),
                page,
                result: client.releases_page(&name, private, page, 10),
            });
        });
    }

    /// 发行版列表滚到底了就悄悄再接 10 个喵~
    pub fn maybe_load_more_releases(&mut self) {
        if self.releases_loading.is_some() || !self.releases_has_more || self.releases.is_empty() {
            return;
        }
        let Some(repo) = self.page_repo.clone().or_else(|| self.selected_repo()) else {
            return;
        };
        let name = repo.display_full_name();
        if !self.matches_current_repo(&name) {
            return;
        }
        let page = self.releases_page.max(1) + 1;
        self.request_releases_page(&repo, page);
    }

    pub fn open_forks(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(
                StatusKind::Info,
                "先挑一个仓库嘛，人家才知道看谁的 Fork 喵~",
            );
            return;
        };
        let name = repo.display_full_name();
        let changed = self
            .forks_repo
            .as_ref()
            .map(|current| current.display_full_name() != name)
            .unwrap_or(true);
        if changed {
            self.forks.clear();
            self.forks_page = 0;
            self.forks_has_more = true;
            self.forks_error = None;
            self.forks_selected = 0;
            self.forks_fetched_at = None;
        }
        self.forks_repo = Some(repo.clone());
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Forks;
        self.fetch_forks(false);
    }

    fn fetch_forks(&mut self, force: bool) {
        self.request_forks_page(1, force, false);
    }

    pub fn refresh_forks(&mut self) {
        self.request_forks_page(1, true, true);
    }

    fn load_more_forks(&mut self) {
        if self.forks_loading.is_some() || !self.forks_has_more || self.forks.is_empty() {
            return;
        }
        self.request_forks_page(self.forks_page + 1, true, false);
    }

    fn request_forks_page(&mut self, page: u32, force: bool, reset: bool) {
        let Some(repo) = self.forks_repo.clone() else {
            return;
        };
        if self.forks_loading.is_some() {
            return;
        }
        if page == 1 && !force && !self.forks.is_empty() {
            let fresh = self
                .forks_fetched_at
                .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
                .unwrap_or(false);
            if fresh {
                return;
            }
        }
        if reset {
            self.forks.clear();
            self.forks_selected = 0;
            self.forks_page = 0;
            self.forks_has_more = true;
            self.forks_error = None;
            self.forks_fetched_at = None;
        }
        let name = repo.display_full_name();
        self.forks_loading = Some((name.clone(), page));
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.forks(&name, page, "newest", private);
            let _ = tx.send(Msg::Forks { name, page, result });
        });
    }

    pub fn forks_repo_label(&self) -> String {
        self.forks_repo
            .as_ref()
            .map(|repo| repo.display_full_name())
            .unwrap_or_else(|| "还没有选仓库".to_string())
    }

    pub fn selected_fork(&self) -> Option<Repo> {
        self.forks.get(self.forks_selected).cloned()
    }

    pub fn select_fork(&mut self, index: usize) {
        if !self.forks.is_empty() {
            self.forks_selected = index.min(self.forks.len() - 1);
        }
        self.maybe_load_more_forks();
    }

    pub fn move_forks_selection(&mut self, delta: i32) {
        if self.forks.is_empty() {
            return;
        }
        self.forks_selected =
            (self.forks_selected as i32 + delta).clamp(0, self.forks.len() as i32 - 1) as usize;
        self.maybe_load_more_forks();
    }

    fn clamp_forks_selection(&mut self) {
        self.forks_selected = self.forks_selected.min(self.forks.len().saturating_sub(1));
    }

    /// 快滑到列表底部时，悄悄把下面 50 个接上来喵~
    fn maybe_load_more_forks(&mut self) {
        if self.forks.is_empty() || self.forks_loading.is_some() || !self.forks_has_more {
            return;
        }
        let viewport = self.forks_viewport.max(1);
        let threshold = self.forks.len().saturating_sub(viewport / 2 + 1);
        if self.forks_selected >= threshold {
            self.load_more_forks();
        }
    }

    pub fn open_selected_fork(&mut self) {
        let Some(fork) = self.selected_fork() else {
            self.set_status(StatusKind::Info, "先挑一个 Fork 嘛喵~");
            return;
        };
        self.open_repo(fork);
    }

    pub fn open_fork_browser(&mut self) {
        let Some(fork) = self.selected_fork() else {
            self.set_status(StatusKind::Info, "先挑一个 Fork 嘛喵~");
            return;
        };
        let url = if !fork.html_url.is_empty() {
            fork.html_url.clone()
        } else {
            format!("https://github.com/{}", fork.display_full_name())
        };
        self.open_url(&url);
    }

    pub fn copy_fork_clone(&mut self) {
        let Some(fork) = self.selected_fork() else {
            self.set_status(StatusKind::Info, "先挑一个 Fork 嘛喵~");
            return;
        };
        let url = if !fork.ssh_url.is_empty() {
            fork.ssh_url.clone()
        } else if !fork.clone_url.is_empty() {
            fork.clone_url.clone()
        } else {
            fork.html_url.clone()
        };
        self.copy_text(&url, "Fork 的克隆地址喵~");
    }

    pub fn open_tags(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道看哪个标签喵~");
            return;
        };
        let name = repo.display_full_name();
        let changed = self
            .tag_repo
            .as_ref()
            .map(|current| current.display_full_name() != name)
            .unwrap_or(true);
        if changed {
            self.tags.clear();
            self.tags_fetched_at = None;
            self.tag_selected = 0;
            self.tag_scroll = 0;
        }
        self.tag_repo = Some(repo.clone());
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Tags;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.issue_filter_focus = false;
        self.load_tags_cache();
        self.fetch_tags(false);
    }

    fn load_tags_cache(&mut self) {
        let Some(repo) = self.tag_repo.clone() else {
            return;
        };
        match self.cache.load::<Vec<Tag>>(&repo.tags_cache_key()) {
            Some(cached) => {
                self.tags = cached.data;
                self.tags_fetched_at = Some(cached.fetched_at);
            }
            None => {
                self.tags.clear();
                self.tags_fetched_at = None;
            }
        }
        self.clamp_tag_selection();
    }

    fn fetch_tags(&mut self, force: bool) {
        let Some(repo) = self.tag_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        if self.tags_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        let fresh = self
            .tags_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.tags_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Tags {
                name: name.clone(),
                result: client.tags(&name, repo.private),
            });
        });
    }

    pub fn tag_repo_label(&self) -> String {
        self.tag_repo
            .as_ref()
            .map(|repo| repo.display_full_name())
            .unwrap_or_else(|| "还没有选仓库".to_string())
    }

    pub fn selected_tag(&self) -> Option<Tag> {
        self.tags.get(self.tag_selected).cloned()
    }

    pub fn select_tag(&mut self, index: usize) {
        if !self.tags.is_empty() {
            self.tag_selected = index.min(self.tags.len() - 1);
        }
    }

    pub fn move_tag_selection(&mut self, delta: i32) {
        if self.tags.is_empty() {
            return;
        }
        self.tag_selected =
            (self.tag_selected as i32 + delta).clamp(0, self.tags.len() as i32 - 1) as usize;
    }

    fn clamp_tag_selection(&mut self) {
        self.tag_selected = self.tag_selected.min(self.tags.len().saturating_sub(1));
    }

    pub fn open_selected_tag_page(&mut self) {
        let Some(tag) = self.selected_tag() else {
            self.set_status(StatusKind::Info, "先挑一个标签嘛喵~");
            return;
        };
        let Some(repo) = self.tag_repo.clone() else {
            return;
        };
        let base = if repo.html_url.trim().is_empty() {
            format!("https://github.com/{}", repo.display_full_name())
        } else {
            repo.html_url.clone()
        };
        let url = format!("{}/tree/{}", base.trim_end_matches('/'), tag.name);
        self.open_url(&url);
    }

    pub fn copy_selected_tag_name(&mut self) {
        let Some(tag) = self.selected_tag() else {
            self.set_status(StatusKind::Info, "先挑一个标签嘛喵~");
            return;
        };
        self.copy_text(&tag.name, "标签名喵~");
    }

    pub fn download_selected_tag_archive(&mut self, zip: bool) {
        let Some(tag) = self.selected_tag() else {
            self.set_status(StatusKind::Info, "先挑一个标签嘛喵~");
            return;
        };
        let Some(repo) = self.tag_repo.clone() else {
            return;
        };
        let url = if zip {
            tag.zipball_url.clone()
        } else {
            tag.tarball_url.clone()
        };
        if url.trim().is_empty() {
            self.set_status(StatusKind::Error, "这个标签没有源码包地址喵~");
            return;
        }
        let filename = format!(
            "{}-{}.{}",
            repo.name,
            tag.name,
            if zip { "zip" } else { "tar.gz" }
        );
        self.start_download(
            format!("标签 {} 的源码包喵~", format::clean_text(&tag.name)),
            url,
            repo.private,
            None,
            filename,
            repo.display_full_name(),
        );
    }

    fn schedule_repo_extras(&mut self, repo: &Repo, force: bool) {
        let name = repo.display_full_name();
        let branch = self.branch_for(repo);
        if self.config.show_file_tree {
            if self.tree_for.as_deref() != Some(name.as_str()) || self.tree_branch != branch {
                self.load_tree_cache(repo);
            }
            let fresh = self
                .tree_fetched_at
                .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
                .unwrap_or(false);
            if force || !fresh {
                self.fetch_tree(repo, self.tree_dir.clone());
            }
        }
        if self.config.show_readme {
            if self.readme_for.as_deref() != Some(name.as_str()) || self.readme_branch != branch {
                self.load_readme_cache(repo);
            }
            let fresh = self
                .readme_fetched_at
                .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
                .unwrap_or(false);
            if force || !fresh {
                self.fetch_readme(repo);
            }
        }
        if !self.config.show_file_tree && self.repo_pane == RepoPane::Tree {
            self.repo_pane = RepoPane::Releases;
        }
        if !self.config.show_readme && self.repo_pane == RepoPane::Readme {
            self.repo_pane = RepoPane::Releases;
        }
    }

    pub fn branch_for(&self, repo: &Repo) -> String {
        if self.tree_branch.trim().is_empty() {
            repo.default_branch.clone()
        } else {
            self.tree_branch.clone()
        }
    }

    /// 分支弹窗里的“当前分支”：比较页取正在挑的一边，其他页面取上下文仓库喵~
    pub fn context_branch(&self) -> String {
        if let Some(side) = self.branch_pick_side {
            return match side {
                CompareSide::Base => self.compare_base.clone(),
                CompareSide::Head => self.compare_head.clone(),
            };
        }
        self.context_repo()
            .map(|repo| self.branch_for(&repo))
            .unwrap_or_default()
    }

    fn load_tree_cache(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        let branch = self.branch_for(repo);
        self.tree = None;
        self.tree_fetched_at = None;
        self.tree_for = Some(name.clone());
        self.tree_branch = branch.clone();
        self.tree_loading = None;
        self.tree_dirs.clear();
        self.tree_dirs_fetched_at.clear();
        self.tree_dir.clear();
        self.tree_selected = 0;
        self.tree_scroll = 0;
        self.tree_scroll_max = 0;
        self.tree_search_entries.clear();
        self.tree_search_filtered.clear();
        self.tree_search_for = None;
        self.tree_search_loading = None;
        self.tree_search_fetched_at = None;
        self.tree_search_error = None;
        self.tree_search = TextInput::new("");
        self.tree_search_focus = false;
        self.tree_search_selected = 0;
        self.tree_search_viewport = 0;
        if let Some(cached) = self
            .cache
            .load::<TreeResponse>(&tree_dir_cache_key(&name, &branch, ""))
        {
            self.tree_dirs
                .insert(String::new(), cached.data.tree.clone());
            self.tree_dirs_fetched_at
                .insert(String::new(), cached.fetched_at);
            self.tree = Some(cached.data);
            self.tree_fetched_at = Some(cached.fetched_at);
        }
    }

    fn load_readme_cache(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        let branch = self.branch_for(repo);
        self.readme = None;
        self.readme_fetched_at = None;
        self.readme_for = Some(name.clone());
        self.readme_branch = branch.clone();
        self.readme_scroll = 0;
        self.readme_scroll_max = 0;
        if let Some(cached) = self
            .cache
            .load::<ReadmeContent>(&readme_cache_key(&name, &branch))
        {
            self.readme = Some(cached.data);
            self.readme_fetched_at = Some(cached.fetched_at);
        }
    }

    /// 文件树搜索框：在整棵仓库树里找文件名喵~
    pub fn focus_tree_search(&mut self) {
        if self.page != Page::Repo || (self.repo_pane != RepoPane::Tree && !self.tree_fullscreen) {
            self.set_status(StatusKind::Info, "先在文件树面板里按 / 喵~");
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.tree_search_focus = true;
        self.tree_search_error = None;
        self.ensure_tree_search();
    }

    /// 递归文件树按需拉取，带缓存，不用每次搜索都问 GitHub 喵~
    pub fn ensure_tree_search(&mut self) {
        let Some(repo) = self.context_repo() else {
            return;
        };
        let name = repo.display_full_name();
        let branch = self.branch_for(&repo);
        let scope = (name.clone(), branch.clone());
        if self.tree_search_for.as_ref() != Some(&scope) {
            self.tree_search_for = Some(scope.clone());
            if self.tree_search_loading.as_ref() != Some(&scope) {
                self.tree_search_loading = None;
            }
            self.tree_search_entries.clear();
            self.tree_search_filtered.clear();
            self.tree_search_fetched_at = None;
            self.tree_search_error = None;
            self.tree_search_selected = 0;
            self.tree_search_viewport = 0;
            if let Some(cached) =
                self.cache
                    .load::<TreeResponse>(&tree_recursive_cache_key(&name, &branch))
            {
                self.tree_search_entries = cached.data.tree;
                self.tree_search_fetched_at = Some(cached.fetched_at);
                self.refresh_tree_search_filter();
            }
        }
        let fresh = self
            .tree_search_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if fresh
            || self.tree_search_error.is_some()
            || self.tree_search_loading.as_ref() == Some(&scope)
        {
            return;
        }
        self.fetch_tree_search(repo);
    }

    /// 手动刷新搜索用的整棵文件树（失败后也靠它重试）喵~
    pub fn refresh_tree_search(&mut self) {
        self.tree_search_error = None;
        self.tree_search_fetched_at = None;
        self.ensure_tree_search();
    }

    fn fetch_tree_search(&mut self, repo: Repo) {
        let name = repo.display_full_name();
        let branch = self.branch_for(&repo);
        let key = (name.clone(), branch.clone());
        if self.tree_search_loading.as_ref() == Some(&key) {
            return;
        }
        self.tree_search_error = None;
        self.tree_search_loading = Some(key);
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.repo_tree(&name, &branch, private);
            let _ = tx.send(Msg::TreeSearch {
                name,
                branch,
                result,
            });
        });
    }

    pub fn tree_search_indices(&self) -> Vec<usize> {
        self.tree_search_filtered.clone()
    }

    /// 关键词或整棵树变化时才重新过滤，画帧的时候直接用缓存喵~
    pub fn refresh_tree_search_filter(&mut self) {
        let query = self.tree_search.value.trim().to_lowercase();
        self.tree_search_filtered.clear();
        if query.is_empty() {
            return;
        }
        for (index, entry) in self.tree_search_entries.iter().enumerate() {
            if entry.kind != "commit" && entry.path.to_lowercase().contains(&query) {
                self.tree_search_filtered.push(index);
            }
        }
    }

    /// 关键词变了以后，选中项要落到第一个命中上，Enter 才不会开错文件喵~
    pub fn reset_tree_search_selection(&mut self) {
        self.tree_search_selected = self.tree_search_indices().first().copied().unwrap_or(0);
    }

    pub fn select_tree_search(&mut self, index: usize) {
        let indices = self.tree_search_indices();
        if indices.is_empty() {
            return;
        }
        self.tree_search_selected = if indices.contains(&index) {
            index
        } else {
            indices[0]
        };
    }

    pub fn move_tree_search_selection(&mut self, delta: i32) {
        let indices = self.tree_search_indices();
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|index| *index == self.tree_search_selected)
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, indices.len() as i32 - 1) as usize;
        self.tree_search_selected = indices[next];
    }

    pub fn open_selected_tree_search(&mut self) {
        let Some(entry) = self
            .tree_search_entries
            .get(self.tree_search_selected)
            .cloned()
        else {
            self.set_status(StatusKind::Info, "先挑一个搜索结果嘛喵~");
            return;
        };
        self.tree_search_focus = false;
        self.clear_tree_search();
        self.open_tree_path(&entry.path, entry.kind == "tree");
    }

    pub fn open_tree_search_entry(&mut self, index: usize) {
        let Some(entry) = self.tree_search_entries.get(index).cloned() else {
            return;
        };
        self.tree_search_selected = index;
        self.tree_search_focus = false;
        self.clear_tree_search();
        self.open_tree_path(&entry.path, entry.kind == "tree");
    }

    pub fn clear_tree_search(&mut self) {
        self.tree_search = TextInput::new("");
        self.tree_search_filtered.clear();
        self.tree_search_selected = 0;
        self.tree_search_focus = false;
        self.tree_search_error = None;
        self.tree_search_viewport = 0;
    }

    fn fetch_tree(&mut self, repo: &Repo, dir: String) {
        let name = repo.display_full_name();
        let key = (name.clone(), dir.clone());
        if self.tree_loading.as_ref() == Some(&key) {
            return;
        }
        self.tree_loading = Some(key);
        let tx = self.tx.clone();
        let client = self.client.clone();
        let branch = self.branch_for(repo);
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.directory(&name, &branch, &dir, private);
            let _ = tx.send(Msg::Tree {
                name,
                branch,
                dir,
                result,
            });
        });
    }

    fn fetch_readme(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        if self.readme_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        self.readme_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        let branch = self.branch_for(repo);
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.readme(&name, &branch, private);
            let _ = tx.send(Msg::Readme {
                name,
                branch,
                result,
            });
        });
    }

    fn load_branches_cache(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        self.branches.clear();
        self.branches_fetched_at = None;
        self.branch_selected = 0;
        self.branch_offset = 0;
        if let Some(cached) = self.cache.load::<Vec<Branch>>(&branches_cache_key(&name)) {
            self.branches = cached.data;
            self.branches_fetched_at = Some(cached.fetched_at);
        }
        self.clamp_branch_selection();
    }

    fn fetch_branches(&mut self, force: bool) {
        let Some(repo) = self.context_repo() else {
            return;
        };
        let name = repo.display_full_name();
        if self.branches_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        let fresh = self
            .branches_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.branches_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.branches(&name, private);
            let _ = tx.send(Msg::Branches { name, result });
        });
    }

    pub fn open_branches(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        let current = self.branch_for(&repo);
        self.branch_filter = TextInput::new("");
        self.branch_filter_focus = false;
        let name = repo.display_full_name();
        let changed = self
            .branch_repo
            .as_ref()
            .map(|cur| cur.display_full_name() != name)
            .unwrap_or(true);
        if changed || self.branches_fetched_at.is_none() {
            self.load_branches_cache(&repo);
        }
        self.branch_repo = Some(repo.clone());
        if self.page != Page::Branches {
            self.branch_return = self.page;
        }
        self.locate_branch(&current);
        self.page = Page::Branches;
        self.fetch_branches(false);
    }

    /// 把选中项挪到 `name` 所在的位置，找不到就回到第一行喵~
    fn locate_branch(&mut self, name: &str) {
        let indices = self.branch_indices();
        let position = indices
            .iter()
            .position(|index| self.branches[*index].name == name)
            .unwrap_or(0);
        self.branch_selected = position;
        let viewport = self.branch_viewport.max(1);
        self.branch_offset = position.saturating_sub(viewport - 1);
    }

    /// 分支弹窗里过滤后的真实下标喵~
    pub fn branch_indices(&self) -> Vec<usize> {
        let query = self.branch_filter.value.trim().to_lowercase();
        self.branches
            .iter()
            .enumerate()
            .filter(|(_, branch)| query.is_empty() || branch.name.to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_branch(&self) -> Option<Branch> {
        self.branch_indices()
            .get(self.branch_selected)
            .and_then(|index| self.branches.get(*index))
            .cloned()
    }

    pub fn branch_repo_label(&self) -> String {
        self.context_repo()
            .map(|repo| repo.display_full_name())
            .unwrap_or_else(|| "还没有选仓库".to_string())
    }

    /// 把选中的分支在浏览器里打开喵~
    pub fn open_selected_branch_page(&mut self) {
        let Some(branch) = self.selected_branch() else {
            self.set_status(StatusKind::Info, "先挑一个分支嘛喵~");
            return;
        };
        let Some(repo) = self.context_repo() else {
            return;
        };
        let base = if repo.html_url.is_empty() {
            format!("https://github.com/{}", repo.display_full_name())
        } else {
            repo.html_url.trim_end_matches('/').to_string()
        };
        let url = format!("{base}/tree/{}", branch.name);
        self.open_url(&url);
    }

    pub fn copy_branch_name(&mut self) {
        let Some(branch) = self.selected_branch() else {
            self.set_status(StatusKind::Info, "筛选后没有可复制的分支喵~");
            return;
        };
        self.copy_text(&branch.name, "分支名喵~");
    }

    /// 关掉分支页，回到打开它的地方（对比页挑分支就回对比页）喵~
    pub fn close_branches_page(&mut self) {
        let target = if self.branch_pick_side.is_some() {
            Page::Compare
        } else {
            match self.branch_return {
                Page::Branches => self.return_page,
                page => page,
            }
        };
        self.branch_pick_side = None;
        self.branch_filter = TextInput::new("");
        self.branch_filter_focus = false;
        self.page = target;
        if let Some(index) = target.nav_index() {
            self.nav_offset = index;
        }
    }

    pub fn move_branch_selection(&mut self, delta: i32) {
        let len = self.branch_indices().len();
        if len == 0 {
            return;
        }
        let next = (self.branch_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
        self.branch_selected = next;
        let viewport = self.branch_viewport.max(1);
        if next < self.branch_offset {
            self.branch_offset = next;
        } else if next >= self.branch_offset + viewport {
            self.branch_offset = next + 1 - viewport;
        }
    }

    /// 弹窗和详情面板都走这里：对比页选边分支，其它情况直接切分支喵~
    pub fn choose_branch(&mut self, branch: String) {
        if let Some(side) = self.branch_pick_side {
            self.set_compare_branch(side, branch);
        } else {
            self.select_branch(branch);
        }
    }

    pub fn select_branch(&mut self, branch: String) {
        let Some(repo) = self.context_repo() else {
            return;
        };
        if branch.is_empty() {
            return;
        }
        self.close_branches_page();
        if branch == self.branch_for(&repo) {
            return;
        }
        self.tree_branch = branch.clone();
        self.readme_branch = branch.clone();
        self.commit_branch = branch.clone();
        self.tree = None;
        self.tree_for = None;
        self.tree_fetched_at = None;
        self.tree_loading = None;
        self.tree_dirs.clear();
        self.tree_dirs_fetched_at.clear();
        self.tree_dir.clear();
        self.tree_selected = 0;
        self.tree_scroll = 0;
        self.tree_search_entries.clear();
        self.tree_search_filtered.clear();
        self.tree_search_for = None;
        self.tree_search_loading = None;
        self.tree_search_fetched_at = None;
        self.tree_search_error = None;
        self.tree_search = TextInput::new("");
        self.tree_search_focus = false;
        self.tree_search_selected = 0;
        self.tree_search_viewport = 0;
        self.readme = None;
        self.readme_for = None;
        self.readme_fetched_at = None;
        self.readme_loading = None;
        self.commits.clear();
        self.commits_page = 0;
        self.commits_has_more = true;
        self.commits_fetched_at = None;
        self.commits_loading = None;
        self.commit_selected = 0;
        self.commit_detail = None;
        self.commit_detail_for = None;
        self.commit_detail_loading = None;
        self.pending_commit_detail = None;
        self.commit_scroll = 0;
        self.commit_scroll_max = 0;
        self.commit_file = None;
        self.commit_file_from_detail = false;
        self.commit_file_scroll = 0;
        self.commit_file_scroll_max = 0;
        self.commit_detail_focus_files = false;
        self.tree_scroll = 0;
        self.readme_scroll = 0;
        self.set_status(StatusKind::Ok, &format!("切到 {branch} 分支啦喵~"));
        self.schedule_repo_extras(&repo, true);
        if matches!(
            self.page,
            Page::Commits | Page::CommitDetail | Page::CommitFile
        ) {
            self.fetch_commits(true);
        }
    }

    pub fn copy_commit_sha(&mut self) {
        let Some(commit) = self.selected_commit() else {
            self.set_status(StatusKind::Info, "先挑一个提交嘛喵~");
            return;
        };
        self.copy_text(&commit.sha, "提交哈希喵~");
    }

    pub fn open_commits(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        let name = repo.display_full_name();
        let branch = self.branch_for(&repo);
        let repo_changed = self
            .commit_repo
            .as_ref()
            .map(Repo::display_full_name)
            .as_deref()
            != Some(name.as_str());
        if repo_changed || self.commit_branch != branch {
            self.commits.clear();
            self.commits_page = 0;
            self.commits_has_more = true;
            self.commits_fetched_at = None;
            self.commits_loading = None;
            self.commit_selected = 0;
            self.commit_scroll = 0;
            self.commit_scroll_max = 0;
            self.commit_statuses.clear();
            self.commit_tags.clear();
            self.commit_tags_loading = None;
            self.commit_tags_fetched_at = None;
            self.commit_detail = None;
            self.commit_detail_for = None;
            self.commit_detail_loading = None;
            self.pending_commit_detail = None;
            self.commit_file = None;
            self.commit_file_from_detail = false;
            self.commit_file_scroll = 0;
            self.commit_file_scroll_max = 0;
            self.commit_detail_focus_files = false;
            if repo_changed {
                self.commit_filter = TextInput::new("");
                self.commit_filter_focus = false;
            }
            self.commit_repo = Some(repo);
            self.commit_branch = branch.clone();
            if let Some(cached) = self
                .cache
                .load::<Vec<Commit>>(&commits_cache_key(&name, &branch))
            {
                self.commits = cached.data;
                sort_commits_by_date(&mut self.commits);
                self.commits_fetched_at = Some(cached.fetched_at);
                self.sync_commit_paging_from_list();
            }
        }
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Commits;
        self.clamp_commit_selection();
        self.ensure_commit_tags();
        self.schedule_commit_detail(false);
        self.fetch_commits(false);
    }

    /// 提交页也想知道哪些提交被打了标签喵~
    fn ensure_commit_tags(&mut self) {
        let Some(repo) = self.commit_repo.clone() else {
            return;
        };
        if self.commit_tags_fetched_at.is_none() {
            if let Some(cached) = self.cache.load::<Vec<Tag>>(&repo.tags_cache_key()) {
                self.commit_tags = build_tag_map(&cached.data);
                self.commit_tags_fetched_at = Some(cached.fetched_at);
            }
        }
        self.fetch_commit_tags(false);
    }

    pub fn refresh_commit_tags(&mut self) {
        self.fetch_commit_tags(true);
    }

    fn fetch_commit_tags(&mut self, force: bool) {
        let Some(repo) = self.commit_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        if self.commit_tags_loading.as_deref() == Some(name.as_str()) {
            return;
        }
        let fresh = self
            .commit_tags_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh {
            return;
        }
        self.commit_tags_loading = Some(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::CommitTags {
                name: name.clone(),
                result: client.tags(&name, repo.private),
            });
        });
    }

    /// 某个提交身上的标签，没标签就空着喵~
    pub fn commit_tags_for(&self, sha: &str) -> &[String] {
        self.commit_tags.get(sha).map(Vec::as_slice).unwrap_or(&[])
    }

    fn fetch_commits(&mut self, force: bool) {
        self.request_commits_page(1, force, false);
    }

    pub fn refresh_commits(&mut self) {
        self.request_commits_page(1, true, true);
    }

    fn load_more_commits(&mut self) {
        if self.commits_loading.is_some() || !self.commits_has_more || self.commits.is_empty() {
            return;
        }
        self.request_commits_page(self.commits_page + 1, true, false);
    }

    /// 从缓存里的条数推算现在到了第几页、还有没有下一页喵~
    fn sync_commit_paging_from_list(&mut self) {
        let page_size = self.config.commit_limit.clamp(10, 100);
        let len = self.commits.len();
        if len == 0 {
            self.commits_page = 0;
            self.commits_has_more = true;
        } else {
            self.commits_page = (len / page_size).max(1) as u32;
            self.commits_has_more = len.is_multiple_of(page_size);
        }
    }

    fn request_commits_page(&mut self, page: u32, force: bool, reset: bool) {
        let Some(repo) = self.commit_repo.clone() else {
            return;
        };
        let name = repo.display_full_name();
        let branch = self.commit_branch.clone();
        // 手动刷新第一页可以顶掉正在加载的下一页，旧响应会被 loading 标记挡掉喵~
        // 已经在加载第一页时就不重复发，免得两次同页响应互相抢喵~
        let can_supersede = page == 1
            && reset
            && self.commits_loading.as_ref().map_or(true, |(loading_name, loading_branch, loading_page)| {
                loading_name != &name || loading_branch != &branch || *loading_page > 1
            });
        if self.commits_loading.is_some() && !can_supersede {
            return;
        }
        if page == 1 && !force && !self.commits.is_empty() {
            let fresh = self
                .commits_fetched_at
                .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
                .unwrap_or(false);
            if fresh {
                self.fetch_commit_statuses();
                return;
            }
        }
        if reset {
            self.commits_page = 0;
            self.commits_has_more = true;
            self.commits_fetched_at = None;
        }
        self.commits_loading = Some((name.clone(), branch.clone(), page));
        let tx = self.tx.clone();
        let client = self.client.clone();
        let limit = self.config.commit_limit.clamp(10, 100);
        let private = repo.private;
        std::thread::spawn(move || {
            let result = client.commits(&name, &branch, limit, page, private);
            let _ = tx.send(Msg::Commits {
                name,
                branch,
                page,
                result,
            });
        });
    }

    fn fetch_commit_statuses(&mut self) {
        if !self.client.token_present() {
            return;
        }
        let Some(repo) = self.commit_repo.clone() else {
            return;
        };
        let shas: Vec<String> = self
            .commits
            .iter()
            .map(|commit| commit.sha.clone())
            .filter(|sha| !sha.is_empty())
            .collect();
        if shas.is_empty() {
            return;
        }
        let name = repo.display_full_name();
        let branch = self.commit_branch.clone();
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            // 每次最多问 100 个，多了就一批一批来喵~
            let mut merged = HashMap::new();
            for chunk in shas.chunks(100) {
                match client.commit_statuses(&name, chunk) {
                    Ok(statuses) => merged.extend(statuses),
                    Err(error) => {
                        let _ = tx.send(Msg::CommitStatuses {
                            name,
                            branch,
                            result: Err(error),
                        });
                        return;
                    }
                }
            }
            let _ = tx.send(Msg::CommitStatuses {
                name,
                branch,
                result: Ok(merged),
            });
        });
    }

    fn clamp_branch_selection(&mut self) {
        let len = self.branch_indices().len();
        if len == 0 {
            self.branch_selected = 0;
            self.branch_offset = 0;
        } else {
            self.branch_selected = self.branch_selected.min(len - 1);
            let viewport = self.branch_viewport.max(1);
            self.branch_offset = self.branch_offset.min(len.saturating_sub(viewport));
        }
    }

    fn clamp_commit_selection(&mut self) {
        let len = self.commit_indices().len();
        if len == 0 {
            self.commit_selected = 0;
        } else {
            self.commit_selected = self.commit_selected.min(len - 1);
        }
    }

    pub fn commit_indices(&self) -> Vec<usize> {
        let query = self.commit_filter.value.trim().to_lowercase();
        self.commits
            .iter()
            .enumerate()
            .filter(|(_, commit)| {
                query.is_empty()
                    || commit.commit.message.to_lowercase().contains(&query)
                    || commit.author_name().to_lowercase().contains(&query)
                    || commit.sha.to_lowercase().contains(&query)
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_commit(&self) -> Option<Commit> {
        self.commit_indices()
            .get(self.commit_selected)
            .and_then(|index| self.commits.get(*index))
            .cloned()
    }

    pub fn move_commit_selection(&mut self, delta: i32) {
        let len = self.commit_indices().len();
        if len == 0 {
            return;
        }
        self.commit_selected =
            (self.commit_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
        self.commit_scroll = 0;
        self.commit_scroll_max = 0;
        self.schedule_commit_detail(false);
        self.maybe_load_more_commits();
    }

    /// 光标是不是已经滑到列表尾巴附近啦喵~
    fn commit_reached_bottom(&self) -> bool {
        if self.commits.is_empty() || !self.commits_has_more {
            return false;
        }
        let len = self.commit_indices().len();
        if len == 0 {
            return false;
        }
        let viewport = self.commits_viewport.max(1);
        let threshold = len.saturating_sub(viewport / 2 + 1);
        self.commit_selected >= threshold
    }

    /// 快滑到列表底部时，悄悄把下面 50 个接上来喵~
    fn maybe_load_more_commits(&mut self) {
        if self.commits_loading.is_some() || !self.commit_reached_bottom() {
            return;
        }
        self.load_more_commits();
    }

    pub fn select_commit(&mut self, index: usize) {
        let len = self.commit_indices().len();
        if len == 0 {
            return;
        }
        self.commit_selected = index.min(len - 1);
        self.commit_scroll = 0;
        self.commit_scroll_max = 0;
        self.schedule_commit_detail(false);
        self.maybe_load_more_commits();
    }

    pub fn scroll_commit_message(&mut self, delta: i32) {
        let max = self.commit_scroll_max as i32;
        self.commit_scroll = (self.commit_scroll as i32 + delta).clamp(0, max) as u16;
    }

    pub fn open_commit_file(&mut self, index: usize) {
        let available = self
            .commit_detail
            .as_ref()
            .is_some_and(|detail| index < detail.files.len());
        if !available {
            return;
        }
        self.commit_file_from_detail = self.page == Page::CommitDetail;
        self.commit_file = Some(index);
        self.commit_file_scroll = 0;
        self.commit_file_scroll_max = 0;
        self.overlay = None;
        self.page = Page::CommitFile;
    }

    /// 从文件差异页退回去：从详情来的回详情，从提交列表来的回提交列表喵~
    fn close_commit_file_page(&mut self) {
        if self.commit_file_from_detail {
            self.page = Page::CommitDetail;
            self.commit_file_from_detail = false;
        } else {
            self.page = Page::Commits;
            self.commit_file = None;
        }
        self.overlay = None;
    }

    fn selected_commit_detail(&self) -> Option<&CommitDetail> {
        let commit = self.selected_commit()?;
        self.commit_detail
            .as_ref()
            .filter(|detail| detail.sha == commit.sha || detail.sha.is_empty())
    }

    /// 提交详情从浮窗升级成整屏页面啦，说明和文件列表都有地方摆喵~
    pub fn open_commit_detail_view(&mut self) {
        if self.selected_commit().is_none() {
            self.set_status(StatusKind::Info, "先挑一个提交嘛喵~");
            return;
        }
        self.schedule_commit_detail(false);
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::CommitDetail;
        self.commit_scroll = 0;
        self.commit_scroll_max = 0;
        self.commit_detail_focus_files = false;
        self.commit_file_from_detail = false;
        let has_files = self
            .selected_commit_detail()
            .is_some_and(|detail| !detail.files.is_empty());
        self.commit_file = has_files.then_some(0);
    }

    /// 从提交详情页退回提交列表，选中的提交和文件都留着喵~
    fn close_commit_detail(&mut self) {
        self.page = Page::Commits;
        self.commit_file_from_detail = false;
        self.overlay = None;
    }

    pub fn move_commit_view_file(&mut self, delta: i32) {
        let Some(detail) = self.selected_commit_detail() else {
            return;
        };
        let len = detail.files.len();
        if len == 0 {
            return;
        }
        let current = self.commit_file.unwrap_or(0) as i32;
        self.commit_file = Some((current + delta).clamp(0, len as i32 - 1) as usize);
    }

    /// 文件差异页里直接换前一个 / 后一个文件，滚动位置也重新开始喵~
    pub fn switch_commit_file(&mut self, delta: i32) {
        self.move_commit_view_file(delta);
        self.commit_file_scroll = 0;
        self.commit_file_scroll_max = 0;
    }

    pub fn open_commit_view_file(&mut self) {
        let Some(index) = self.commit_file else {
            return;
        };
        self.open_commit_file(index);
    }

    pub fn commit_file_scroll_by(&mut self, delta: i32) {
        let max = self.commit_file_scroll_max as i32;
        self.commit_file_scroll = (self.commit_file_scroll as i32 + delta).clamp(0, max) as u16;
    }

    pub fn open_selected_commit(&mut self) {
        let Some(commit) = self.selected_commit() else {
            self.set_status(StatusKind::Info, "先挑一个提交嘛喵~");
            return;
        };
        self.open_url(&commit.html_url);
    }

    pub fn commit_repo_label(&self) -> String {
        self.commit_repo
            .as_ref()
            .map(|repo| format!("{} · {}", repo.display_full_name(), self.commit_branch))
            .unwrap_or_else(|| "还没有选仓库".to_string())
    }

    pub fn refresh_current(&mut self) {
        match self.page {
            Page::Repositories => self.fetch_repos_if_needed(true),
            Page::Starred | Page::StarFolders => self.fetch_starred_if_needed(true),
            Page::Search => {
                if self.search_submitted.is_some() {
                    self.perform_search(true);
                }
            }
            Page::Trending => self.fetch_trending(true),
            Page::Repo => {
                if let Some(repo) = self.page_repo.clone().or_else(|| self.selected_repo()) {
                    self.fetch_detail_if_needed(repo.clone(), true);
                    self.schedule_repo_extras(&repo, true);
                }
            }
            Page::Account => {
                self.fetch_user();
                self.fetch_rate_limit(true);
            }
            Page::Profile => {
                if let Some(login) = self.profile_login.clone() {
                    self.fetch_profile(login);
                }
            }
            Page::Actions => {
                self.fetch_action_runs(true);
                self.schedule_action_jobs(true);
            }
            Page::ActionRunDetail => self.refresh_action_run_detail(),
            Page::ActionJobLog => self.refresh_action_job_log(),
            Page::Issues => self.fetch_issues(true),
            Page::Commits => {
                self.refresh_commits();
                self.refresh_commit_tags();
                self.schedule_commit_detail(true);
            }
            Page::CommitDetail | Page::CommitFile => {
                self.refresh_commits();
                self.refresh_commit_tags();
                self.schedule_commit_detail(true);
            }
            Page::ReleaseDetail => {
                if let Some(repo) = self.page_repo.clone() {
                    self.schedule_repo_extras(&repo, true);
                }
            }
            Page::Tags => self.fetch_tags(true),
            Page::Branches => self.fetch_branches(true),
            Page::Forks => self.refresh_forks(),
            Page::UserStars => self.fetch_user_stars(true),
            Page::Stargazers => self.fetch_stargazers(true),
            Page::RepoStats => self.fetch_repo_languages(true),
            Page::Cache => self.refresh_cache_page(),
            Page::IssueDetail => self.refresh_issue_detail(),
            Page::Gists => self.fetch_gists(true),
            Page::Compare => self.fetch_compare(),
            Page::Files => self.refresh_file(),
            Page::Network => self.fetch_network(true),
            Page::LocalClones => self.refresh_local_clones(true),
            Page::Notifications => self.fetch_notifications(true),
            Page::Settings => self.refresh_cache_stats(),
            Page::Home => {
                self.fetch_repos_if_needed(true);
                self.fetch_starred_if_needed(true);
                self.fetch_notifications(true);
                self.sync_pins();
                self.refresh_cache_stats();
            }
            Page::Insights => {
                self.refresh_cache_stats();
                self.fetch_rate_limit(true);
            }
        }
    }

    pub fn navigate(&mut self, page: Page) {
        if self.overlay == Some(Overlay::Backlog) {
            self.overlay = None;
        }
        if self.settings_only && page != Page::Settings {
            return;
        }
        if page == Page::Gists {
            self.open_gists();
            return;
        }
        if page == Page::Compare {
            self.open_compare();
            return;
        }
        if page == Page::LocalClones {
            self.open_local_clones();
            return;
        }
        if page == Page::Repo || page == self.page {
            if page == Page::Search {
                self.search_focus = true;
            }
            return;
        }
        if self.editing_download_dir {
            self.commit_download_dir_edit();
        }
        if self.editing_clone_dir {
            self.commit_clone_dir_edit();
        }
        if self.editing_local_clone_dir {
            self.commit_local_clone_dir_edit();
        }
        if self.editing_proxy {
            self.commit_proxy_edit();
        }
        if self.page == Page::Settings && self.config_dirty {
            self.save_config(false);
        }
        self.page = page;
        self.return_page = page;
        if let Some(index) = page.nav_index() {
            self.nav_offset = index;
        }
        self.page_repo = None;
        self.issue_repo = None;
        self.search_focus = page == Page::Search;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.release_asset_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.list_offset = 0;
        self.pending_detail = None;
        if page == Page::Settings {
            self.refresh_cache_stats();
            self.editing_proxy = false;
            self.editing_download_dir = false;
        }
        if page == Page::Home {
            self.sync_pins();
            self.refresh_cache_stats();
        }
        if page == Page::Insights {
            self.refresh_cache_stats();
            self.fetch_rate_limit(false);
        }
        if matches!(page, Page::Repositories | Page::Starred) {
            self.schedule_selected_detail();
            self.follow_selection();
        }
        if page == Page::Search {
            self.schedule_selected_detail();
        }
        if page == Page::Trending {
            self.schedule_selected_detail();
            self.fetch_trending(false);
        }
        if page == Page::Account {
            self.fetch_rate_limit(false);
        }
        if page == Page::Notifications {
            self.load_notifications_cache();
            self.fetch_notifications(false);
        }
    }

    /// CLI 直接按 owner/repo 打开仓库；细节等后台 `Detail` 回来后补全喵~
    pub fn open_repo_by_name(&mut self, full_name: &str) {
        let (owner, name) = full_name.split_once('/').unwrap_or(("", full_name));
        let repo = Repo {
            name: name.to_string(),
            full_name: full_name.to_string(),
            owner: crate::model::Owner {
                login: owner.to_string(),
                html_url: format!("https://github.com/{owner}"),
            },
            html_url: format!("https://github.com/{full_name}"),
            clone_url: format!("https://github.com/{full_name}.git"),
            ssh_url: format!("git@github.com:{full_name}.git"),
            ..Repo::default()
        };
        self.open_repo(repo);
    }

    pub fn open_search(&mut self, query: Option<String>) {
        self.navigate(Page::Search);
        let Some(query) = query
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
        else {
            self.search_focus = true;
            return;
        };
        self.search_input = TextInput::new(query);
        self.perform_search(false);
    }

    pub fn open_repo_page(&mut self) {
        let Some(repo) = self
            .page_repo
            .clone()
            .filter(|_| self.page == Page::Repo)
            .or_else(|| self.selected_repo())
        else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道你想看哪个喵~");
            return;
        };
        self.open_repo(repo);
    }

    pub fn open_repo(&mut self, repo: Repo) {
        self.remember_recent(&repo);
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.issue_repo = None;
        self.release_filter = TextInput::new("");
        self.release_filter_focus = false;
        self.release_asset_filter = TextInput::new("");
        self.release_asset_filter_focus = false;
        self.page_repo = Some(repo.clone());
        self.page = Page::Repo;
        if let Some(index) = self.return_page.nav_index() {
            self.nav_offset = index;
        }
        self.page_scroll = 0;
        self.repo_actions_offset = 0;
        self.search_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.detail_scroll_reset = true;
        self.detail_for = None;
        self.detail = None;
        self.releases.clear();
        self.releases_page = 0;
        self.releases_has_more = true;
        self.release_selected = 0;
        self.release_asset_selected = 0;
        self.release_scroll = 0;
        self.release_scroll_max = 0;
        self.detail_fetched_at = None;
        self.releases_fetched_at = None;
        self.load_detail_cache(&repo);
        self.repo_pane = RepoPane::Releases;
        self.tree = None;
        self.readme = None;
        self.tree_for = None;
        self.tree_dirs.clear();
        self.tree_dirs_fetched_at.clear();
        self.tree_dir.clear();
        self.tree_selected = 0;
        self.tree_scroll = 0;
        self.tree_search_entries.clear();
        self.tree_search_filtered.clear();
        self.tree_search_for = None;
        self.tree_search_loading = None;
        self.tree_search_fetched_at = None;
        self.tree_search_error = None;
        self.tree_search = TextInput::new("");
        self.tree_search_focus = false;
        self.tree_search_selected = 0;
        self.tree_search_viewport = 0;
        self.readme_for = None;
        self.tree_fetched_at = None;
        self.readme_fetched_at = None;
        self.tree_branch = repo.default_branch.clone();
        self.readme_branch = repo.default_branch.clone();
        self.commit_branch = repo.default_branch.clone();
        self.tree_loading = None;
        self.readme_loading = None;
        self.commits.clear();
        self.commits_page = 0;
        self.commits_has_more = true;
        self.commits_fetched_at = None;
        self.commits_loading = None;
        self.commit_repo = None;
        self.commit_selected = 0;
        self.commit_scroll = 0;
        self.commit_scroll_max = 0;
        self.commit_statuses.clear();
        self.commit_detail = None;
        self.commit_detail_for = None;
        self.commit_detail_loading = None;
        self.pending_commit_detail = None;
        self.branches.clear();
        self.branches_fetched_at = None;
        self.branches_loading = None;
        // 只有 owner/repo 时先不拉树和 README，等详情带回默认分支再拉喵~
        if !repo.default_branch.trim().is_empty() {
            self.schedule_repo_extras(&repo, false);
        }
        self.pending_detail = Some(PendingDetail {
            repo,
            at: Instant::now(),
        });
    }

    pub fn pinned_list(&self) -> Vec<Repo> {
        self.config
            .pinned_repos
            .iter()
            .map(|name| {
                self.pin_cache
                    .iter()
                    .chain(self.repos.iter())
                    .chain(self.starred.iter())
                    .chain(self.search_results.iter())
                    .chain(self.trending.iter())
                    .chain(self.profile_repos.iter())
                    .find(|repo| repo.display_full_name().eq_ignore_ascii_case(name))
                    .cloned()
                    .unwrap_or_else(|| Repo {
                        full_name: name.clone(),
                        ..Repo::default()
                    })
            })
            .collect()
    }

    fn remember_recent(&mut self, repo: &Repo) {
        let name = repo.display_full_name();
        if name.is_empty() || !name.contains('/') {
            return;
        }
        self.recent_cache
            .retain(|item| !item.display_full_name().eq_ignore_ascii_case(&name));
        self.recent_cache.insert(0, repo.clone());
        self.recent_cache.truncate(8);
        self.config
            .recent_repos
            .retain(|item| !item.eq_ignore_ascii_case(&name));
        self.config.recent_repos.insert(0, name);
        self.config.recent_repos.truncate(8);
        let _ = self.config.save(&self.paths);
    }

    pub fn recent_list(&self) -> Vec<Repo> {
        self.config
            .recent_repos
            .iter()
            .map(|name| {
                self.recent_cache
                    .iter()
                    .chain(self.pin_cache.iter())
                    .chain(self.repos.iter())
                    .chain(self.starred.iter())
                    .chain(self.search_results.iter())
                    .chain(self.trending.iter())
                    .chain(self.profile_repos.iter())
                    .find(|repo| repo.display_full_name().eq_ignore_ascii_case(name))
                    .cloned()
                    .unwrap_or_else(|| Repo {
                        full_name: name.clone(),
                        ..Repo::default()
                    })
            })
            .collect()
    }

    pub fn is_pinned(&self, repo: &Repo) -> bool {
        let name = repo.display_full_name();
        self.config
            .pinned_repos
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&name))
    }

    pub fn toggle_pin(&mut self) {
        let target = if self.page == Page::Repo {
            self.page_repo.clone().or_else(|| self.detail.clone())
        } else if matches!(
            self.page,
            Page::Repositories | Page::Starred | Page::Search | Page::Trending | Page::Profile
        ) {
            self.selected_repo()
        } else {
            None
        };
        let Some(repo) = target else {
            self.set_status(StatusKind::Info, "先挑一个仓库，人家才好在首页钉住它喵~");
            return;
        };
        let name = repo.display_full_name();
        if let Some(position) = self
            .config
            .pinned_repos
            .iter()
            .position(|item| item.eq_ignore_ascii_case(&name))
        {
            self.config.pinned_repos.remove(position);
            self.pin_cache
                .retain(|item| !item.display_full_name().eq_ignore_ascii_case(&name));
            self.home_selected = self
                .home_selected
                .min(self.home_items_len().saturating_sub(1));
            match self.config.save(&self.paths) {
                Ok(()) => self.set_status(StatusKind::Ok, &format!("{name} 从首页取下啦喵~")),
                Err(error) => {
                    self.set_status(StatusKind::Error, &format!("置顶改动没存住：{error}喵~"))
                }
            }
            return;
        }
        self.config.pinned_repos.push(name.clone());
        self.config.pinned_repos.truncate(24);
        if !self
            .pin_cache
            .iter()
            .any(|item| item.display_full_name().eq_ignore_ascii_case(&name))
        {
            self.pin_cache.push(repo);
        }
        match self.config.save(&self.paths) {
            Ok(()) => self.set_status(StatusKind::Ok, &format!("{name} 钉到首页啦喵~")),
            Err(error) => {
                self.set_status(StatusKind::Error, &format!("置顶改动没存住：{error}喵~"))
            }
        }
    }

    pub fn sync_pins(&mut self) {
        let pins = self.pinned_list();
        let names = self.config.pinned_repos.clone();
        for (index, name) in names.into_iter().enumerate() {
            if pins.get(index).map(|repo| repo.id).unwrap_or(0) == 0 {
                self.fetch_pin(name);
            }
        }
        self.home_selected = self
            .home_selected
            .min(self.home_items_len().saturating_sub(1));
    }

    pub fn home_items_len(&self) -> usize {
        self.pinned_list().len() + self.recent_list().len()
    }

    fn fetch_pin(&mut self, name: String) {
        if self
            .pin_loading
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&name))
        {
            return;
        }
        self.pin_loading.push(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.repository(&name, false);
            let _ = tx.send(Msg::PinnedRepo { name, result });
        });
    }

    fn fetch_recent(&mut self, name: String) {
        if self
            .pin_loading
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&name))
        {
            return;
        }
        self.pin_loading.push(name.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.repository(&name, false);
            let _ = tx.send(Msg::RecentRepo { name, result });
        });
    }

    pub fn open_home_item(&mut self, index: usize) {
        let pins = self.pinned_list();
        if index < pins.len() {
            let repo = pins[index].clone();
            if repo.id != 0 {
                self.open_repo(repo);
                return;
            }
            if let Some(name) = self.config.pinned_repos.get(index).cloned() {
                self.fetch_pin(name.clone());
                self.set_status(StatusKind::Info, &format!("人家正在把 {name} 取回来喵~"));
            }
            return;
        }
        let recents = self.recent_list();
        let Some(repo) = recents.get(index - pins.len()).cloned() else {
            return;
        };
        if repo.id != 0 {
            self.open_repo(repo);
            return;
        }
        if let Some(name) = self.config.recent_repos.get(index - pins.len()).cloned() {
            self.fetch_recent(name.clone());
            self.set_status(StatusKind::Info, &format!("人家正在把 {name} 取回来喵~"));
        }
    }

    pub fn move_home_selection(&mut self, delta: i32) {
        let len = self.home_items_len();
        if len == 0 {
            self.home_selected = 0;
            return;
        }
        self.home_selected = (self.home_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn random_repo(&mut self) {
        let mut candidates = Vec::new();
        for page in [
            self.current_list_page(),
            Page::Trending,
            Page::Starred,
            Page::Repositories,
        ] {
            for repo in self.raw_list(page) {
                if !candidates
                    .iter()
                    .any(|item: &Repo| item.display_full_name() == repo.display_full_name())
                {
                    candidates.push(repo.clone());
                }
            }
            if !candidates.is_empty() {
                break;
            }
        }
        if candidates.is_empty() {
            self.set_status(StatusKind::Info, "仓库列表还空着，先按 r 刷新一下嘛喵~");
            return;
        }
        let seed = self.started_at.elapsed().subsec_nanos() as usize;
        let repo = candidates[seed % candidates.len()].clone();
        self.set_status(
            StatusKind::Info,
            &format!("命运选中了 {} 喵~", repo.display_full_name()),
        );
        self.open_repo(repo);
    }

    pub fn unread_notifications(&self) -> usize {
        self.notifications.iter().filter(|item| item.unread).count()
    }

    pub fn language_overview(&self) -> Vec<(String, usize)> {
        let mut counts: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for repo in self.repos.iter().chain(self.starred.iter()) {
            *counts.entry(repo.language_label().to_string()).or_insert(0) += 1;
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by(|left, right| {
            right.1.cmp(&left.1).then_with(|| {
                left.0
                    .to_ascii_lowercase()
                    .cmp(&right.0.to_ascii_lowercase())
            })
        });
        counts
    }

    pub fn top_repos_by_stars(&self, limit: usize) -> Vec<Repo> {
        let mut repos: Vec<Repo> = Vec::new();
        for repo in self.repos.iter().chain(self.starred.iter()) {
            if !repos
                .iter()
                .any(|item| item.display_full_name() == repo.display_full_name())
            {
                repos.push(repo.clone());
            }
        }
        repos.sort_by_key(|left| std::cmp::Reverse(left.stargazers_count));
        repos.truncate(limit);
        repos
    }

    pub fn palette_items(&self) -> Vec<PaletteItem> {
        let mut items = vec![
            PaletteItem {
                label: "首页".to_string(),
                hint: "总览 · 置顶 · 快捷入口".to_string(),
                action: Action::Navigate(Page::Home),
            },
            PaletteItem {
                label: "人家的仓库".to_string(),
                hint: "账号下的全部仓库".to_string(),
                action: Action::Navigate(Page::Repositories),
            },
            PaletteItem {
                label: "星星收藏".to_string(),
                hint: "收藏的仓库".to_string(),
                action: Action::Navigate(Page::Starred),
            },
            PaletteItem {
                label: "收藏夹管理".to_string(),
                hint: "m · 全屏管理收藏夹，未收藏项目也能归类".to_string(),
                action: Action::OpenStarFolders,
            },
            PaletteItem {
                label: "搜索仓库 / 用户".to_string(),
                hint: "全局搜索 · u 切换范围".to_string(),
                action: Action::Navigate(Page::Search),
            },
            PaletteItem {
                label: "热门仓库".to_string(),
                hint: "按日 / 周 / 月涨星".to_string(),
                action: Action::Navigate(Page::Trending),
            },
            PaletteItem {
                label: "账号与额度".to_string(),
                hint: "资料 · API 额度".to_string(),
                action: Action::Navigate(Page::Account),
            },
            PaletteItem {
                label: "通知中心".to_string(),
                hint: "未读 / 全部通知".to_string(),
                action: Action::Navigate(Page::Notifications),
            },
            PaletteItem {
                label: "Gist 工作台".to_string(),
                hint: "7 · 自己的代码片段".to_string(),
                action: Action::Navigate(Page::Gists),
            },
            PaletteItem {
                label: "本地克隆管理".to_string(),
                hint: "8 · Pull · 检查更新 · 删除".to_string(),
                action: Action::Navigate(Page::LocalClones),
            },
            PaletteItem {
                label: "后台任务页".to_string(),
                hint: "9 · 下载 · 克隆 · 进度与历史".to_string(),
                action: Action::OpenBacklog,
            },
            PaletteItem {
                label: "分支对比 / 建合并请求".to_string(),
                hint: "m · 比较分支，开 PR".to_string(),
                action: Action::Navigate(Page::Compare),
            },
            PaletteItem {
                label: "社交网络".to_string(),
                hint: "粉丝 · 关注 · 组织".to_string(),
                action: Action::OpenNetwork,
            },
            PaletteItem {
                label: "数据洞察".to_string(),
                hint: "语言 · 星标 · 缓存".to_string(),
                action: Action::Navigate(Page::Insights),
            },
            PaletteItem {
                label: "设置".to_string(),
                hint: "主题 · 代理 · 缓存".to_string(),
                action: Action::Navigate(Page::Settings),
            },
            PaletteItem {
                label: "仓库标签".to_string(),
                hint: "v · 查看 tag、复制名、下载源码包".to_string(),
                action: Action::OpenTags,
            },
            PaletteItem {
                label: "仓库 Fork 们".to_string(),
                hint: "w · 看谁 Fork 了它，每次 50 个自动翻页".to_string(),
                action: Action::OpenForks,
            },
            PaletteItem {
                label: "用户的星标仓库".to_string(),
                hint: "s · 看用户收藏了哪些仓库，整屏逛".to_string(),
                action: Action::OpenUserStars,
            },
            PaletteItem {
                label: "仓库星标者".to_string(),
                hint: "S · 谁给仓库点了星星，整屏看".to_string(),
                action: Action::OpenStargazers,
            },
            PaletteItem {
                label: "仓库总统计".to_string(),
                hint: "L · 语言占比 + 星标 / Fork / 体积小卡片".to_string(),
                action: Action::OpenRepoStats,
            },
            PaletteItem {
                label: "复制 SSH 克隆地址".to_string(),
                hint: "u · git@github.com 地址".to_string(),
                action: Action::CopySsh,
            },
            PaletteItem {
                label: "复制仓库全名".to_string(),
                hint: "N · owner/repo".to_string(),
                action: Action::CopyFullName,
            },
            PaletteItem {
                label: "复制发行版文件链接".to_string(),
                hint: "y · 当前附带文件的下载地址".to_string(),
                action: Action::CopyAssetUrl {
                    asset: self.release_asset_selected,
                },
            },
            PaletteItem {
                label: "克隆当前仓库".to_string(),
                hint: "Ctrl+G · 走加速通道，放到克隆目录".to_string(),
                action: Action::CloneRepo,
            },
            PaletteItem {
                label: "克隆当前仓库到本地管理目录".to_string(),
                hint: "本地克隆页专用目录，独立管理".to_string(),
                action: Action::CloneLocalRepo,
            },
            PaletteItem {
                label: "随机探索一个仓库".to_string(),
                hint: "E · 打开命运选中的仓库".to_string(),
                action: Action::RandomRepo,
            },
            PaletteItem {
                label: "置顶 / 取消置顶当前仓库".to_string(),
                hint: "P · 固定到首页".to_string(),
                action: Action::TogglePin,
            },
            PaletteItem {
                label: "主题工作室".to_string(),
                hint: "T · 挑一套配色".to_string(),
                action: Action::OpenThemes,
            },
            PaletteItem {
                label: "切换下一套主题".to_string(),
                hint: "t · 立即换色".to_string(),
                action: Action::CycleTheme,
            },
            PaletteItem {
                label: "缓存管理".to_string(),
                hint: "c · 全屏看分组和文件，顺手清理".to_string(),
                action: Action::OpenCacheManager,
            },
            PaletteItem {
                label: "操作说明".to_string(),
                hint: "? · 全部按键".to_string(),
                action: Action::OpenHelp,
            },
            PaletteItem {
                label: "刷新当前页".to_string(),
                hint: "r · 重新取数据".to_string(),
                action: Action::Refresh,
            },
            PaletteItem {
                label: "发布发行版".to_string(),
                hint: "n · 只给自己的仓库发".to_string(),
                action: Action::OpenPublishRelease,
            },
            PaletteItem {
                label: "保存设置".to_string(),
                hint: "Ctrl+S · 写入配置文件".to_string(),
                action: Action::SaveConfig,
            },
        ];
        // 星标者名单只给自己的仓库留着喵~
        let own_repo = self
            .context_repo()
            .is_some_and(|repo| self.is_own_repo(&repo));
        if !own_repo {
            items.retain(|item| item.action != Action::OpenStargazers);
        }
        items
    }

    pub fn palette_filtered(&self) -> Vec<PaletteItem> {
        let query = self.palette_input.value.trim().to_lowercase();
        self.palette_items()
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.label.to_lowercase().contains(&query)
                    || item.hint.to_lowercase().contains(&query)
            })
            .collect()
    }

    pub fn open_palette(&mut self) {
        self.palette_input = TextInput::new("");
        self.palette_selected = 0;
        self.overlay = Some(Overlay::Palette);
    }

    pub fn move_palette_selection(&mut self, delta: i32) {
        let len = self.palette_filtered().len();
        if len == 0 {
            self.palette_selected = 0;
            return;
        }
        self.palette_selected =
            (self.palette_selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
    }

    pub fn activate_palette(&mut self) {
        let Some(item) = self.palette_filtered().get(self.palette_selected).cloned() else {
            return;
        };
        self.overlay = None;
        self.handle_action(item.action);
    }

    pub fn open_themes(&mut self) {
        self.theme_selected = self
            .themes
            .iter()
            .position(|flavor| *flavor == self.theme.flavor)
            .unwrap_or(0);
        self.overlay = Some(Overlay::Themes);
    }

    pub fn move_theme_selection(&mut self, delta: i32) {
        if self.themes.is_empty() {
            return;
        }
        self.theme_selected =
            (self.theme_selected as i32 + delta).clamp(0, self.themes.len() as i32 - 1) as usize;
    }

    pub fn choose_theme_selection(&mut self) {
        if let Some(flavor) = self.themes.get(self.theme_selected).cloned() {
            self.set_theme(flavor);
        }
    }

    pub fn go_back(&mut self) {
        self.release_asset_filter_focus = false;
        if self.page == Page::StarFolders {
            self.close_star_folders();
            return;
        }
        if self.page == Page::ActionJobLog {
            self.action_log_search_focus = false;
            self.page = Page::ActionRunDetail;
            return;
        }
        if self.page == Page::ActionRunDetail {
            self.sync_action_selection_to_detail();
            self.action_run_detail = None;
            self.page = Page::Actions;
            self.schedule_action_jobs(false);
            return;
        }
        if self.page == Page::Profile {
            self.close_profile();
            return;
        }
        if self.page == Page::Branches {
            self.close_branches_page();
            return;
        }
        if self.page == Page::IssueDetail {
            self.issue_comment_focus = false;
            self.page = if self.return_page == Page::Notifications {
                Page::Notifications
            } else {
                Page::Issues
            };
            self.issue_open = None;
            self.issue_open_number = None;
            return;
        }
        if self.page == Page::Cache {
            let target = if self.return_page == Page::Cache {
                Page::Home
            } else {
                self.return_page
            };
            self.page = target;
            if let Some(index) = target.nav_index() {
                self.nav_offset = index;
            }
            return;
        }
        if matches!(self.page, Page::Gists | Page::Network) {
            let target = if matches!(self.return_page, Page::Gists | Page::Network) {
                Page::Home
            } else {
                self.return_page
            };
            self.page = target;
            if let Some(index) = target.nav_index() {
                self.nav_offset = index;
            }
            return;
        }
        if self.page == Page::UserStars {
            self.page = Page::Profile;
            self.user_stars_filter_focus = false;
            return;
        }
        let Some(target) = back_target(self.page, self.return_page, self.page_repo.is_some())
        else {
            return;
        };
        self.search_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        if target == Page::Repo {
            self.page = Page::Repo;
            return;
        }
        self.page = target;
        self.page_repo = None;
        self.issue_repo = None;
        if let Some(index) = target.nav_index() {
            self.nav_offset = index;
        }
        self.schedule_selected_detail();
    }

    pub fn perform_search(&mut self, force: bool) {
        let query = self.search_input.value.trim().to_string();
        if query.is_empty() {
            self.set_status(StatusKind::Info, "搜索框空空的，先告诉人家想找什么嘛喵~");
            self.search_focus = true;
            return;
        }
        self.search_focus = false;
        self.search_submitted = Some(query.clone());
        self.search_filter = TextInput::new("");
        self.config.remember_search(&query);
        let _ = self.config.save(&self.paths);
        self.search_selected = 0;
        self.search_user_selected = 0;
        self.list_offset = 0;
        match self.search_scope {
            SearchScope::Repositories => self.perform_repo_search(&query, force),
            SearchScope::Users => self.perform_user_search(&query, force),
        }
    }

    fn perform_repo_search(&mut self, query: &str, force: bool) {
        self.search_loading = true;
        let key = repo_search_key(query, self.search_sort, self.config.search_forks);
        if let Some(cached) = self.cache.load::<SearchResponse>(&key) {
            let fresh = cached.is_fresh(self.config.search_ttl_secs);
            self.search_results = cached.data.items;
            self.search_total = Some(cached.data.total_count);
            if fresh && !force {
                self.search_loading = false;
                self.schedule_selected_detail();
                self.refresh_cache_stats();
                self.set_status(StatusKind::Info, "这组结果刚从缓存里拿出来啦喵~");
                return;
            }
        }
        if force {
            self.search_results.clear();
            self.search_total = None;
        }
        let tx = self.tx.clone();
        let client = self.client.clone();
        let sort = self.search_sort;
        let include_forks = self.config.search_forks;
        let sent_query = query.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Search {
                query: sent_query.clone(),
                sort,
                result: client.search_with_forks(&sent_query, sort, include_forks),
            });
        });
        self.schedule_selected_detail();
    }

    fn perform_user_search(&mut self, query: &str, force: bool) {
        self.search_user_loading = true;
        self.search_user_details.clear();
        let key = user_search_key(query, self.search_user_sort);
        if let Some(cached) = self.cache.load::<UserSearchResponse>(&key) {
            let fresh = cached.is_fresh(self.config.search_ttl_secs);
            self.search_users = cached.data.items;
            self.search_user_total = Some(cached.data.total_count);
            if fresh && !force {
                self.search_user_loading = false;
                self.hydrate_search_users();
                self.refresh_cache_stats();
                self.set_status(StatusKind::Info, "这组用户刚从缓存里拿出来啦喵~");
                return;
            }
        }
        if force {
            self.search_users.clear();
            self.search_user_total = None;
        }
        let tx = self.tx.clone();
        let client = self.client.clone();
        let sort = self.search_user_sort;
        let sent_query = query.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::SearchUsers {
                query: sent_query.clone(),
                sort,
                result: client.search_users(&sent_query, sort),
            });
        });
    }

    fn hydrate_search_users(&mut self) {
        let logins: Vec<String> = self
            .search_users
            .iter()
            .map(|user| user.login.clone())
            .filter(|login| !login.is_empty())
            .filter(|login| !self.search_user_details.contains(login))
            .collect();
        if logins.is_empty() || !self.client.token_present() {
            return;
        }
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.user_summaries(&logins, 100);
            let _ = tx.send(Msg::SearchUserDetails { result });
        });
    }

    pub fn submit_search(&mut self) {
        self.perform_search(false);
    }

    pub fn focus_search(&mut self) {
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        if self.page != Page::Search {
            self.navigate(Page::Search);
        }
        self.search_focus = true;
    }

    fn blur_list_filter(&mut self) {
        self.list_filter_focus = false;
    }

    pub fn select_search_history(&mut self, query: String) {
        self.search_input = TextInput::new(query);
        self.perform_search(false);
    }

    pub fn clear_search_history(&mut self) {
        if self.config.search_history.is_empty() {
            self.set_status(StatusKind::Info, "搜索历史本来就空空的喵~");
            return;
        }
        self.config.search_history.clear();
        let _ = self.config.save(&self.paths);
        self.set_status(StatusKind::Ok, "搜索历史清空啦喵~");
    }

    pub fn reset_search(&mut self) {
        if self.search_submitted.is_none() {
            return;
        }
        self.search_submitted = None;
        self.search_results.clear();
        self.search_total = None;
        self.search_users.clear();
        self.search_user_total = None;
        self.search_filter = TextInput::new("");
        self.language_filter = None;
        self.search_loading = false;
        self.search_user_loading = false;
        self.search_user_details.clear();
        self.search_selected = 0;
        self.search_user_selected = 0;
        self.list_offset = 0;
        self.search_focus = true;
        self.set_status(StatusKind::Info, "回到搜索起始页啦喵~");
    }

    pub fn toggle_search_scope(&mut self) {
        let next = match self.search_scope {
            SearchScope::Repositories => SearchScope::Users,
            SearchScope::Users => SearchScope::Repositories,
        };
        self.set_search_scope(next);
    }

    pub fn set_search_scope(&mut self, scope: SearchScope) {
        if self.search_scope == scope {
            return;
        }
        self.search_scope = scope;
        self.search_selected = 0;
        self.search_user_selected = 0;
        self.list_offset = 0;
        self.search_filter = TextInput::new("");
        self.list_filter_focus = false;
        self.search_focus = self.search_submitted.is_none();
        self.search_loading = false;
        self.search_user_loading = false;
        self.search_user_details.clear();
        if self.search_submitted.is_some() {
            self.perform_search(false);
        }
    }

    pub fn set_search_user_sort(&mut self, sort: UserSort) {
        if self.search_user_sort == sort {
            return;
        }
        self.search_user_sort = sort;
        if self.search_submitted.is_some() {
            self.perform_search(false);
        }
    }

    pub fn set_repo_sort(&mut self, sort: RepoSort) {
        self.blur_list_filter();
        self.repo_sort = sort;
        self.repo_selected = 0;
        self.list_offset = 0;
        self.schedule_selected_detail();
    }

    pub fn set_star_sort(&mut self, sort: StarSort) {
        self.blur_list_filter();
        self.star_sort = sort;
        self.star_selected = 0;
        self.list_offset = 0;
        self.schedule_selected_detail();
    }

    pub fn set_search_sort(&mut self, sort: SearchSort) {
        if self.search_sort == sort {
            return;
        }
        self.search_sort = sort;
        if self.search_submitted.is_some() {
            self.perform_search(false);
        }
    }

    pub fn set_trending_period(&mut self, period: TrendingPeriod) {
        if self.trending_period == period {
            return;
        }
        self.trending_period = period;
        self.trending_selected = 0;
        self.list_offset = 0;
        self.fetch_trending(false);
        self.schedule_selected_detail();
    }

    pub fn toggle_readme_fullscreen(&mut self) {
        if self.page != Page::Repo || !self.config.show_readme {
            self.set_status(StatusKind::Info, "仓库页里打开 README 才能全屏看哦喵~");
            return;
        }
        self.readme_fullscreen = !self.readme_fullscreen;
        if self.readme_fullscreen {
            self.tree_fullscreen = false;
            self.releases_fullscreen = false;
        }
        self.readme_scroll = 0;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
    }

    pub fn toggle_tree_fullscreen(&mut self) {
        if self.page != Page::Repo || !self.config.show_file_tree {
            self.set_status(StatusKind::Info, "仓库页里打开文件树才能全屏看哦喵~");
            return;
        }
        self.repo_pane = RepoPane::Tree;
        self.tree_fullscreen = !self.tree_fullscreen;
        if self.tree_fullscreen {
            self.readme_fullscreen = false;
        }
        self.tree_scroll = self.tree_selected.saturating_sub(2).min(u16::MAX as usize) as u16;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
    }

    pub fn toggle_releases_fullscreen(&mut self) {
        if self.page != Page::Repo {
            self.set_status(StatusKind::Info, "仓库页里才能把发行版铺满喵~");
            return;
        }
        self.releases_fullscreen = !self.releases_fullscreen;
        if self.releases_fullscreen {
            self.repo_pane = RepoPane::Releases;
            self.tree_fullscreen = false;
            self.readme_fullscreen = false;
        }
        self.page_scroll = 0;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
    }

    pub fn set_language(&mut self, language: Option<String>) {
        self.language_filter = language;
        let page = self.current_list_page();
        self.set_selection_for(page, 0);
        self.list_offset = 0;
        self.close_language_overlay();
        if Self::is_list_page(page) {
            self.follow_selection();
        }
        self.schedule_selected_detail();
    }

    pub fn open_profile(&mut self) {
        let Some(user) = self.user.as_ref() else {
            self.set_status(StatusKind::Info, "还没有账号信息呢，先登录一下嘛喵~");
            return;
        };
        let url = user.html_url.clone();
        self.open_url(&url);
    }

    pub fn open_user_profile(&mut self, login: String) {
        let login = login.trim().trim_start_matches('@').to_string();
        if login.is_empty() {
            self.set_status(StatusKind::Info, "这个作者没有留下名字喵~");
            return;
        }
        if self.page != Page::Profile {
            self.profile_return_page = if self.page.is_repo_page() {
                if self.return_page == Page::Profile {
                    Page::Repositories
                } else {
                    self.return_page
                }
            } else {
                self.page
            };
        }
        if self.profile_login.as_deref() != Some(login.as_str()) {
            self.profile_login = Some(login.clone());
            self.profile_user = None;
            self.profile_following = None;
            self.profile_follow_loading = None;
            self.profile_repos.clear();
            self.profile_filter = TextInput::new("");
            self.profile_selected = 0;
            self.profile_error = None;
        }
        self.page = Page::Profile;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.overlay = None;
        self.pending_detail = None;
        self.list_offset = 0;
        self.fetch_profile(login);
    }

    fn fetch_profile(&mut self, login: String) {
        self.profile_user_loading = true;
        self.profile_repos_loading = true;
        self.profile_error = None;
        self.set_status(
            StatusKind::Info,
            &format!("人家正在翻 @{login} 的主页喵~..."),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        let user_login = login.clone();
        std::thread::spawn(move || {
            let result = client.user_profile(&user_login);
            let _ = tx.send(Msg::ProfileUser {
                login: user_login,
                result,
            });
        });
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.user_repositories(&login);
            let _ = tx.send(Msg::ProfileRepos { login, result });
        });
    }

    fn close_profile(&mut self) {
        let target = match self.profile_return_page {
            Page::Profile => Page::Repositories,
            page => page,
        };
        let target = if target.is_repo_page() {
            Page::Repositories
        } else {
            target
        };
        self.page = target;
        self.page_repo = None;
        self.issue_repo = None;
        self.pending_detail = None;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.list_offset = 0;
        if Self::is_list_page(target) {
            self.follow_selection();
            self.schedule_selected_detail();
        }
    }

    pub fn open_current(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "还没有选中仓库呢喵~");
            return;
        };
        self.open_url(&repo.html_url);
    }

    pub fn copy_repo_url(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "还没有选中仓库呢喵~");
            return;
        };
        let url = if repo.html_url.trim().is_empty() {
            format!("https://github.com/{}", repo.display_full_name())
        } else {
            repo.html_url.clone()
        };
        self.copy_text(&url, "仓库链接喵~");
    }

    pub fn copy_clone(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "还没有选中仓库呢喵~");
            return;
        };
        let url = if !repo.ssh_url.is_empty() {
            repo.ssh_url.clone()
        } else if !repo.clone_url.is_empty() {
            repo.clone_url.clone()
        } else {
            format!("https://github.com/{}.git", repo.display_full_name())
        };
        self.copy_text(&url, "克隆地址喵~");
    }

    pub fn copy_ssh_clone(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "还没有选中仓库呢喵~");
            return;
        };
        let url = if !repo.ssh_url.is_empty() {
            repo.ssh_url.clone()
        } else {
            format!("git@github.com:{}.git", repo.display_full_name())
        };
        self.copy_text(&url, "SSH 克隆地址喵~");
    }

    pub fn copy_full_name(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "还没有选中仓库呢喵~");
            return;
        };
        self.copy_text(&repo.display_full_name(), "仓库全名喵~");
    }

    pub fn copy_selected_asset_url(&mut self) {
        if self.page != Page::ReleaseDetail {
            self.set_status(StatusKind::Info, "先打开一个发行版详情页嘛喵~");
            return;
        }
        let Some(asset) = self.selected_release_asset() else {
            self.set_status(StatusKind::Info, "筛选后没有可复制的附件喵~");
            return;
        };
        self.copy_text(&asset.browser_download_url, "文件下载地址喵~");
    }

    fn effective_repo(&self) -> Option<Repo> {
        self.context_repo()
    }

    fn open_url(&mut self, url: &str) {
        if url.trim().is_empty() {
            self.set_status(StatusKind::Error, "这个地址是空的，打不开呢喵~");
            return;
        }
        let result = open_external(url);
        match result {
            Ok(()) => self.set_status(StatusKind::Ok, "已经交给浏览器打开啦喵~"),
            Err(error) => self.set_status(StatusKind::Error, &error),
        }
    }

    fn copy_text(&mut self, text: &str, label: &str) {
        if text.trim().is_empty() {
            self.set_status(StatusKind::Error, "没有可以复制的内容哦喵~");
            return;
        }
        let encoded = base64(text);
        let sequence = if std::env::var_os("TMUX").is_some() {
            format!("\x1bPtmux;\x1b\x1b]52;c;{encoded}\x07\x1b\\")
        } else {
            format!("\x1b]52;c;{encoded}\x07")
        };
        let mut stdout = std::io::stdout();
        let _ = stdout.write_all(sequence.as_bytes());
        let _ = stdout.flush();
        self.set_status(
            StatusKind::Ok,
            &format!("{label}已经放进剪贴板啦（终端要支持 OSC 52 才行）喵~"),
        );
    }

    pub fn download_asset(&mut self, release_index: usize, asset_index: usize) {
        if release_index != self.release_selected
            || !self.release_asset_indices().contains(&asset_index)
        {
            return;
        }
        let Some(asset) = self
            .releases
            .get(release_index)
            .and_then(|release| release.assets.get(asset_index))
            .cloned()
        else {
            return;
        };
        let Some(repo) = self.page_repo.clone().or_else(|| self.selected_repo()) else {
            return;
        };
        self.start_download(
            asset.name.clone(),
            asset.browser_download_url,
            repo.private,
            Some(asset.size),
            asset.name,
            repo.display_full_name(),
        );
    }

    pub fn open_release_page(&mut self, index: usize) {
        let Some(url) = self
            .releases
            .get(index)
            .map(|release| release.html_url.clone())
        else {
            return;
        };
        self.open_url(&url);
    }

    pub fn selected_release(&self) -> Option<Release> {
        self.releases.get(self.release_selected).cloned()
    }

    pub fn open_release_detail(&mut self, index: usize) {
        if index >= self.releases.len() {
            return;
        }
        self.release_selected = index;
        self.release_asset_selected = 0;
        self.release_asset_scroll = 0;
        self.release_asset_filter = TextInput::new("");
        self.release_asset_filter_focus = false;
        self.release_scroll = 0;
        self.release_scroll_max = 0;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::ReleaseDetail;
    }

    pub fn release_asset_indices(&self) -> Vec<usize> {
        let Some(release) = self.releases.get(self.release_selected) else {
            return Vec::new();
        };
        let query = self.release_asset_filter.value.trim().to_lowercase();
        release
            .assets
            .iter()
            .enumerate()
            .filter(|(_, asset)| query.is_empty() || asset.name.to_lowercase().contains(&query))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_release_asset(&self) -> Option<ReleaseAsset> {
        let release = self.releases.get(self.release_selected)?;
        if !self
            .release_asset_indices()
            .contains(&self.release_asset_selected)
        {
            return None;
        }
        release.assets.get(self.release_asset_selected).cloned()
    }

    fn clamp_release_asset_selection(&mut self) {
        let indices = self.release_asset_indices();
        if indices.is_empty() {
            self.release_asset_selected = 0;
        } else if !indices.contains(&self.release_asset_selected) {
            self.release_asset_selected = indices[0];
        }
    }

    fn clamp_release_selection(&mut self) {
        if self.releases.is_empty() {
            self.release_selected = 0;
            self.release_asset_selected = 0;
            return;
        }
        self.release_selected = self.release_selected.min(self.releases.len() - 1);
        let assets = self.releases[self.release_selected].assets.len();
        if assets == 0 {
            self.release_asset_selected = 0;
        } else {
            self.release_asset_selected = self.release_asset_selected.min(assets - 1);
            self.clamp_release_asset_selection();
        }
    }

    /// 发行版全屏里用 j/k 挑发行版喵~
    pub fn move_release_selection(&mut self, delta: i32) {
        let visible = self.visible_release_indices();
        if visible.is_empty() {
            return;
        }
        let current = visible
            .iter()
            .position(|index| *index == self.release_selected)
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, visible.len() as i32 - 1) as usize;
        self.release_selected = visible[next];
    }

    /// g/G 直接跳到第一个/最后一个发行版喵~
    pub fn select_release_visible(&mut self, position: usize) {
        let visible = self.visible_release_indices();
        if visible.is_empty() {
            return;
        }
        let position = position.min(visible.len() - 1);
        self.release_selected = visible[position];
    }

    pub fn move_release_asset_selection(&mut self, delta: i32) {
        let indices = self.release_asset_indices();
        if indices.is_empty() {
            return;
        }
        let current = indices
            .iter()
            .position(|index| *index == self.release_asset_selected)
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, indices.len() as i32 - 1) as usize;
        self.release_asset_selected = indices[next];
        self.release_asset_scroll = 0;
    }

    pub fn download_selected_release_asset(&mut self) {
        if self.selected_release_asset().is_none() {
            self.set_status(StatusKind::Info, "筛选后没有可下载的附件喵~");
            return;
        }
        let selected = self.release_asset_selected;
        self.download_asset(self.release_selected, selected);
    }

    pub fn open_selected_release_page(&mut self) {
        self.open_release_page(self.release_selected);
    }

    pub fn download_source_zip(&mut self) {
        let Some(repo) = self.effective_repo() else {
            return;
        };
        let branch = if repo.default_branch.is_empty() {
            "HEAD".to_string()
        } else {
            repo.default_branch.clone()
        };
        let safe_repo = repo.display_full_name().replace('/', "-");
        let url = format!(
            "https://github.com/{}/archive/refs/heads/{branch}.zip",
            repo.display_full_name()
        );
        self.start_download(
            format!("{safe_repo}-{branch}.zip"),
            url,
            repo.private,
            None,
            format!("{safe_repo}-{branch}.zip"),
            repo.display_full_name(),
        );
    }

    fn start_download(
        &mut self,
        label: String,
        url: String,
        private: bool,
        expected_size: Option<u64>,
        filename: String,
        source: String,
    ) {
        let directory = self.config.expanded_download_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.set_status(
                StatusKind::Error,
                &format!("下载目录建不出来：{error}喵~到设置里换一个路径嘛喵~"),
            );
            return;
        }
        let filename = safe_download_name(&filename);
        let reserved: Vec<std::path::PathBuf> = self
            .download_jobs
            .iter()
            .map(|job| job.destination.clone())
            .collect();
        let destination = unique_download_path(&directory, &filename, &reserved);
        self.download_seq = self.download_seq.wrapping_add(1);
        let id = self.download_seq;
        self.download_jobs.push(DownloadJob {
            id,
            kind: TaskKind::Download,
            label: label.clone(),
            detail: source.clone(),
            source: source.clone(),
            destination: destination.clone(),
            received: 0,
            total: None,
            started_at: Instant::now(),
        });
        // 提示只要轻轻说一句「开始下载」就好，进度去后台任务页看喵~
        self.set_status(
            StatusKind::Info,
            &format!(
                "开始下载 {label}喵~文件会乖乖落在 {} 里，9 键看后台任务页喵~",
                format::display_path(&directory)
            ),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        let record_url = url.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let result = client.download_asset(
                &url,
                private,
                expected_size,
                &destination,
                move |received, total| {
                    let _ = progress_tx.send(Msg::DownloadProgress {
                        id,
                        received,
                        total,
                    });
                },
            );
            let result = result.map(|_| destination);
            let _ = tx.send(Msg::DownloadDone {
                id,
                label,
                source,
                url: record_url,
                result,
            });
        });
    }

    pub fn open_download_dir(&mut self) {
        let directory = self.config.expanded_download_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.set_status(StatusKind::Error, &format!("下载目录建不出来：{error}喵~"));
            return;
        }
        match open_external(&directory.display().to_string()) {
            Ok(()) => self.set_status(StatusKind::Ok, "下载目录已经打开啦喵~"),
            Err(error) => self.set_status(StatusKind::Error, &error),
        }
    }

    // ---- 后台任务页喵~ ----
    /// 单独一个快捷键（9）打开后台任务页，下载、克隆、本地操作都在里面跑喵~
    pub fn open_backlog(&mut self) {
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.release_asset_filter_focus = false;
        self.overlay = Some(Overlay::Backlog);
        self.clamp_download_selection();
    }

    /// 后台任务页的刷新按钮和 r 键：任务和历史都在本地，整理一下选中项就好喵~
    pub fn refresh_backlog(&mut self) {
        self.clamp_download_selection();
        self.set_status(StatusKind::Info, "后台任务页已经是最新的啦喵~");
    }

    /// 帮助页按键：j/k 换分类，g/G 跳首尾，Tab 摸下一个喵~
    pub fn handle_help_key(&mut self, key: KeyEvent) {
        let last = HELP_SECTIONS.len().saturating_sub(1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter => {
                self.overlay = None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.help_category = self.help_category.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.help_category = (self.help_category + 1).min(last);
            }
            KeyCode::Home | KeyCode::Char('g') => self.help_category = 0,
            KeyCode::End | KeyCode::Char('G') => self.help_category = last,
            KeyCode::Tab => self.help_category = (self.help_category + 1) % (last + 1).max(1),
            KeyCode::BackTab => {
                self.help_category = (self.help_category + last) % (last + 1).max(1);
            }
            _ => {}
        }
    }

    /// 后台任务页里的按键：挑历史、打开文件、清空记录喵~
    pub fn handle_backlog_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc
            | KeyCode::Char('q')
            | KeyCode::Char('9')
            | KeyCode::Char('B')
            | KeyCode::F(9) => {
                self.overlay = None;
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_download_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_download_selection(1),
            KeyCode::PageUp => self.move_download_selection(-5),
            KeyCode::PageDown => self.move_download_selection(5),
            KeyCode::Home | KeyCode::Char('g') => self.select_download(0),
            KeyCode::End | KeyCode::Char('G') => {
                self.select_download(self.download_history.len().saturating_sub(1))
            }
            KeyCode::Enter => self.open_selected_download(),
            KeyCode::Char('o') => self.open_download_location(),
            KeyCode::Char('y') => self.copy_download_path(),
            KeyCode::Char('d') => self.open_download_dir(),
            KeyCode::Char('x') => self.clear_download_history(),
            KeyCode::Char('r') => self.refresh_backlog(),
            _ => {}
        }
    }

    /// 本地 git 操作也扔到后台任务面板里，一个地方就能看全喵~
    fn push_local_task(
        &mut self,
        label: String,
        detail: String,
        destination: std::path::PathBuf,
    ) -> u64 {
        self.download_seq = self.download_seq.wrapping_add(1);
        let id = self.download_seq;
        self.download_jobs.push(DownloadJob {
            id,
            kind: TaskKind::Local,
            label,
            detail,
            source: "本地".to_string(),
            destination,
            received: 0,
            total: None,
            started_at: Instant::now(),
        });
        id
    }

    fn record_download(&mut self, label: &str, path: &std::path::Path, source: &str, url: &str) {
        self.push_download_record("file", label, path, source, url, 50);
    }

    /// 克隆下来的仓库也写进下载历史，回头好找喵~
    fn record_clone(&mut self, label: &str, path: &std::path::Path, source: &str, url: &str) {
        self.push_download_record("clone", label, path, source, url, 50);
    }

    fn push_download_record(
        &mut self,
        kind: &str,
        label: &str,
        path: &std::path::Path,
        source: &str,
        url: &str,
        keep: usize,
    ) {
        // shortcut: 只记最近 50 条，够用就先这样喵~
        let size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        let path_text = path.display().to_string();
        self.config
            .download_history
            .retain(|item| item.path != path_text);
        self.config.download_history.insert(
            0,
            DownloadRecord {
                label: label.to_string(),
                path: path_text,
                source: source.to_string(),
                url: url.to_string(),
                size,
                at: now_epoch(),
                kind: kind.to_string(),
            },
        );
        self.config.download_history.truncate(keep);
        self.download_history = self.config.download_history.clone();
        self.download_history_selected = 0;
        let _ = self.config.save(&self.paths);
    }

    pub fn selected_download(&self) -> Option<DownloadRecord> {
        self.download_history
            .get(self.download_history_selected)
            .cloned()
    }

    fn clamp_download_selection(&mut self) {
        self.download_history_selected = self
            .download_history_selected
            .min(self.download_history.len().saturating_sub(1));
    }

    pub fn select_download(&mut self, index: usize) {
        self.download_history_selected = index.min(self.download_history.len().saturating_sub(1));
    }

    pub fn move_download_selection(&mut self, delta: i32) {
        if self.download_history.is_empty() {
            self.download_history_selected = 0;
            return;
        }
        let last = self.download_history.len() - 1;
        self.download_history_selected =
            (self.download_history_selected as i32 + delta).clamp(0, last as i32) as usize;
    }

    pub fn open_selected_download(&mut self) {
        let Some(record) = self.selected_download() else {
            self.set_status(StatusKind::Info, "先挑一条下载记录嘛喵~");
            return;
        };
        let path = std::path::Path::new(&record.path);
        if !path.exists() {
            let what = if record.is_clone() {
                "这个仓库目录不见啦喵~"
            } else {
                "这个文件不见啦喵~"
            };
            self.set_status(
                StatusKind::Error,
                &format!("{what}：{}", format::display_path(path)),
            );
            return;
        }
        // 克隆记录进仓库目录，文件记录进它所在的目录喵~
        let target = if path.is_dir() {
            path.to_path_buf()
        } else {
            match path.parent() {
                Some(parent) if parent.is_dir() => parent.to_path_buf(),
                _ => {
                    self.set_status(
                        StatusKind::Error,
                        &format!("目录不见啦喵~：{}", format::display_path(path)),
                    );
                    return;
                }
            }
        };
        let target = target.canonicalize().unwrap_or(target);
        self.exit_dir = Some(target);
        self.quit();
    }

    pub fn open_download_location(&mut self) {
        let Some(record) = self.selected_download() else {
            self.set_status(StatusKind::Info, "先挑一条下载记录嘛喵~");
            return;
        };
        let path = std::path::Path::new(&record.path);
        let Some(parent) = path.parent() else {
            self.set_status(StatusKind::Error, "这个路径没有所在目录喵~");
            return;
        };
        if !parent.is_dir() {
            self.set_status(
                StatusKind::Error,
                &format!("目录不见啦喵~：{}", format::display_path(parent)),
            );
            return;
        }
        match open_external(&parent.display().to_string()) {
            Ok(()) => self.set_status(StatusKind::Ok, "所在目录已经打开啦喵~"),
            Err(error) => self.set_status(StatusKind::Error, &error),
        }
    }

    pub fn copy_download_path(&mut self) {
        let Some(record) = self.selected_download() else {
            self.set_status(StatusKind::Info, "先挑一条下载记录嘛喵~");
            return;
        };
        self.copy_text(&record.path, "下载路径喵~");
    }

    pub fn clear_download_history(&mut self) {
        if self.download_history.is_empty() {
            self.set_status(StatusKind::Info, "下载历史本来就是空的喵~");
            return;
        }
        self.config.download_history.clear();
        self.download_history.clear();
        self.download_history_selected = 0;
        let _ = self.config.save(&self.paths);
        self.set_status(StatusKind::Ok, "下载历史清掉啦，文件还在原地喵~");
    }

    /// 有克隆任务在跑的时候，浮窗里的按钮显示小转圈喵~
    pub fn clone_running(&self) -> bool {
        self.download_jobs
            .iter()
            .any(|job| job.kind == TaskKind::Clone)
    }

    pub fn clone_current_repo(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛，人家才知道克隆哪个喵~");
            return;
        };
        let full_name = repo.display_full_name();
        if self
            .download_jobs
            .iter()
            .any(|job| job.kind == TaskKind::Clone && job.label == full_name)
        {
            self.set_status(StatusKind::Info, "这个仓库已经在后台克隆啦，9 键看进度喵~");
            return;
        }
        self.clone_target = Some(repo);
        self.overlay = Some(Overlay::CloneRepo);
    }

    pub fn confirm_clone_repo(&mut self) {
        let Some(repo) = self.clone_target.clone() else {
            return;
        };
        self.overlay = None;
        self.clone_target = None;
        self.start_clone(&repo);
    }

    fn start_clone(&mut self, repo: &Repo) {
        let full_name = repo.display_full_name();
        let name = if repo.name.is_empty() {
            full_name.rsplit('/').next().unwrap_or("repo").to_string()
        } else {
            repo.name.clone()
        };
        let directory = self.config.expanded_clone_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.set_status(
                StatusKind::Error,
                &format!("克隆目录建不出来：{error}喵~到设置里换一个路径嘛喵~"),
            );
            return;
        }
        let destination = directory.join(&name);
        if destination.exists() {
            self.set_status(
                StatusKind::Error,
                &format!(
                    "{} 已经有同名目录啦喵~换个克隆目录或者先清理一下喵~",
                    format::display_path(&destination)
                ),
            );
            return;
        }
        if self
            .download_jobs
            .iter()
            .any(|job| job.destination == destination)
        {
            self.set_status(
                StatusKind::Info,
                &format!("{} 已经在后台克隆啦，9 键看进度喵~", format::display_path(&destination)),
            );
            return;
        }
        let https = format!("https://github.com/{full_name}.git");
        let url = self.client.proxy_url(&https);
        self.download_seq = self.download_seq.wrapping_add(1);
        let id = self.download_seq;
        self.download_jobs.push(DownloadJob {
            id,
            kind: TaskKind::Clone,
            label: full_name.clone(),
            detail: https.clone(),
            source: full_name.clone(),
            destination: destination.clone(),
            received: 0,
            total: None,
            started_at: Instant::now(),
        });
        self.set_status(
            StatusKind::Info,
            &format!(
                "开始克隆 {full_name}喵~9 键可以全屏看后台哦~",
            ),
        );
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = run_git_clone(&url, &destination).map(|()| destination);
            let _ = tx.send(Msg::RepoCloned {
                id,
                name,
                full_name,
                result,
            });
        });
    }

    // ---- 本地克隆管理 ----
    pub fn open_local_clones(&mut self) {
        if self.page == Page::LocalClones {
            if self.editing_local_clone_dir {
                self.commit_local_clone_dir_edit();
            }
            self.refresh_local_clones(true);
            return;
        }
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::LocalClones;
        if let Some(index) = Page::LocalClones.nav_index() {
            self.nav_offset = index;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.local_clone_error = None;
        self.refresh_local_clones(true);
    }

    pub fn refresh_local_clones(&mut self, force: bool) {
        if self.local_clone_loading {
            return;
        }
        if !force && !self.local_clones.is_empty() {
            return;
        }
        self.local_clone_loading = true;
        let directory = self.config.expanded_local_clone_dir();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::scan_clones(&directory);
            let _ = tx.send(Msg::LocalClonesLoaded(result));
        });
    }

    pub fn selected_local_clone(&self) -> Option<LocalClone> {
        self.local_clones.get(self.local_clone_selected).cloned()
    }

    fn clamp_local_clone_selection(&mut self) {
        self.local_clone_selected = self
            .local_clone_selected
            .min(self.local_clones.len().saturating_sub(1));
    }

    pub fn select_local_clone(&mut self, index: usize) {
        self.local_clone_selected = index.min(self.local_clones.len().saturating_sub(1));
    }

    pub fn move_local_clone_selection(&mut self, delta: i32) {
        if self.local_clones.is_empty() {
            self.local_clone_selected = 0;
            return;
        }
        let last = self.local_clones.len() - 1;
        self.local_clone_selected =
            (self.local_clone_selected as i32 + delta).clamp(0, last as i32) as usize;
    }

    pub fn enter_selected_local_clone(&mut self) {
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        let Some(full_name) = clone.full_name.clone() else {
            self.set_status(
                StatusKind::Info,
                &format!("{} 没有 GitHub 远端，人家帮你打开目录喵~", clone.name),
            );
            self.open_local_clone_path(&clone.path);
            return;
        };
        let repo = self.repo_by_name(&full_name).unwrap_or_else(|| Repo {
            name: full_name.rsplit('/').next().unwrap_or("repo").to_string(),
            full_name: full_name.clone(),
            html_url: format!("https://github.com/{full_name}"),
            clone_url: format!("https://github.com/{full_name}.git"),
            default_branch: if clone.branch.is_empty() {
                "main".to_string()
            } else {
                clone.branch.clone()
            },
            ..Default::default()
        });
        self.open_repo(repo);
    }

    pub fn open_local_clone_dir(&mut self) {
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.open_local_clone_path(&clone.path);
    }

    pub fn open_local_clones_root(&mut self) {
        let directory = self.config.expanded_local_clone_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.set_status(
                StatusKind::Error,
                &format!("本地克隆目录建不出来：{error}喵~"),
            );
            return;
        }
        self.open_local_clone_path(&directory);
    }

    fn open_local_clone_path(&mut self, path: &std::path::Path) {
        if !path.is_dir() {
            self.set_status(
                StatusKind::Error,
                &format!("目录不存在喵~：{}", format::display_path(path)),
            );
            return;
        }
        let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.exit_dir = Some(target);
        self.quit();
    }

    pub fn start_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        self.local_clone_input = TextInput::new("");
        self.local_clone_error = None;
        self.overlay = Some(Overlay::LocalClone);
    }

    pub fn start_local_clone_for_repo(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        self.local_clone_input = TextInput::new(repo.display_full_name());
        self.local_clone_error = None;
        self.overlay = Some(Overlay::LocalClone);
    }

    pub fn confirm_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            return;
        }
        let (full_name, name) = match local::parse_repo_ref(&self.local_clone_input.value) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.local_clone_error = Some(error);
                return;
            }
        };
        let directory = self.config.expanded_local_clone_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.local_clone_error = Some(format!("本地克隆目录建不出来：{error}喵~"));
            return;
        }
        let destination = directory.join(&name);
        if destination.exists() {
            self.local_clone_error = Some(format!(
                "{} 已经有同名目录啦喵~",
                format::display_path(&destination)
            ));
            return;
        }
        let https = format!("https://github.com/{full_name}.git");
        let url = self.client.proxy_url(&https);
        self.local_clone_error = None;
        self.overlay = None;
        self.local_clone_busy = Some(format!("正在克隆 {full_name} 喵~"));
        let id = self.push_local_task(
            format!("克隆 {full_name}"),
            https.clone(),
            destination.clone(),
        );
        self.set_status(
            StatusKind::Info,
            &format!("开始克隆 {full_name}喵~9 键可以全屏看后台哦~"),
        );
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = run_git_clone(&url, &destination).map(|()| destination);
            let _ = tx.send(Msg::LocalCloneCloned {
                id,
                name,
                full_name,
                result,
            });
        });
    }

    pub fn pull_selected_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.local_clone_busy = Some(format!("正在 Pull {} 喵~", clone.name));
        let id = self.push_local_task(
            format!("Pull {}", clone.name),
            clone.full_name.clone().unwrap_or_else(|| clone.name.clone()),
            clone.path.clone(),
        );
        self.set_status(
            StatusKind::Info,
            &format!("开始给 {} 做 fast-forward Pull 喵~", clone.name),
        );
        let path = clone.path;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::pull_clone(&path);
            let _ = tx.send(Msg::LocalClonePulled { id, result });
        });
    }

    pub fn check_selected_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.local_clone_busy = Some(format!("正在检查 {} 喵~", clone.name));
        let id = self.push_local_task(
            format!("检查更新 {}", clone.name),
            clone.full_name.clone().unwrap_or_else(|| clone.name.clone()),
            clone.path.clone(),
        );
        self.set_status(
            StatusKind::Info,
            &format!("开始问远端 {} 有没有新提交喵~", clone.name),
        );
        let path = clone.path;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::check_clone(&path);
            let _ = tx.send(Msg::LocalCloneChecked { id, result });
        });
    }

    pub fn copy_local_clone_path(&mut self) {
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.copy_text(&clone.path.display().to_string(), "本地路径喵~");
    }

    pub fn open_selected_local_clone_remote(&mut self) {
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        let Some(full_name) = clone.full_name.as_deref() else {
            self.set_status(StatusKind::Info, "这个克隆没有 GitHub 远端喵~");
            return;
        };
        self.open_url(&format!("https://github.com/{full_name}"));
    }

    pub fn open_local_clone_branches(&mut self) {
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.local_clone_branches.clear();
        self.local_clone_branch_selected = 0;
        self.local_clone_branch_loading = true;
        self.overlay = Some(Overlay::LocalBranches);
        let path = clone.path;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::branches(&path);
            let _ = tx.send(Msg::LocalCloneBranches { path, result });
        });
    }

    pub fn move_local_branch_selection(&mut self, delta: i32) {
        if self.local_clone_branches.is_empty() {
            self.local_clone_branch_selected = 0;
            return;
        }
        let last = self.local_clone_branches.len() - 1;
        self.local_clone_branch_selected =
            (self.local_clone_branch_selected as i32 + delta).clamp(0, last as i32) as usize;
    }

    pub fn select_local_branch(&mut self, index: usize) {
        self.local_clone_branch_selected =
            index.min(self.local_clone_branches.len().saturating_sub(1));
    }

    pub fn confirm_local_branch(&mut self) {
        if self.local_clone_busy.is_some() {
            return;
        }
        let Some(clone) = self.selected_local_clone() else {
            return;
        };
        let Some(branch) = self
            .local_clone_branches
            .get(self.local_clone_branch_selected)
            .cloned()
        else {
            return;
        };
        if branch == clone.branch {
            self.overlay = None;
            self.set_status(StatusKind::Info, "已经在这个分支上啦喵~");
            return;
        }
        self.local_clone_busy = Some(format!("正在切到 {branch} 喵~"));
        let id = self.push_local_task(
            format!("切分支 {branch}"),
            clone.full_name.clone().unwrap_or_else(|| clone.name.clone()),
            clone.path.clone(),
        );
        self.set_status(
            StatusKind::Info,
            &format!("开始把 {} 切到分支 {branch} 喵~", clone.name),
        );
        let path = clone.path;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::switch_branch(&path, &branch);
            let _ = tx.send(Msg::LocalCloneBranchSwitched { id, result });
        });
    }

    pub fn open_delete_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            self.set_status(StatusKind::Info, "人家还在忙上一个本地操作喵~");
            return;
        }
        let Some(clone) = self.selected_local_clone() else {
            self.set_status(StatusKind::Info, "先挑一个本地克隆嘛喵~");
            return;
        };
        self.local_clone_delete = Some(clone);
        self.overlay = Some(Overlay::DeleteLocalClone);
    }

    pub fn confirm_delete_local_clone(&mut self) {
        if self.local_clone_busy.is_some() {
            return;
        }
        let Some(clone) = self.local_clone_delete.clone() else {
            return;
        };
        let root = self.config.expanded_local_clone_dir();
        self.local_clone_busy = Some(format!("正在删除 {} 喵~", clone.name));
        let id = self.push_local_task(
            format!("删除 {}", clone.name),
            clone.full_name.clone().unwrap_or_else(|| clone.name.clone()),
            clone.path.clone(),
        );
        self.set_status(
            StatusKind::Error,
            &format!("开始删掉 {}，这个操作不能撤销喵~", clone.name),
        );
        let path = clone.path;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = local::delete_clone(&root, &path);
            let _ = tx.send(Msg::LocalCloneDeleted { id, path, result });
        });
    }

    pub fn start_local_clone_dir_edit(&mut self) {
        self.editing_local_clone_dir = true;
        self.local_clone_dir_input = TextInput::new(self.config.local_clone_dir.clone());
    }

    fn commit_local_clone_dir_edit(&mut self) {
        let value = self.local_clone_dir_input.value.trim().to_string();
        if value.is_empty() {
            self.set_status(
                StatusKind::Error,
                "本地克隆目录不能空着呀，给人家一个路径嘛喵~",
            );
            return;
        }
        let expanded = crate::config::expand_tilde(&value);
        if !expanded.is_absolute() {
            self.set_status(
                StatusKind::Error,
                "本地克隆目录最好写绝对路径，或者用 ~/ 开头的路径哦喵~",
            );
            return;
        }
        if let Err(error) = std::fs::create_dir_all(&expanded) {
            self.set_status(
                StatusKind::Error,
                &format!("本地克隆目录建不出来：{error}，换一个路径试试嘛喵~"),
            );
            return;
        }
        self.config.local_clone_dir = value;
        self.editing_local_clone_dir = false;
        self.config_dirty = true;
        self.save_config(false);
        self.local_clones.clear();
        self.local_clone_selected = 0;
        self.refresh_local_clones(true);
        if !self.config_dirty {
            self.set_status(
                StatusKind::Ok,
                &format!(
                    "本地克隆目录改成 {} 啦喵~",
                    format::display_path(&self.config.expanded_local_clone_dir())
                ),
            );
        }
    }

    fn replace_local_clone(&mut self, clone: LocalClone) {
        if let Some(slot) = self
            .local_clones
            .iter_mut()
            .find(|item| item.path == clone.path)
        {
            *slot = clone;
        } else {
            self.local_clones.push(clone);
            self.local_clones.sort_by(|left, right| {
                left.name
                    .to_ascii_lowercase()
                    .cmp(&right.name.to_ascii_lowercase())
            });
        }
        self.clamp_local_clone_selection();
    }

    pub fn is_current_starred(&self) -> bool {
        let Some(repo) = self.effective_repo() else {
            return false;
        };
        self.starred
            .iter()
            .any(|item| item.display_full_name() == repo.display_full_name())
    }

    pub fn toggle_current_star(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先选一个仓库，人家才改得了收藏嘛喵~");
            return;
        };
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家改不了收藏哦喵~");
            return;
        }
        let name = repo.display_full_name();
        if self.star_loading.is_some() {
            self.set_status(StatusKind::Info, "星星还在路上呢，等人家一下下嘛喵~");
            return;
        }
        let starred = !self.is_current_starred();
        self.star_loading = Some(name.clone());
        self.set_status(
            StatusKind::Info,
            if starred {
                "人家正在把星星点上去喵~..."
            } else {
                "人家正在把星星摘下来喵~..."
            },
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.set_starred(&name, starred);
            let _ = tx.send(Msg::StarToggled {
                name,
                starred,
                result,
            });
        });
    }

    pub fn open_fork_repo(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先选一个仓库，人家才知道 Fork 哪个喵~");
            return;
        };
        if self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "这是你自己的仓库，不用再 Fork 啦喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家 Fork 不了哦喵~");
            return;
        }
        if self.fork_loading.is_some() {
            self.set_status(
                StatusKind::Info,
                "上一个 Fork 还在路上呢，等人家一下下嘛喵~",
            );
            return;
        }
        self.fork_repo = Some(repo);
        self.overlay = Some(Overlay::ForkRepo);
    }

    pub fn confirm_fork_repo(&mut self) {
        let Some(repo) = self.fork_repo.clone() else {
            return;
        };
        if self.fork_loading.is_some() {
            return;
        }
        let name = repo.display_full_name();
        self.fork_loading = Some(name.clone());
        self.set_status(
            StatusKind::Info,
            &format!("人家正在把 {name} Fork 到你名下喵~..."),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.fork_repository(&name);
            let _ = tx.send(Msg::RepoForked { name, result });
        });
    }

    pub fn open_delete_repo(&mut self) {
        let Some(repo) = self.effective_repo() else {
            self.set_status(StatusKind::Info, "先选一个仓库，人家才知道删哪个喵~");
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Info, "只能删除自己的仓库哦喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家删不了仓库哦喵~");
            return;
        }
        if self.delete_loading.is_some() {
            self.set_status(StatusKind::Info, "上一个删除还在路上呢，等人家一下下嘛喵~");
            return;
        }
        self.delete_repo = Some(repo);
        self.overlay = Some(Overlay::DeleteRepo);
    }

    pub fn confirm_delete_repo(&mut self) {
        let Some(repo) = self.delete_repo.clone() else {
            return;
        };
        if !self.is_own_repo(&repo) {
            self.set_status(StatusKind::Error, "这个仓库不是你的，删不了哦喵~");
            return;
        }
        if self.delete_loading.is_some() {
            return;
        }
        let name = repo.display_full_name();
        self.delete_loading = Some(name.clone());
        self.set_status(
            StatusKind::Error,
            &format!("人家正在删除 {name}，这个操作不能撤销喵~..."),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.delete_repository(&name);
            let _ = tx.send(Msg::RepoDeleted { name, result });
        });
    }

    fn finish_deleted_repo(&mut self, name: &str) {
        for list in [
            &mut self.repos,
            &mut self.starred,
            &mut self.search_results,
            &mut self.trending,
            &mut self.profile_repos,
        ] {
            list.retain(|repo| repo.display_full_name() != name);
        }
        if let Some(login) = self.login.clone() {
            let _ = self.cache.save(&repos_cache_key(&login), &self.repos);
            let _ = self.cache.save(&starred_cache_key(&login), &self.starred);
        }
        let key = key_part(name);
        let prefixes = [
            format!("repo_{key}"),
            format!("releases_{key}"),
            format!("tree_{key}_"),
            format!("readme_{key}_"),
            format!("branches_{key}"),
            format!("commits_{key}_"),
            format!("actions_{key}"),
        ];
        let prefixes = prefixes.iter().map(String::as_str).collect::<Vec<_>>();
        let _ = self.cache.clear_prefixes(&prefixes);
        self.refresh_cache_stats();
        let current = self
            .page_repo
            .as_ref()
            .is_some_and(|repo| repo.display_full_name() == name)
            || self
                .detail
                .as_ref()
                .is_some_and(|repo| repo.display_full_name() == name);
        if current {
            self.page_repo = None;
            self.detail = None;
            self.detail_for = None;
            self.detail_fetched_at = None;
            self.releases.clear();
            self.releases_fetched_at = None;
            self.tree = None;
            self.tree_dir.clear();
            self.tree_selected = 0;
            self.tree_scroll = 0;
            self.readme = None;
            self.branches.clear();
            self.commits.clear();
            self.go_back();
        }
        self.clamp_selection();
        self.set_status(StatusKind::Ok, &format!("{name} 已经从 GitHub 删除喵~"));
    }

    pub fn open_external_url(&mut self, url: &str) {
        self.open_url(url);
    }

    pub fn open_tree_path(&mut self, path: &str, directory: bool) {
        if !self.tree_search.value.trim().is_empty() {
            self.clear_tree_search();
        }
        if !directory {
            self.open_file(path);
            return;
        }
        let dir = path.trim_matches('/').to_string();
        let repo = self.context_repo();
        if self.tree_dir == dir {
            self.repo_pane = RepoPane::Tree;
            if self.tree.is_none()
                && let Some(repo) = repo
            {
                self.fetch_tree(&repo, dir);
            }
            return;
        }
        self.tree_dir = dir.clone();
        self.tree_selected = 0;
        self.tree_scroll = 0;
        self.tree_scroll_max = 0;
        self.repo_pane = RepoPane::Tree;
        let cached = self.tree_dirs.get(&dir).cloned();
        let mut from_cache = cached.is_some();
        if let Some(entries) = cached {
            self.tree = Some(TreeResponse {
                tree: entries,
                ..Default::default()
            });
            self.tree_fetched_at = self.tree_dirs_fetched_at.get(&dir).copied();
        } else if let Some(repo) = repo.as_ref() {
            let name = repo.display_full_name();
            let branch = self.branch_for(repo);
            if let Some(cached) = self
                .cache
                .load::<TreeResponse>(&tree_dir_cache_key(&name, &branch, &dir))
            {
                from_cache = true;
                self.tree_dirs.insert(dir.clone(), cached.data.tree.clone());
                self.tree_dirs_fetched_at
                    .insert(dir.clone(), cached.fetched_at);
                self.tree = Some(cached.data);
                self.tree_fetched_at = Some(cached.fetched_at);
            } else {
                self.tree = None;
                self.tree_fetched_at = None;
                self.fetch_tree(repo, dir.clone());
            }
        } else {
            self.tree = None;
            self.tree_fetched_at = None;
        }
        let label = if dir.is_empty() {
            "仓库根目录".to_string()
        } else {
            format!("{}/", format::clean_text(&dir))
        };
        if from_cache {
            self.set_status(StatusKind::Info, &format!("进入 {label} 啦喵~"));
        } else {
            self.set_status(StatusKind::Info, &format!("正在取 {label} 的文件喵~..."));
        }
    }

    /// 当前目录一共几行（含“返回上一级”），和界面实际展示的上限保持一致喵~
    pub fn tree_row_count(&self) -> usize {
        let count = self
            .tree
            .as_ref()
            .map(|tree| tree.children(&self.tree_dir).len().min(TREE_ENTRY_LIMIT))
            .unwrap_or(0);
        count + usize::from(!self.tree_dir.is_empty())
    }

    /// 把当前选中行滚进可视区喵~
    pub fn ensure_tree_selection_visible(&mut self) {
        let rows = self.tree_view_rows.max(1);
        let selected = self.tree_selected;
        let scroll = self.tree_scroll as usize;
        if selected < scroll {
            self.tree_scroll = selected.min(u16::MAX as usize) as u16;
        } else if selected >= scroll + rows {
            self.tree_scroll = selected
                .saturating_add(1)
                .saturating_sub(rows)
                .min(u16::MAX as usize) as u16;
        }
    }

    pub fn move_tree_selection(&mut self, delta: i32) {
        let len = self.tree_row_count();
        if len == 0 {
            self.tree_selected = 0;
            return;
        }
        self.tree_selected = (self.tree_selected as i64 + delta as i64)
            .clamp(0, len.saturating_sub(1) as i64) as usize;
        self.ensure_tree_selection_visible();
    }

    pub fn select_tree_edge(&mut self, end: bool) {
        let len = self.tree_row_count();
        self.tree_selected = if end { len.saturating_sub(1) } else { 0 };
        self.ensure_tree_selection_visible();
    }

    pub fn open_tree_selected(&mut self) {
        let entries: Vec<(String, bool)> = self
            .tree
            .as_ref()
            .map(|tree| {
                tree.children(&self.tree_dir)
                    .into_iter()
                    .map(|entry| (entry.path.clone(), entry.kind == "tree"))
                    .collect()
            })
            .unwrap_or_default();
        let has_parent = !self.tree_dir.is_empty();
        let total = entries.len() + usize::from(has_parent);
        if total == 0 {
            self.set_status(StatusKind::Info, "这个目录还没有能打开的文件喵~");
            return;
        }
        let selected = self.tree_selected.min(total - 1);
        if has_parent && selected == 0 {
            self.tree_parent_dir();
            return;
        }
        let index = if has_parent { selected - 1 } else { selected };
        if let Some((path, directory)) = entries.get(index).cloned() {
            self.open_tree_path(&path, directory);
        }
    }

    pub fn tree_parent_dir(&mut self) {
        let dir = self.tree_dir.trim_matches('/').to_string();
        if dir.is_empty() {
            self.set_status(StatusKind::Info, "已经在仓库根目录啦喵~");
            return;
        }
        let parent = dir
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_string())
            .unwrap_or_default();
        self.open_tree_path(&parent, true);
    }

    /// 直接把当前文件树目录打成 ZIP 下载喵~不把整个仓库拖下来，只取这一层下面的文件~
    pub fn download_tree_dir(&mut self) {
        if self.page != Page::Repo {
            self.set_status(StatusKind::Info, "在仓库文件树里才能下载当前目录喵~");
            return;
        }
        let Some(repo) = self.page_repo.clone().or_else(|| self.context_repo()) else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        if !self.config.show_file_tree {
            self.set_status(StatusKind::Info, "文件树预览打开之后才能下载目录哦喵~");
            return;
        }
        let dir = self.tree_dir.trim_matches('/').to_string();
        let mut branch = self.branch_for(&repo);
        if branch.trim().is_empty() {
            branch = repo.default_branch.clone();
        }
        if branch.trim().is_empty() {
            branch = "HEAD".to_string();
        }
        let full_name = repo.display_full_name();
        let directory = self.config.expanded_download_dir();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.set_status(
                StatusKind::Error,
                &format!("下载目录建不出来：{error}喵~到设置里换一个路径嘛喵~"),
            );
            return;
        }
        let dir_part = if dir.is_empty() {
            String::new()
        } else {
            format!("-{}", format::truncate(&dir.replace('/', "-"), 80))
        };
        let filename = format!(
            "{}-{}{}.zip",
            format::truncate(&repo.name, 60),
            format::truncate(&branch.replace('/', "-"), 48),
            dir_part
        );
        let filename = safe_download_name(&filename);
        let reserved: Vec<std::path::PathBuf> = self
            .download_jobs
            .iter()
            .map(|job| job.destination.clone())
            .collect();
        let destination = unique_download_path(&directory, &filename, &reserved);
        self.download_seq = self.download_seq.wrapping_add(1);
        let id = self.download_seq;
        let label = if dir.is_empty() {
            format!(
                "{} 仓库压缩包喵~",
                format::truncate(&format::clean_text(&repo.name), 28)
            )
        } else {
            format!(
                "目录 {} 压缩包喵~",
                format::truncate(&format::clean_text(&dir), 40)
            )
        };
        let source = full_name.clone();
        self.download_jobs.push(DownloadJob {
            id,
            kind: TaskKind::Download,
            label: label.clone(),
            detail: source.clone(),
            source: source.clone(),
            destination: destination.clone(),
            received: 0,
            total: None,
            started_at: Instant::now(),
        });
        self.set_status(
            StatusKind::Info,
            &format!(
                "开始打包目录并下载啦喵~文件会放在 {}，9 键看后台进度喵~",
                format::display_path(&directory)
            ),
        );
        let encoded_branch = branch
            .split('/')
            .map(crate::api::percent_encode)
            .collect::<Vec<_>>()
            .join("/");
        let mut url = format!("https://github.com/{full_name}/tree/{encoded_branch}");
        if !dir.is_empty() {
            url.push('/');
            url.push_str(
                &dir.split('/')
                    .map(crate::api::percent_encode)
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
        let tx = self.tx.clone();
        let client = self.client.clone();
        let private = repo.private;
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let result = client.directory_archive(
                &full_name,
                &branch,
                &dir,
                private,
                &destination,
                move |received, total| {
                    let _ = progress_tx.send(Msg::DownloadProgress {
                        id,
                        received,
                        total,
                    });
                },
            );
            let result = result.map(|_| destination);
            let _ = tx.send(Msg::DownloadDone {
                id,
                label,
                source,
                url,
                result,
            });
        });
    }

    pub fn scroll(&mut self, x: u16, y: u16, delta: i32) {
        if self.overlay == Some(Overlay::Backlog) {
            if delta != 0 {
                self.move_download_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::ActionRunDetail {
            if delta != 0 {
                self.scroll_action_detail(2 * delta);
            }
            return;
        }
        if self.page == Page::ActionJobLog {
            if delta != 0 {
                self.scroll_action_log(3 * delta);
            }
            return;
        }
        if self.page == Page::UserStars {
            if delta != 0 {
                self.move_user_star_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::StarFolders {
            if delta != 0 && self.star_folder_editing.is_none() {
                self.move_star_folder_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Stargazers {
            if delta != 0 {
                self.move_stargazer_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Cache {
            if delta != 0 {
                if self.layout.contains(self.layout.detail, x, y) {
                    let step = delta.signum() * 3;
                    if step < 0 {
                        self.cache_file_scroll =
                            self.cache_file_scroll.saturating_sub((-step) as usize);
                    } else {
                        self.cache_file_scroll = self.cache_file_scroll.saturating_add(step as usize);
                    }
                } else {
                    self.move_cache_row(delta.signum());
                    self.cache_file_scroll = 0;
                }
            }
            return;
        }
        if self.page == Page::CommitFile {
            self.commit_file_scroll_by(3 * delta);
            return;
        }
        if self.page == Page::CommitDetail {
            if delta != 0
                && self.layout.contains(self.layout.list, x, y)
                && self
                    .selected_commit_detail()
                    .is_some_and(|detail| !detail.files.is_empty())
            {
                self.commit_detail_focus_files = true;
                self.move_commit_view_file(delta.signum());
            } else {
                self.commit_detail_focus_files = false;
                self.scroll_commit_message(3 * delta);
            }
            return;
        }
        if self.page == Page::RepoStats {
            let viewport = self.repo_language_viewport.max(1);
            let max = self.repo_languages.len().saturating_sub(viewport);
            let next = self.repo_language_offset as i32 + delta;
            self.repo_language_offset = next.clamp(0, max as i32) as usize;
            return;
        }
        if self.overlay == Some(Overlay::Languages) {
            let choices = self.language_choices().len();
            let viewport = self.language_viewport.max(1);
            let max = choices.saturating_sub(viewport);
            let next = self.language_offset as i32 + delta;
            self.language_offset = next.clamp(0, max as i32) as usize;
            return;
        }
        if self.page == Page::Branches {
            let len = self.branch_indices().len();
            let viewport = self.branch_viewport.max(1);
            let max = len.saturating_sub(viewport);
            let next = self.branch_offset as i32 + delta;
            self.branch_offset = next.clamp(0, max as i32) as usize;
            return;
        }
        if self.overlay == Some(Overlay::Topics) {
            let next = self.topics_scroll as i32 + delta;
            self.topics_scroll = next.clamp(0, self.topics_scroll_max as i32) as u16;
            return;
        }
        if self.overlay.is_some() {
            return;
        }
        let layout = self.layout;
        if self.page == Page::Repo {
            if self.repo_pane == RepoPane::Tree && !self.tree_search.value.trim().is_empty() {
                if delta != 0 {
                    self.move_tree_search_selection(delta.signum());
                }
                return;
            }
            if layout.contains(layout.page_tree, x, y) {
                self.repo_pane = RepoPane::Tree;
                let max = self.tree_scroll_max as i32;
                self.tree_scroll = (self.tree_scroll as i32 + 3 * delta).clamp(0, max) as u16;
                return;
            }
            if layout.contains(layout.page_readme, x, y) {
                self.repo_pane = RepoPane::Readme;
                let max = self.readme_scroll_max as i32;
                self.readme_scroll = (self.readme_scroll as i32 + 3 * delta).clamp(0, max) as u16;
                return;
            }
            if layout.contains(layout.page_releases, x, y) {
                self.repo_pane = RepoPane::Releases;
                let max = self.page_scroll_max as i32;
                self.page_scroll = (self.page_scroll as i32 + 3 * delta).clamp(0, max) as u16;
                return;
            }
        }
        if self.page == Page::Settings {
            self.move_settings_row(delta.signum());
            return;
        }
        if self.page == Page::ReleaseDetail {
            if layout.contains(layout.detail, x, y) {
                let step = 3_i32 * delta;
                let max = self.release_scroll_max as i32;
                self.release_scroll = (self.release_scroll as i32 + step).clamp(0, max) as u16;
            } else if layout.contains(layout.page_releases, x, y) && delta != 0 {
                self.move_release_asset_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Notifications {
            if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_notification_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Commits {
            if layout.contains(layout.detail, x, y) && delta != 0 {
                self.scroll_commit_message(3 * delta.signum());
            } else if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_commit_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Issues {
            if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_issue_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Tags {
            if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_tag_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::IssueDetail {
            if delta != 0 {
                self.issue_scroll_by(3 * delta.signum());
            }
            return;
        }
        if self.page == Page::Gists {
            if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_gist_selection(delta.signum());
            } else if delta != 0 {
                self.gist_scroll_by(3 * delta.signum());
            }
            return;
        }
        if self.page == Page::Compare {
            if layout.contains(layout.list, x, y) && delta != 0 {
                self.move_compare_selection(delta.signum());
            } else if delta != 0 {
                self.compare_scroll_by(3 * delta.signum());
            }
            return;
        }
        if self.page == Page::Files {
            if delta != 0 {
                self.file_scroll_by(3 * delta.signum());
            }
            return;
        }
        if self.page == Page::Network {
            if delta != 0 {
                self.move_network_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::LocalClones {
            if delta != 0 {
                self.move_local_clone_selection(delta.signum());
            }
            return;
        }
        if self.page == Page::Forks {
            if delta != 0 && layout.contains(layout.list, x, y) {
                self.move_forks_selection(delta.signum());
            }
            return;
        }
        if layout.contains(layout.list, x, y) {
            if delta != 0 {
                self.move_selection(delta.signum());
            }
        } else if layout.contains(layout.detail, x, y) {
            let step = 3_i32 * delta;
            let max = self.detail_scroll_max as i32;
            self.detail_scroll = (self.detail_scroll as i32 + step).clamp(0, max) as u16;
        }
    }

    // ---- Gist ----
    pub fn open_gists(&mut self) {
        if self.page == Page::Gists {
            self.fetch_gists(true);
            self.schedule_gist_detail(true);
            return;
        }
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.page = Page::Gists;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        if let Some(cached) = self.cache.load::<Vec<Gist>>("gists") {
            self.gists = cached.data;
            self.gists_fetched_at = Some(cached.fetched_at);
        }
        self.clamp_gist_selection();
        self.fetch_gists(false);
        self.schedule_gist_detail(false);
    }

    pub fn selected_gist(&self) -> Option<Gist> {
        self.gists.get(self.gist_selected).cloned()
    }

    fn clamp_gist_selection(&mut self) {
        self.gist_selected = self.gist_selected.min(self.gists.len().saturating_sub(1));
    }

    fn fetch_gists(&mut self, force: bool) {
        if self.gists_loading {
            return;
        }
        let fresh = self
            .gists_fetched_at
            .map(|at| now_epoch() - at <= self.config.detail_ttl_secs as i64)
            .unwrap_or(false);
        if !force && fresh && !self.gists.is_empty() {
            return;
        }
        self.gists_loading = true;
        if self.gists.is_empty() {
            self.set_status(StatusKind::Info, "人家正在搬 Gist 喵~...");
        }
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.gists();
            let _ = tx.send(Msg::Gists { result });
        });
    }

    fn schedule_gist_detail(&mut self, force: bool) {
        let Some(gist) = self.selected_gist() else {
            self.gist_detail = None;
            self.gist_detail_for = None;
            return;
        };
        let id = gist.id.clone();
        if self.gist_detail_for.as_deref() == Some(id.as_str()) && !force {
            return;
        }
        if self.gist_detail_loading.as_deref() == Some(id.as_str()) {
            return;
        }
        if self.gist_detail_for.as_deref() != Some(id.as_str()) {
            self.gist_detail = None;
            self.gist_file_selected = 0;
            self.gist_scroll = 0;
        }
        self.gist_detail_loading = Some(id.clone());
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.gist(&id);
            let _ = tx.send(Msg::GistDetail { id, result });
        });
    }

    pub fn select_gist(&mut self, index: usize) {
        if self.gists.is_empty() {
            return;
        }
        let next = index.min(self.gists.len() - 1);
        if next != self.gist_selected {
            self.gist_selected = next;
            self.gist_scroll = 0;
            self.schedule_gist_detail(false);
        }
    }

    pub fn move_gist_selection(&mut self, delta: i32) {
        if self.gists.is_empty() {
            return;
        }
        let next = (self.gist_selected as i32 + delta).clamp(0, self.gists.len() as i32 - 1);
        self.select_gist(next as usize);
    }

    fn gist_source(&self) -> Option<&Gist> {
        self.gist_detail
            .as_ref()
            .or_else(|| self.gists.get(self.gist_selected))
    }

    pub fn gist_file_names(&self) -> Vec<String> {
        self.gist_source().map(Gist::file_names).unwrap_or_default()
    }

    pub fn current_gist_file(&self) -> Option<crate::model::GistFile> {
        let names = self.gist_file_names();
        let name = names.get(self.gist_file_selected)?;
        self.gist_source()
            .and_then(|gist| gist.files.get(name).cloned())
    }

    pub fn cycle_gist_file(&mut self) {
        let count = self.gist_file_names().len();
        if count == 0 {
            return;
        }
        self.gist_file_selected = (self.gist_file_selected + 1) % count;
        self.gist_scroll = 0;
    }

    pub fn gist_scroll_by(&mut self, delta: i32) {
        self.gist_scroll =
            (self.gist_scroll as i32 + delta).clamp(0, self.gist_scroll_max as i32) as u16;
    }

    pub fn open_gist_browser(&mut self) {
        if let Some(gist) = self.gist_detail.clone().or_else(|| self.selected_gist()) {
            self.open_url(&gist.html_url);
        }
    }

    pub fn copy_gist_url(&mut self) {
        if let Some(gist) = self.gist_detail.clone().or_else(|| self.selected_gist()) {
            self.copy_text(&gist.html_url, "Gist 地址喵~");
        }
    }

    pub fn open_new_gist(&mut self) {
        if !self.client.token_present() {
            self.set_status(StatusKind::Info, "还没有登录 GitHub，建不了 Gist 哦喵~");
            return;
        }
        self.overlay = Some(Overlay::NewGist);
        self.gist_desc_input = TextInput::new("");
        self.gist_filename_input = TextInput::new("gistfile1.txt");
        self.gist_content_input = TextInput::new("");
        self.gist_field = GistField::Description;
        self.gist_public = false;
        self.gist_saving = false;
        self.gist_create_error = None;
    }

    fn active_gist_input(&mut self) -> &mut TextInput {
        match self.gist_field {
            GistField::Description => &mut self.gist_desc_input,
            GistField::Filename => &mut self.gist_filename_input,
            GistField::Content => &mut self.gist_content_input,
        }
    }

    fn next_gist_field(&mut self, forward: bool) {
        self.gist_field = match (self.gist_field, forward) {
            (GistField::Description, true) => GistField::Filename,
            (GistField::Filename, true) => GistField::Content,
            (GistField::Content, true) => GistField::Description,
            (GistField::Description, false) => GistField::Content,
            (GistField::Filename, false) => GistField::Description,
            (GistField::Content, false) => GistField::Filename,
        };
    }

    pub fn handle_new_gist_key(&mut self, key: KeyEvent) {
        if self.gist_saving {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.gist_create_error = None;
            }
            KeyCode::Tab => self.next_gist_field(true),
            KeyCode::BackTab => self.next_gist_field(false),
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.gist_public = !self.gist_public;
            }
            KeyCode::Enter => {
                if self.gist_field == GistField::Content {
                    self.gist_content_input.insert('\n');
                } else {
                    self.next_gist_field(true);
                }
            }
            KeyCode::Backspace => self.active_gist_input().backspace(),
            KeyCode::Delete => self.active_gist_input().delete(),
            KeyCode::Left => self.active_gist_input().left(),
            KeyCode::Right => self.active_gist_input().right(),
            KeyCode::Home => self.active_gist_input().home(),
            KeyCode::End => self.active_gist_input().end(),
            KeyCode::Char(ch) if !ch.is_control() => self.active_gist_input().insert(ch),
            _ => {}
        }
    }

    pub fn submit_new_gist(&mut self) {
        if self.gist_saving {
            return;
        }
        let filename = self.gist_filename_input.value.trim().to_string();
        let content = self.gist_content_input.value.clone();
        if filename.is_empty() {
            self.gist_field = GistField::Filename;
            self.gist_create_error = Some("文件名不能空着喵~".to_string());
            return;
        }
        if content.trim().is_empty() {
            self.gist_field = GistField::Content;
            self.gist_create_error = Some("内容不能空着喵~".to_string());
            return;
        }
        self.gist_saving = true;
        self.gist_create_error = None;
        self.set_status(StatusKind::Info, "正在把 Gist 送去 GitHub 喵~...");
        let description = self.gist_desc_input.value.clone();
        let public = self.gist_public;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.create_gist(&description, &filename, &content, public);
            let _ = tx.send(Msg::GistCreated { result });
        });
    }

    pub fn open_delete_gist(&mut self) {
        let Some(gist) = self.selected_gist() else {
            return;
        };
        self.gist_delete = Some(gist);
        self.gist_deleting = false;
        self.overlay = Some(Overlay::DeleteGist);
    }

    pub fn confirm_delete_gist(&mut self) {
        if self.gist_deleting {
            return;
        }
        let Some(gist) = self.gist_delete.clone() else {
            return;
        };
        self.gist_deleting = true;
        let id = gist.id.clone();
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.delete_gist(&id);
            let _ = tx.send(Msg::GistDeleted { id, result });
        });
    }

    // ---- 分支对比 / 新建合并请求 ----
    pub fn open_compare(&mut self) {
        let Some(repo) = self.context_repo() else {
            self.set_status(StatusKind::Info, "先挑一个仓库嘛喵~");
            return;
        };
        let name = repo.display_full_name();
        let changed = self
            .compare_repo
            .as_ref()
            .map(|current| current.display_full_name() != name)
            .unwrap_or(true);
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.compare_repo = Some(repo.clone());
        self.page = Page::Compare;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        if changed {
            self.compare_base = repo.default_branch.clone();
            self.compare_head =
                if self.tree_branch.is_empty() || self.tree_branch == self.compare_base {
                    repo.default_branch.clone()
                } else {
                    self.tree_branch.clone()
                };
            self.compare_result = None;
            self.compare_error = None;
            self.compare_selected = 0;
            self.compare_scroll = 0;
            self.compare_fetched_for = None;
            self.compare_view = CompareView::Commits;
            self.pull_created = None;
        }
        self.branch_pick_side = None;
        if self.branches.is_empty() {
            self.load_branches_cache(&repo);
        }
        self.fetch_branches(false);
        self.fetch_compare();
    }

    pub fn fetch_compare(&mut self) {
        if self.compare_loading {
            return;
        }
        let Some(repo) = self.compare_repo.clone() else {
            return;
        };
        let base = self.compare_base.trim().to_string();
        let head = self.compare_head.trim().to_string();
        if base.is_empty() || head.is_empty() {
            self.set_status(StatusKind::Info, "先选好 base 和 head 分支嘛喵~");
            return;
        }
        let name = repo.display_full_name();
        let private = repo.private;
        self.compare_loading = true;
        self.compare_error = None;
        self.set_status(StatusKind::Info, "人家正在比较这两个分支喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        let sent_base = base.clone();
        let sent_head = head.clone();
        std::thread::spawn(move || {
            let result = client.compare(&name, &sent_base, &sent_head, private);
            let _ = tx.send(Msg::Compare {
                name,
                base: sent_base,
                head: sent_head,
                result,
            });
        });
    }

    pub fn compare_row_count(&self) -> usize {
        let Some(result) = self.compare_result.as_ref() else {
            return 0;
        };
        match self.compare_view {
            CompareView::Commits => result.commits.len(),
            CompareView::Files => result.files.len(),
        }
    }

    pub fn move_compare_selection(&mut self, delta: i32) {
        let count = self.compare_row_count();
        if count == 0 {
            self.compare_selected = 0;
            return;
        }
        self.compare_selected =
            (self.compare_selected as i32 + delta).clamp(0, count as i32 - 1) as usize;
        self.compare_scroll = 0;
    }

    pub fn select_compare_row(&mut self, index: usize) {
        let count = self.compare_row_count();
        if count == 0 {
            return;
        }
        self.compare_selected = index.min(count - 1);
        self.compare_scroll = 0;
    }

    pub fn toggle_compare_view(&mut self) {
        self.compare_view = match self.compare_view {
            CompareView::Commits => CompareView::Files,
            CompareView::Files => CompareView::Commits,
        };
        self.compare_selected = 0;
        self.compare_scroll = 0;
    }

    pub fn compare_scroll_by(&mut self, delta: i32) {
        self.compare_scroll =
            (self.compare_scroll as i32 + delta).clamp(0, self.compare_scroll_max as i32) as u16;
    }

    pub fn focus_compare_side(&mut self, side: CompareSide) {
        self.compare_focus = side;
    }

    pub fn open_compare_branches(&mut self, side: CompareSide) {
        let Some(repo) = self.compare_repo.clone() else {
            return;
        };
        self.compare_focus = side;
        self.branch_filter = TextInput::new("");
        self.branch_filter_focus = false;
        let name = repo.display_full_name();
        let changed = self
            .branch_repo
            .as_ref()
            .map(|cur| cur.display_full_name() != name)
            .unwrap_or(true);
        if changed || self.branches.is_empty() {
            self.load_branches_cache(&repo);
        }
        let current = match side {
            CompareSide::Base => self.compare_base.clone(),
            CompareSide::Head => self.compare_head.clone(),
        };
        self.locate_branch(&current);
        self.branch_pick_side = Some(side);
        self.branch_repo = Some(repo);
        self.branch_return = Page::Compare;
        self.page = Page::Branches;
        self.fetch_branches(false);
    }

    pub fn set_compare_branch(&mut self, side: CompareSide, branch: String) {
        if branch.is_empty() {
            return;
        }
        self.close_branches_page();
        match side {
            CompareSide::Base => self.compare_base = branch,
            CompareSide::Head => self.compare_head = branch,
        }
        self.compare_result = None;
        self.compare_error = None;
        self.compare_fetched_for = None;
        self.compare_selected = 0;
        self.fetch_compare();
    }

    pub fn start_new_pull(&mut self) {
        if self.compare_repo.is_none() {
            return;
        }
        if self.compare_base.trim().is_empty() || self.compare_head.trim().is_empty() {
            self.set_status(StatusKind::Info, "先选好 base 和 head 分支嘛喵~");
            return;
        }
        if self.compare_base == self.compare_head {
            self.set_status(
                StatusKind::Info,
                "base 和 head 是同一个分支，没法建合并请求喵~",
            );
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Info, "还没有登录 GitHub，建不了合并请求哦喵~");
            return;
        }
        self.overlay = Some(Overlay::NewPull);
        let title = self
            .compare_result
            .as_ref()
            .and_then(|result| result.commits.last())
            .map(|commit| commit.summary().to_string())
            .filter(|summary| !summary.is_empty())
            .unwrap_or_else(|| format!("合并 {} 到 {}", self.compare_head, self.compare_base));
        self.pull_title = TextInput::new(title);
        self.pull_body = TextInput::new("");
        self.pull_draft = false;
        self.pull_field = PullField::Title;
        self.pull_saving = false;
        self.pull_error = None;
    }

    pub fn handle_new_pull_key(&mut self, key: KeyEvent) {
        if self.pull_saving {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.pull_error = None;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.pull_field = match self.pull_field {
                    PullField::Title => PullField::Body,
                    PullField::Body => PullField::Title,
                };
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.pull_draft = !self.pull_draft;
            }
            KeyCode::Enter => {
                if self.pull_field == PullField::Body {
                    self.pull_body.insert('\n');
                } else {
                    self.pull_field = PullField::Body;
                }
            }
            KeyCode::Backspace => {
                if self.pull_field == PullField::Title {
                    self.pull_title.backspace();
                } else {
                    self.pull_body.backspace();
                }
            }
            KeyCode::Delete => {
                if self.pull_field == PullField::Title {
                    self.pull_title.delete();
                } else {
                    self.pull_body.delete();
                }
            }
            KeyCode::Left => {
                if self.pull_field == PullField::Title {
                    self.pull_title.left();
                } else {
                    self.pull_body.left();
                }
            }
            KeyCode::Right => {
                if self.pull_field == PullField::Title {
                    self.pull_title.right();
                } else {
                    self.pull_body.right();
                }
            }
            KeyCode::Home => {
                if self.pull_field == PullField::Title {
                    self.pull_title.home();
                } else {
                    self.pull_body.home();
                }
            }
            KeyCode::End => {
                if self.pull_field == PullField::Title {
                    self.pull_title.end();
                } else {
                    self.pull_body.end();
                }
            }
            KeyCode::Char(ch) if !ch.is_control() => {
                if self.pull_field == PullField::Title {
                    self.pull_title.insert(ch);
                } else {
                    self.pull_body.insert(ch);
                }
            }
            _ => {}
        }
    }

    pub fn submit_new_pull(&mut self) {
        if self.pull_saving {
            return;
        }
        let Some(repo) = self.compare_repo.clone() else {
            return;
        };
        let title = self.pull_title.value.trim().to_string();
        if title.is_empty() {
            self.pull_field = PullField::Title;
            self.pull_error = Some("标题不能空着喵~".to_string());
            return;
        }
        let body = self.pull_body.value.clone();
        let base = self.compare_base.clone();
        let head = self.compare_head.clone();
        let draft = self.pull_draft;
        let name = repo.display_full_name();
        self.pull_saving = true;
        self.pull_error = None;
        self.set_status(StatusKind::Info, "正在把合并请求送去 GitHub 喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.create_pull_request(&name, &title, &body, &head, &base, draft);
            let _ = tx.send(Msg::PullCreated { name, result });
        });
    }

    // ---- 文件预览 ----
    pub fn open_file(&mut self, path: &str) {
        let Some(repo) = self.page_repo.clone().or_else(|| self.selected_repo()) else {
            return;
        };
        if !self.tree_search.value.trim().is_empty() {
            self.clear_tree_search();
        }
        let branch = if self.tree_branch.trim().is_empty() {
            repo.default_branch.clone()
        } else {
            self.tree_branch.clone()
        };
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.file_repo = Some(repo);
        self.file_path = path.trim_start_matches('/').to_string();
        self.file_branch = if branch.is_empty() {
            "main".to_string()
        } else {
            branch
        };
        self.file_view = None;
        self.file_error = None;
        self.file_loading = None;
        self.file_scroll = 0;
        self.file_h_scroll = 0;
        self.file_markdown = self.file_path_is_markdown();
        self.file_md_search = TextInput::new("");
        self.file_md_search_focus = false;
        self.file_md_matches.clear();
        self.file_md_match_index = 0;
        self.page = Page::Files;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.fetch_file_content();
    }

    fn fetch_file_content(&mut self) {
        let Some(repo) = self.file_repo.clone() else {
            return;
        };
        if self.file_loading.as_deref() == Some(self.file_path.as_str()) {
            return;
        }
        let name = repo.display_full_name();
        let path = self.file_path.clone();
        let branch = self.file_branch.clone();
        let private = repo.private;
        self.file_loading = Some(path.clone());
        self.file_error = None;
        self.set_status(
            StatusKind::Info,
            &format!("人家正在读 {} 喵~...", format::clean_text(&path)),
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.file_content(&name, &path, &branch, private);
            let _ = tx.send(Msg::FileContent {
                name,
                path,
                branch,
                result,
            });
        });
    }

    pub fn refresh_file(&mut self) {
        self.fetch_file_content();
    }

    /// 路径是不是 markdown 小本本喵~
    pub fn file_path_is_markdown(&self) -> bool {
        let lower = self.file_path.to_ascii_lowercase();
        lower.ends_with(".md") || lower.ends_with(".markdown")
    }

    pub fn toggle_file_markdown(&mut self) {
        if !self.file_path_is_markdown() {
            self.set_status(StatusKind::Info, "只有 .md / .markdown 才能渲染喵~");
            return;
        }
        self.file_markdown = !self.file_markdown;
        self.file_scroll = 0;
        self.file_h_scroll = 0;
        self.file_md_matches.clear();
        self.file_md_match_index = 0;
        self.set_status(
            StatusKind::Info,
            if self.file_markdown {
                "渲染模式打开啦，按 / 可以搜正文喵~"
            } else {
                "切回源码模式啦喵~"
            },
        );
    }

    pub fn focus_file_md_search(&mut self) {
        if !self.file_markdown || !self.file_path_is_markdown() {
            self.set_status(StatusKind::Info, "先让 markdown 用渲染模式打开喵~");
            return;
        }
        self.search_focus = false;
        self.list_filter_focus = false;
        self.file_md_search_focus = true;
    }

    /// 重新数一数正文里哪些行命中搜索词喵~
    pub fn recompute_file_md_matches(&mut self) {
        self.file_md_matches.clear();
        let query = self.file_md_search.value.trim().to_lowercase();
        if query.is_empty() {
            self.file_md_match_index = 0;
            return;
        }
        let Some(file) = self.file_view.as_ref() else {
            return;
        };
        let width = self.file_md_width.max(20);
        let theme = self.theme.clone();
        let sha = file.sha.clone();
        let path = file.path.clone();
        let matches: Vec<u16> = if let Some(cache) = self.file_render_cache.as_ref().filter(|cache| {
            cache.markdown
                && cache.path == path
                && cache.sha == sha
                && cache.width == width
                && cache.flavor == theme.flavor
        }) {
            cache
                .lines
                .iter()
                .enumerate()
                .filter(|(_, line)| {
                    line.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect::<String>()
                        .to_lowercase()
                        .contains(&query)
                })
                .map(|(index, _)| index as u16)
                .collect()
        } else {
            let lines = crate::ui::markdown_lines(&file.content, width, &theme);
            lines
                .iter()
                .enumerate()
                .filter(|(_, line)| {
                    line.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect::<String>()
                        .to_lowercase()
                        .contains(&query)
                })
                .map(|(index, _)| index as u16)
                .collect()
        };
        self.file_md_matches = matches;
        if self.file_md_match_index >= self.file_md_matches.len() {
            self.file_md_match_index = 0;
        }
    }

    pub fn move_file_md_match(&mut self, delta: i32) {
        if self.file_md_matches.is_empty() {
            if !self.file_md_search.value.trim().is_empty() {
                self.set_status(StatusKind::Info, "没有找到匹配的内容喵~");
            }
            return;
        }
        let len = self.file_md_matches.len() as i32;
        let next = (self.file_md_match_index as i32 + delta).rem_euclid(len);
        self.file_md_match_index = next as usize;
        self.scroll_to_file_md_match();
    }

    fn scroll_to_file_md_match(&mut self) {
        let Some(line) = self.file_md_matches.get(self.file_md_match_index).copied() else {
            return;
        };
        let viewport = self.file_md_viewport.max(1);
        self.file_scroll = line.saturating_sub((viewport / 2) as u16);
        self.file_scroll = self.file_scroll.min(self.file_scroll_max);
    }

    pub fn file_scroll_by(&mut self, delta: i32) {
        self.file_scroll =
            (self.file_scroll as i32 + delta).clamp(0, self.file_scroll_max as i32) as u16;
    }

    pub fn file_scroll_x(&mut self, delta: i32) {
        self.file_h_scroll =
            (self.file_h_scroll as i32 + delta).clamp(0, self.file_h_max as i32) as u16;
    }

    pub fn toggle_file_wrap(&mut self) {
        self.file_wrap = !self.file_wrap;
        self.file_scroll = 0;
        self.file_h_scroll = 0;
        self.set_status(
            StatusKind::Info,
            if self.file_wrap {
                "自动换行打开啦喵~"
            } else {
                "自动换行关掉啦，用 h/l 横着看喵~"
            },
        );
    }

    pub fn copy_file_path(&mut self) {
        if !self.file_path.is_empty() {
            let path = self.file_path.clone();
            self.copy_text(&path, "文件路径喵~");
        }
    }

    pub fn download_file(&mut self) {
        let Some(repo) = self.file_repo.clone() else {
            return;
        };
        let Some(file) = self.file_view.clone() else {
            return;
        };
        let Some(url) = file.download_url.clone() else {
            self.set_status(StatusKind::Error, "这个文件没有下载地址喵~");
            return;
        };
        let filename = file
            .path
            .rsplit('/')
            .next()
            .unwrap_or("download.bin")
            .to_string();
        self.start_download(
            format!("文件 {} 喵~", format::clean_text(&file.path)),
            url,
            repo.private,
            Some(file.size),
            filename,
            repo.display_full_name(),
        );
    }

    pub fn open_file_browser(&mut self) {
        let Some(file) = self.file_view.as_ref() else {
            return;
        };
        let url = file.html_url.clone();
        self.open_url(&url);
    }

    // ---- 社交网络 ----
    pub fn open_network(&mut self, login: Option<String>) {
        self.open_network_at(login, None);
    }

    pub fn open_network_tab(&mut self, tab: NetworkTab) {
        let login = if self.page == Page::Profile {
            self.profile_login.clone()
        } else {
            self.login
                .clone()
                .or_else(|| self.user.as_ref().map(|user| user.login.clone()))
        };
        self.open_network_at(login, Some(tab));
    }

    fn open_network_at(&mut self, login: Option<String>, tab: Option<NetworkTab>) {
        if self.settings_only {
            return;
        }
        let login = login
            .or_else(|| {
                (self.page == Page::Profile)
                    .then(|| self.profile_login.clone())
                    .flatten()
            })
            .or_else(|| self.login.clone());
        let Some(login) = login else {
            self.set_status(StatusKind::Info, "还没有登录，也不知道要看谁的朋友圈喵~");
            return;
        };
        let changed = self.network_login.as_deref() != Some(login.as_str());
        self.return_page = return_page_when_opening(self.page, self.return_page);
        self.network_login = Some(login);
        self.page = Page::Network;
        if changed {
            self.network_tab = tab.unwrap_or(NetworkTab::Followers);
            self.network_loading = None;
            self.network_users.clear();
            self.network_orgs.clear();
            self.network_selected = 0;
            self.network_following = None;
            self.network_known_following.clear();
            self.network_details.clear();
        } else if let Some(tab) = tab {
            self.set_network_tab(tab);
        }
        self.fetch_network(false);
    }

    fn fetch_network(&mut self, force: bool) {
        let Some(login) = self.network_login.clone() else {
            return;
        };
        let tab = self.network_tab;
        if self.network_loading == Some(tab) {
            return;
        }
        if !force {
            let populated = match tab {
                NetworkTab::Orgs => !self.network_orgs.is_empty(),
                _ => !self.network_users.is_empty(),
            };
            if populated {
                return;
            }
        }
        self.network_loading = Some(tab);
        let tx = self.tx.clone();
        let client = self.client.clone();
        match tab {
            NetworkTab::Orgs => {
                std::thread::spawn(move || {
                    let result = client.organizations(&login);
                    let _ = tx.send(Msg::NetworkOrgs { login, result });
                });
            }
            NetworkTab::Followers | NetworkTab::Following => {
                let sent_login = login.clone();
                std::thread::spawn(move || {
                    let result = match tab {
                        NetworkTab::Followers => client.followers(&sent_login),
                        _ => client.following(&sent_login),
                    };
                    let _ = tx.send(Msg::NetworkUsers {
                        login: sent_login,
                        tab,
                        result,
                    });
                });
            }
        }
    }

    pub fn set_network_tab(&mut self, tab: NetworkTab) {
        if self.network_tab == tab {
            return;
        }
        let previous = self.network_tab;
        self.network_tab = tab;
        self.network_selected = 0;
        self.network_following = None;
        let users_swapped = matches!(previous, NetworkTab::Followers | NetworkTab::Following)
            && matches!(tab, NetworkTab::Followers | NetworkTab::Following);
        self.fetch_network(users_swapped);
    }

    pub fn cycle_network_tab(&mut self) {
        self.set_network_tab(self.network_tab.next());
    }

    pub fn network_row_count(&self) -> usize {
        match self.network_tab {
            NetworkTab::Orgs => self.network_orgs.len(),
            _ => self.network_users.len(),
        }
    }

    pub fn move_network_selection(&mut self, delta: i32) {
        let count = self.network_row_count();
        if count == 0 {
            self.network_selected = 0;
            return;
        }
        let next = (self.network_selected as i32 + delta).clamp(0, count as i32 - 1);
        if next as usize != self.network_selected {
            self.network_selected = next as usize;
            self.network_following = None;
        }
    }

    pub fn select_network_row(&mut self, index: usize) {
        let count = self.network_row_count();
        if count == 0 {
            return;
        }
        let next = index.min(count - 1);
        if next != self.network_selected {
            self.network_selected = next;
            self.network_following = None;
        }
    }

    pub fn selected_network_login(&self) -> Option<String> {
        match self.network_tab {
            NetworkTab::Orgs => self
                .network_orgs
                .get(self.network_selected)
                .map(|org| org.login.clone()),
            _ => self
                .network_users
                .get(self.network_selected)
                .map(|user| user.login.clone()),
        }
        .filter(|login| !login.is_empty())
    }

    pub fn open_selected_network_profile(&mut self) {
        if let Some(login) = self.selected_network_login() {
            self.open_user_profile(login);
        }
    }

    pub fn open_selected_network_browser(&mut self) {
        let login = self.selected_network_login();
        let url = match self.network_tab {
            NetworkTab::Orgs => self
                .network_orgs
                .get(self.network_selected)
                .map(|org| org.html_url.clone()),
            _ => self
                .network_users
                .get(self.network_selected)
                .map(|user| user.html_url.clone()),
        };
        if let Some(url) = url.filter(|url| !url.is_empty()) {
            self.open_url(&url);
        } else if let Some(login) = login {
            self.open_url(&format!("https://github.com/{login}"));
        }
    }

    pub fn toggle_follow(&mut self) {
        if self.network_tab == NetworkTab::Orgs {
            self.set_status(StatusKind::Info, "组织不能关注喵~");
            return;
        }
        let Some(login) = self.selected_network_login() else {
            self.set_status(StatusKind::Info, "先挑一个用户嘛喵~");
            return;
        };
        if self.network_follow_loading.is_some() {
            return;
        }
        let following = self.network_following.or_else(|| {
            self.network_known_following
                .contains(&login)
                .then_some(true)
        });
        if let Some(following) = following {
            self.apply_follow(login, !following);
            return;
        }
        self.network_follow_loading = Some(login.clone());
        self.set_status(StatusKind::Info, "人家正在看你们的关注关系喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.is_following(&login);
            let _ = tx.send(Msg::FollowChecked { login, result });
        });
    }

    pub fn apply_follow(&mut self, login: String, following: bool) {
        self.network_follow_loading = Some(login.clone());
        self.set_status(
            StatusKind::Info,
            if following {
                "正在关注喵~..."
            } else {
                "正在取消关注喵~..."
            },
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.set_following(&login, following);
            let _ = tx.send(Msg::FollowToggled {
                login,
                following,
                result,
            });
        });
    }

    pub fn toggle_profile_follow(&mut self) {
        let Some(login) = self.profile_login.clone() else {
            self.set_status(StatusKind::Info, "还没有打开任何人的主页喵~");
            return;
        };
        if self.login.as_deref() == Some(login.as_str()) {
            self.set_status(StatusKind::Info, "这是你自己的主页，不能关注自己喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Error, "还没登录呢，人家关注不了哦喵~");
            return;
        }
        if self.profile_follow_loading.is_some() {
            return;
        }
        if let Some(following) = self.profile_following {
            self.apply_profile_follow(login, !following);
            return;
        }
        self.profile_follow_loading = Some(login.clone());
        self.set_status(StatusKind::Info, "人家正在看你们的关注关系喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.is_following(&login);
            let _ = tx.send(Msg::ProfileFollowChecked { login, result });
        });
    }

    fn apply_profile_follow(&mut self, login: String, following: bool) {
        self.profile_follow_loading = Some(login.clone());
        self.set_status(
            StatusKind::Info,
            if following {
                "正在关注喵~..."
            } else {
                "正在取消关注喵~..."
            },
        );
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.set_following(&login, following);
            let _ = tx.send(Msg::ProfileFollowToggled {
                login,
                following,
                result,
            });
        });
    }

    // ---- 议题详情 / 评论 ----
    pub fn open_issue_detail(&mut self) {
        let Some(issue) = self.selected_issue() else {
            self.set_status(StatusKind::Info, "先挑一个议题嘛喵~");
            return;
        };
        if self.issue_repo.is_none() {
            self.set_status(StatusKind::Info, "先打开一个仓库的议题页嘛喵~");
            return;
        }
        self.open_issue_detail_at(issue);
    }

    fn open_issue_detail_at(&mut self, issue: Issue) {
        self.return_page = if self.page == Page::Issues {
            Page::Issues
        } else {
            return_page_when_opening(self.page, self.return_page)
        };
        self.page = Page::IssueDetail;
        self.search_focus = false;
        self.list_filter_focus = false;
        self.release_filter_focus = false;
        self.readme_fullscreen = false;
        self.tree_fullscreen = false;
        self.releases_fullscreen = false;
        self.issue_open_number = Some(issue.number);
        self.issue_open = Some(issue.clone());
        self.issue_comments.clear();
        self.issue_timeline.clear();
        self.issue_pr_files.clear();
        self.issue_pr_files_fetched_at = None;
        self.issue_comment_input = TextInput::new("");
        self.issue_comment_focus = false;
        self.issue_comment_saving = false;
        self.issue_action_loading = false;
        self.issue_scroll = 0;
        self.issue_pr_files_scroll = 0;
        self.load_issue_detail_cache();
        self.fetch_issue_detail(false);
        self.fetch_issue_comments(false);
        self.fetch_issue_timeline(false);
        if issue.is_pull_request() {
            self.fetch_pull_files(false);
        }
    }

    // 先把缓存摊开给主人看，网络结果回来再悄悄替换喵~
    fn load_issue_detail_cache(&mut self) {
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        let name = repo.display_full_name();
        if let Some(cached) = self
            .cache
            .load::<Issue>(&issue_detail_cache_key(&name, number))
        {
            self.issue_open = Some(cached.data);
        }
        if let Some(cached) = self
            .cache
            .load::<Vec<IssueComment>>(&issue_comments_cache_key(&name, number))
        {
            self.issue_comments = cached.data;
        }
        if let Some(cached) = self
            .cache
            .load::<Vec<IssueTimelineEvent>>(&issue_timeline_cache_key(&name, number))
        {
            self.issue_timeline = cached.data;
        }
        if let Some(cached) = self
            .cache
            .load::<Vec<PullFile>>(&pull_files_cache_key(&name, number))
        {
            self.issue_pr_files = cached.data;
            self.issue_pr_files_fetched_at = Some(cached.fetched_at);
        }
    }

    fn fetch_issue_detail(&mut self, force: bool) {
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        if self.issue_detail_loading == Some(number) {
            return;
        }
        let name = repo.display_full_name();
        if !force
            && let Some(cached) = self
                .cache
                .load::<Issue>(&issue_detail_cache_key(&name, number))
            && cached.is_fresh(self.config.detail_ttl_secs)
        {
            self.issue_open = Some(cached.data);
            return;
        }
        self.issue_detail_loading = Some(number);
        let private = repo.private;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.issue_detail(&name, number, private);
            let _ = tx.send(Msg::IssueDetail {
                name,
                number,
                result,
            });
        });
    }

    fn fetch_issue_comments(&mut self, force: bool) {
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        if self.issue_comments_loading == Some(number) {
            return;
        }
        let name = repo.display_full_name();
        if !force
            && let Some(cached) = self
                .cache
                .load::<Vec<IssueComment>>(&issue_comments_cache_key(&name, number))
            && cached.is_fresh(self.config.detail_ttl_secs)
        {
            self.issue_comments = cached.data;
            return;
        }
        self.issue_comments_loading = Some(number);
        let private = repo.private;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.issue_comments(&name, number, private);
            let _ = tx.send(Msg::IssueComments {
                name,
                number,
                result,
            });
        });
    }

    fn fetch_issue_timeline(&mut self, force: bool) {
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        if self.issue_timeline_loading == Some(number) {
            return;
        }
        let name = repo.display_full_name();
        if !force
            && let Some(cached) = self
                .cache
                .load::<Vec<IssueTimelineEvent>>(&issue_timeline_cache_key(&name, number))
            && cached.is_fresh(self.config.detail_ttl_secs)
        {
            self.issue_timeline = cached.data;
            return;
        }
        self.issue_timeline_loading = Some(number);
        let private = repo.private;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.issue_timeline(&name, number, private);
            let _ = tx.send(Msg::IssueTimeline {
                name,
                number,
                result,
            });
        });
    }

    fn fetch_pull_files(&mut self, force: bool) {
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        if self.issue_pr_files_loading == Some(number) {
            return;
        }
        let name = repo.display_full_name();
        // PR 文件比较重，缓存还没过期就先用缓存喵~
        if !force
            && let Some(cached) = self
                .cache
                .load::<Vec<PullFile>>(&pull_files_cache_key(&name, number))
            && cached.is_fresh(self.config.detail_ttl_secs)
        {
            self.issue_pr_files = cached.data;
            self.issue_pr_files_fetched_at = Some(cached.fetched_at);
            return;
        }
        self.issue_pr_files_loading = Some(number);
        let private = repo.private;
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.pull_files(&name, number, private);
            let _ = tx.send(Msg::PullFiles {
                name,
                number,
                result,
            });
        });
    }

    pub fn refresh_issue_detail(&mut self) {
        self.fetch_issue_detail(true);
        self.fetch_issue_comments(true);
        self.fetch_issue_timeline(true);
        if self.issue_open.as_ref().is_some_and(Issue::is_pull_request) {
            self.fetch_pull_files(true);
        }
    }

    pub fn issue_scroll_by(&mut self, delta: i32) {
        self.issue_scroll =
            (self.issue_scroll as i32 + delta).clamp(0, self.issue_scroll_max as i32) as u16;
    }

    pub fn start_issue_comment(&mut self) {
        self.issue_comment_focus = true;
    }

    pub fn submit_issue_comment(&mut self) {
        if self.issue_comment_saving {
            return;
        }
        let body = self.issue_comment_input.value.trim().to_string();
        if body.is_empty() {
            self.set_status(StatusKind::Info, "评论还空着喵~先写点什么嘛喵~");
            return;
        }
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        let name = repo.display_full_name();
        self.issue_comment_saving = true;
        self.set_status(StatusKind::Info, "正在把评论送给 GitHub 喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.create_issue_comment(&name, number, &body);
            let _ = tx.send(Msg::IssueCommentCreated {
                name,
                number,
                result,
            });
        });
    }

    pub fn toggle_issue_state(&mut self) {
        if self.issue_action_loading {
            return;
        }
        let Some(issue) = self.issue_open.clone() else {
            return;
        };
        if issue.is_merged() {
            self.set_status(StatusKind::Info, "已经合并的合并请求改不了状态喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Info, "还没有登录 GitHub，改不了议题状态哦喵~");
            return;
        }
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        let state = if issue.state == "open" {
            "closed"
        } else {
            "open"
        };
        let name = repo.display_full_name();
        self.issue_action_loading = true;
        self.set_status(StatusKind::Info, "正在改议题状态喵~...");
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.set_issue_state(&name, number, state);
            let _ = tx.send(Msg::IssueStateChanged {
                name,
                number,
                result,
            });
        });
    }

    pub fn open_merge_confirm(&mut self) {
        let Some(issue) = self.issue_open.as_ref() else {
            return;
        };
        if !issue.is_pull_request() {
            self.set_status(StatusKind::Info, "这是议题不是合并请求喵~");
            return;
        }
        if issue.is_merged() || issue.state != "open" {
            self.set_status(StatusKind::Info, "这个合并请求已经结束啦喵~");
            return;
        }
        if !self.client.token_present() {
            self.set_status(StatusKind::Info, "还没有登录 GitHub，合并不了喵~");
            return;
        }
        self.overlay = Some(Overlay::MergePr);
    }

    pub fn confirm_merge_pull(&mut self) {
        if self.issue_action_loading {
            return;
        }
        let (Some(repo), Some(number)) = (self.issue_repo.clone(), self.issue_open_number) else {
            return;
        };
        self.overlay = None;
        self.issue_action_loading = true;
        self.set_status(StatusKind::Info, "正在合并喵~...");
        let name = repo.display_full_name();
        let tx = self.tx.clone();
        let client = self.client.clone();
        std::thread::spawn(move || {
            let result = client.merge_pull(&name, number);
            let _ = tx.send(Msg::PullMerged {
                name,
                number,
                result,
            });
        });
    }

    pub fn open_issue_browser(&mut self) {
        if let Some(issue) = self.issue_open.as_ref() {
            self.open_url(&issue.html_url.clone());
        }
    }

    pub fn handle_issue_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.go_back(),
            KeyCode::Char('q') => self.quit(),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('c') | KeyCode::Enter => self.start_issue_comment(),
            KeyCode::Char('x') => self.toggle_issue_state(),
            KeyCode::Char('M') => self.open_merge_confirm(),
            KeyCode::Char('o') => self.open_issue_browser(),
            KeyCode::Char('r') => self.refresh_issue_detail(),
            KeyCode::Up | KeyCode::Char('k') => self.issue_scroll_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.issue_scroll_by(1),
            KeyCode::PageUp => self.issue_scroll_by(-10),
            KeyCode::PageDown => self.issue_scroll_by(10),
            KeyCode::Home | KeyCode::Char('g') => self.issue_scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.issue_scroll = self.issue_scroll_max,
            _ => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != crossterm::event::KeyEventKind::Press
            && key.kind != crossterm::event::KeyEventKind::Repeat
        {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            self.quit();
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('s') | KeyCode::Char('S'))
        {
            if self.overlay == Some(Overlay::NewIssue) {
                self.submit_new_issue();
            } else if self.overlay == Some(Overlay::NewGist) {
                self.submit_new_gist();
            } else if self.overlay == Some(Overlay::NewPull) {
                self.submit_new_pull();
            } else if self.overlay == Some(Overlay::EditRepo) {
                self.save_repo_edit();
            } else if self.overlay == Some(Overlay::PublishRelease) {
                self.submit_release();
            } else if self.overlay == Some(Overlay::LocalClone) {
                self.confirm_local_clone();
            } else if self.page == Page::IssueDetail && self.issue_comment_focus {
                self.submit_issue_comment();
            } else {
                if self.editing_proxy {
                    self.commit_proxy_edit();
                }
                if self.editing_download_dir {
                    self.commit_download_dir_edit();
                }
                if self.editing_clone_dir {
                    self.commit_clone_dir_edit();
                }
                if self.editing_local_clone_dir {
                    self.commit_local_clone_dir_edit();
                }
                self.save_config(true);
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('k') | KeyCode::Char('K'))
        {
            self.open_palette();
            return;
        }
        if self.overlay == Some(Overlay::Help) {
            self.handle_help_key(key);
            return;
        }
        if self.overlay == Some(Overlay::Palette) {
            match key.code {
                KeyCode::Esc => self.overlay = None,
                KeyCode::Enter => self.activate_palette(),
                KeyCode::Up => self.move_palette_selection(-1),
                KeyCode::Down => self.move_palette_selection(1),
                KeyCode::PageUp => self.move_palette_selection(-5),
                KeyCode::PageDown => self.move_palette_selection(5),
                KeyCode::Home => self.palette_selected = 0,
                KeyCode::End => {
                    self.palette_selected = self.palette_filtered().len().saturating_sub(1);
                }
                KeyCode::Backspace => {
                    self.palette_input.backspace();
                    self.palette_selected = 0;
                }
                KeyCode::Delete => {
                    self.palette_input.delete();
                    self.palette_selected = 0;
                }
                KeyCode::Left => self.palette_input.left(),
                KeyCode::Right => self.palette_input.right(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.palette_input = TextInput::new("");
                    self.palette_selected = 0;
                }
                KeyCode::Char(ch) => {
                    self.palette_input.insert(ch);
                    self.palette_selected = 0;
                }
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::Themes) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('T') => self.overlay = None,
                KeyCode::Up | KeyCode::Char('k') => self.move_theme_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_theme_selection(1),
                KeyCode::Home | KeyCode::Char('g') => self.theme_selected = 0,
                KeyCode::End | KeyCode::Char('G') => {
                    self.theme_selected = self.themes.len().saturating_sub(1);
                }
                KeyCode::Enter => self.choose_theme_selection(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::NewIssue) {
            self.handle_new_issue_key(key);
            return;
        }
        if self.overlay == Some(Overlay::EditRepo) {
            self.handle_repo_edit_key(key);
            return;
        }
        if self.overlay == Some(Overlay::PublishRelease) {
            self.handle_release_key(key);
            return;
        }
        if self.overlay == Some(Overlay::NotificationDetail) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {
                    self.overlay = None;
                }
                KeyCode::Char('o') => self.open_selected_notification(),
                KeyCode::Char('m') => {
                    self.overlay = None;
                    self.mark_selected_notification_read();
                }
                _ => {}
            }
            return;
        }
        if self.page == Page::CommitFile {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => self.close_commit_file_page(),
                KeyCode::Up | KeyCode::Char('k') => self.commit_file_scroll_by(-1),
                KeyCode::Down | KeyCode::Char('j') => self.commit_file_scroll_by(1),
                KeyCode::PageUp => self.commit_file_scroll_by(-10),
                KeyCode::PageDown => self.commit_file_scroll_by(10),
                KeyCode::Home | KeyCode::Char('g') => self.commit_file_scroll = 0,
                KeyCode::End | KeyCode::Char('G') => {
                    self.commit_file_scroll = self.commit_file_scroll_max;
                }
                KeyCode::Char('[') => self.switch_commit_file(-1),
                KeyCode::Char(']') => self.switch_commit_file(1),
                KeyCode::Char('o') => self.open_selected_commit(),
                KeyCode::Char('r') => self.refresh_current(),
                KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
                _ => {}
            }
            return;
        }
        if self.page == Page::CommitDetail {
            match key.code {
                KeyCode::Esc => self.close_commit_detail(),
                KeyCode::Char('q') => self.quit(),
                KeyCode::Tab | KeyCode::BackTab => {
                    let has_files = self
                        .selected_commit_detail()
                        .is_some_and(|detail| !detail.files.is_empty());
                    self.commit_detail_focus_files = has_files && !self.commit_detail_focus_files;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(-1);
                    } else {
                        self.scroll_commit_message(-1);
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(1);
                    } else {
                        self.scroll_commit_message(1);
                    }
                }
                KeyCode::PageUp => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(-5);
                    } else {
                        self.scroll_commit_message(-10);
                    }
                }
                KeyCode::PageDown => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(5);
                    } else {
                        self.scroll_commit_message(10);
                    }
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(-9999);
                    } else {
                        self.commit_scroll = 0;
                    }
                }
                KeyCode::End | KeyCode::Char('G') => {
                    if self.commit_detail_focus_files {
                        self.move_commit_view_file(9999);
                    } else {
                        self.commit_scroll = self.commit_scroll_max;
                    }
                }
                KeyCode::Enter => self.open_commit_view_file(),
                KeyCode::Char('o') => self.open_selected_commit(),
                KeyCode::Char('y') => self.copy_commit_sha(),
                KeyCode::Char('r') => self.refresh_current(),
                KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::RunWorkflow) {
            self.handle_workflow_key(key);
            return;
        }
        if self.overlay == Some(Overlay::ForkRepo) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if self.fork_loading.is_none() {
                        self.overlay = None;
                        self.fork_repo = None;
                    }
                }
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.confirm_fork_repo();
                }
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::CloneRepo) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.overlay = None;
                    self.clone_target = None;
                }
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.confirm_clone_repo();
                }
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::DeleteRepo) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if self.delete_loading.is_none() {
                        self.overlay = None;
                        self.delete_repo = None;
                    }
                }
                KeyCode::Enter | KeyCode::Char('\r') | KeyCode::Char('\n') => {
                    self.confirm_delete_repo();
                }
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::LocalClone) {
            if self.local_clone_busy.is_some() {
                return;
            }
            match key.code {
                KeyCode::Esc => {
                    self.overlay = None;
                    self.local_clone_error = None;
                }
                KeyCode::Enter => self.confirm_local_clone(),
                KeyCode::Backspace => self.local_clone_input.backspace(),
                KeyCode::Delete => self.local_clone_input.delete(),
                KeyCode::Left => self.local_clone_input.left(),
                KeyCode::Right => self.local_clone_input.right(),
                KeyCode::Home => self.local_clone_input.home(),
                KeyCode::End => self.local_clone_input.end(),
                KeyCode::Char(ch) if !ch.is_control() => self.local_clone_input.insert(ch),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::LocalBranches) {
            if self.local_clone_busy.is_some() {
                return;
            }
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => self.overlay = None,
                KeyCode::Up | KeyCode::Char('k') => self.move_local_branch_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_local_branch_selection(1),
                KeyCode::Home | KeyCode::Char('g') => {
                    self.local_clone_branch_selected = 0;
                }
                KeyCode::End | KeyCode::Char('G') => {
                    self.local_clone_branch_selected =
                        self.local_clone_branches.len().saturating_sub(1);
                }
                KeyCode::Enter => self.confirm_local_branch(),
                KeyCode::Char('r') => self.open_local_clone_branches(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::DeleteLocalClone) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if self.local_clone_busy.is_none() {
                        self.overlay = None;
                        self.local_clone_delete = None;
                    }
                }
                KeyCode::Enter => self.confirm_delete_local_clone(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::DeleteReleaseAsset) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if !self.release_asset_deleting {
                        self.overlay = None;
                        self.release_asset_delete = None;
                        self.release_asset_error = None;
                    }
                }
                KeyCode::Enter => self.confirm_delete_release_asset(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::Languages) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => self.close_language_overlay(),
                KeyCode::Up | KeyCode::Char('k') => self.move_language_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_language_selection(1),
                KeyCode::Char('g') | KeyCode::Home => {
                    self.language_selected = 0;
                    self.language_offset = 0;
                }
                KeyCode::Char('G') | KeyCode::End => {
                    let len = self.language_choices().len();
                    if len > 0 {
                        self.language_selected = len - 1;
                        let viewport = self.language_viewport.max(1);
                        self.language_offset = len.saturating_sub(viewport);
                    }
                }
                KeyCode::Enter => self.choose_language_selection(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::CancelRun) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if !self.cancel_loading {
                        self.overlay = None;
                        self.cancel_run = None;
                    }
                }
                KeyCode::Enter => self.confirm_cancel_action_run(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::NewGist) {
            self.handle_new_gist_key(key);
            return;
        }
        if self.overlay == Some(Overlay::NewPull) {
            self.handle_new_pull_key(key);
            return;
        }
        if self.overlay == Some(Overlay::DeleteGist) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    if !self.gist_deleting {
                        self.overlay = None;
                        self.gist_delete = None;
                    }
                }
                KeyCode::Enter => self.confirm_delete_gist(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::MergePr) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => self.overlay = None,
                KeyCode::Enter => self.confirm_merge_pull(),
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::Topics) {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                    self.overlay = None;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.topics_scroll = self.topics_scroll.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.topics_scroll = (self.topics_scroll + 1).min(self.topics_scroll_max);
                }
                KeyCode::PageUp => {
                    self.topics_scroll = self.topics_scroll.saturating_sub(5);
                }
                KeyCode::PageDown => {
                    self.topics_scroll = (self.topics_scroll + 5).min(self.topics_scroll_max);
                }
                KeyCode::Home | KeyCode::Char('g') => self.topics_scroll = 0,
                KeyCode::End | KeyCode::Char('G') => self.topics_scroll = self.topics_scroll_max,
                _ => {}
            }
            return;
        }
        if self.overlay == Some(Overlay::Backlog) {
            self.handle_backlog_key(key);
            return;
        }
        if self.overlay.is_some() {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
            ) {
                self.overlay = None;
            }
            return;
        }

        if self.page == Page::StarFolders {
            self.handle_star_folders_key(key);
            return;
        }
        if self.page == Page::IssueDetail && self.issue_comment_focus {
            if self.issue_comment_saving {
                return;
            }
            match key.code {
                KeyCode::Esc => self.issue_comment_focus = false,
                KeyCode::Enter => self.issue_comment_input.insert('\n'),
                KeyCode::Backspace => self.issue_comment_input.backspace(),
                KeyCode::Delete => self.issue_comment_input.delete(),
                KeyCode::Left => self.issue_comment_input.left(),
                KeyCode::Right => self.issue_comment_input.right(),
                KeyCode::Home => self.issue_comment_input.home(),
                KeyCode::End => self.issue_comment_input.end(),
                KeyCode::Char(ch) if !ch.is_control() => self.issue_comment_input.insert(ch),
                _ => {}
            }
            return;
        }
        if self.page == Page::IssueDetail {
            // 详情页自己吃掉所有键，免得按 s / b 时意外跳去搜索或分支页喵~
            self.handle_issue_key(key);
            return;
        }
        if self.page == Page::LocalClones {
            match key.code {
                KeyCode::Char('n') => {
                    self.start_local_clone();
                    return;
                }
                KeyCode::Char('p') => {
                    self.pull_selected_local_clone();
                    return;
                }
                KeyCode::Char('u') => {
                    self.check_selected_local_clone();
                    return;
                }
                KeyCode::Char('b') => {
                    self.open_local_clone_branches();
                    return;
                }
                KeyCode::Char('y') => {
                    self.copy_local_clone_path();
                    return;
                }
                KeyCode::Char('O') => {
                    self.open_selected_local_clone_remote();
                    return;
                }
                KeyCode::Char('d') => {
                    self.open_delete_local_clone();
                    return;
                }
                KeyCode::Char('o') => {
                    self.open_local_clone_dir();
                    return;
                }
                KeyCode::Char('e') => {
                    self.start_local_clone_dir_edit();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Gists {
            match key.code {
                KeyCode::Char('n') => {
                    self.open_new_gist();
                    return;
                }
                KeyCode::Char('D') => {
                    self.open_delete_gist();
                    return;
                }
                KeyCode::Char('y') => {
                    self.copy_gist_url();
                    return;
                }
                KeyCode::Char('o') => {
                    self.open_gist_browser();
                    return;
                }
                KeyCode::Tab => {
                    self.cycle_gist_file();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Compare {
            match key.code {
                KeyCode::Tab => {
                    self.compare_focus = match self.compare_focus {
                        CompareSide::Base => CompareSide::Head,
                        CompareSide::Head => CompareSide::Base,
                    };
                    return;
                }
                KeyCode::Char('b') => {
                    self.open_compare_branches(self.compare_focus);
                    return;
                }
                KeyCode::Char('v') => {
                    self.toggle_compare_view();
                    return;
                }
                KeyCode::Char('n') => {
                    self.start_new_pull();
                    return;
                }
                _ => {}
            }
        }
        if self.file_md_search_focus {
            let mut changed = false;
            match key.code {
                KeyCode::Esc => self.file_md_search_focus = false,
                KeyCode::Enter => self.move_file_md_match(1),
                KeyCode::Backspace => {
                    self.file_md_search.backspace();
                    changed = true;
                }
                KeyCode::Delete => {
                    self.file_md_search.delete();
                    changed = true;
                }
                KeyCode::Left => self.file_md_search.left(),
                KeyCode::Right => self.file_md_search.right(),
                KeyCode::Home => self.file_md_search.home(),
                KeyCode::End => self.file_md_search.end(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.file_md_search = TextInput::new("");
                    changed = true;
                }
                KeyCode::Char(ch) => {
                    self.file_md_search.insert(ch);
                    changed = true;
                }
                _ => {}
            }
            if changed {
                self.recompute_file_md_matches();
                self.scroll_to_file_md_match();
            }
            return;
        }

        if self.page == Page::Files {
            match key.code {
                KeyCode::Char('m') => {
                    self.toggle_file_markdown();
                    return;
                }
                KeyCode::Char('/') | KeyCode::Char('s') => {
                    self.focus_file_md_search();
                    return;
                }
                KeyCode::Char('n') => {
                    self.move_file_md_match(1);
                    return;
                }
                KeyCode::Char('N') => {
                    self.move_file_md_match(-1);
                    return;
                }
                KeyCode::Char('w') => {
                    self.toggle_file_wrap();
                    return;
                }
                KeyCode::Char('y') => {
                    self.copy_file_path();
                    return;
                }
                KeyCode::Char('o') => {
                    self.open_file_browser();
                    return;
                }
                KeyCode::Char('d') => {
                    self.download_file();
                    return;
                }
                KeyCode::Char('h') => {
                    self.file_scroll_x(-4);
                    return;
                }
                KeyCode::Char('l') => {
                    self.file_scroll_x(4);
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Network {
            match key.code {
                KeyCode::Tab => {
                    self.cycle_network_tab();
                    return;
                }
                KeyCode::Char('f') => {
                    self.toggle_follow();
                    return;
                }
                _ => {}
            }
        }
        // 搜索框有焦点的时候，u 就是老老实实打字，不能偷偷切换范围喵~
        if self.page == Page::Search
            && key.code == KeyCode::Char('u')
            && !self.search_focus
            && !self.list_filter_focus
        {
            self.toggle_search_scope();
            return;
        }
        if matches!(self.page, Page::Account | Page::Profile) && key.code == KeyCode::Char('n') {
            self.open_network_tab(NetworkTab::Followers);
            return;
        }
        if self.tree_search_focus {
            let mut changed = false;
            match key.code {
                KeyCode::Esc => self.clear_tree_search(),
                KeyCode::Enter => {
                    self.tree_search_focus = false;
                    self.select_tree_search(self.tree_search_selected);
                    self.open_selected_tree_search();
                }
                KeyCode::Tab => {
                    self.tree_search_focus = false;
                    self.cycle_repo_pane();
                }
                KeyCode::Backspace => {
                    self.tree_search.backspace();
                    changed = true;
                }
                KeyCode::Delete => {
                    self.tree_search.delete();
                    changed = true;
                }
                KeyCode::Left => self.tree_search.left(),
                KeyCode::Right => self.tree_search.right(),
                KeyCode::Home => self.tree_search.home(),
                KeyCode::End => self.tree_search.end(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.tree_search = TextInput::new("");
                    changed = true;
                }
                KeyCode::Char(ch) => {
                    self.tree_search.insert(ch);
                    changed = true;
                }
                _ => {}
            }
            if changed {
                self.ensure_tree_search();
                self.refresh_tree_search_filter();
                self.reset_tree_search_selection();
            }
            return;
        }

        if self.releases_fullscreen {
            match key.code {
                KeyCode::Esc | KeyCode::Char('F') | KeyCode::Char('q') => {
                    self.releases_fullscreen = false;
                }
                KeyCode::Up | KeyCode::Char('k') => self.move_release_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_release_selection(1),
                KeyCode::PageUp => self.move_release_selection(-8),
                KeyCode::PageDown => self.move_release_selection(8),
                KeyCode::Char('g') | KeyCode::Home => self.select_release_visible(0),
                KeyCode::Char('G') | KeyCode::End => self.select_release_visible(usize::MAX),
                KeyCode::Enter => {
                    self.releases_fullscreen = false;
                    self.open_release_detail(self.release_selected);
                }
                KeyCode::Char('/') => self.focus_release_filter(),
                KeyCode::Char('o') => self.open_release_page(self.release_selected),
                KeyCode::Char('r') => self.refresh_current(),
                _ => {}
            }
            return;
        }
        if self.tree_fullscreen {
            if !self.tree_search.value.trim().is_empty() {
                match key.code {
                    KeyCode::Esc => self.clear_tree_search(),
                    KeyCode::Char('F') | KeyCode::Char('q') => {
                        self.tree_fullscreen = false;
                        self.releases_fullscreen = false;
                    }
                    KeyCode::Up | KeyCode::Char('k') => self.move_tree_search_selection(-1),
                    KeyCode::Down | KeyCode::Char('j') => self.move_tree_search_selection(1),
                    KeyCode::Char('g') | KeyCode::Home => {
                        self.move_tree_search_selection(-1_000_000)
                    }
                    KeyCode::Char('G') | KeyCode::End => {
                        self.move_tree_search_selection(1_000_000)
                    }
                    KeyCode::PageUp => self.move_tree_search_selection(-8),
                    KeyCode::PageDown => self.move_tree_search_selection(8),
                    KeyCode::Enter => self.open_selected_tree_search(),
                    KeyCode::Char('/') => self.focus_tree_search(),
                    KeyCode::Char('r') => {
                        self.refresh_tree_search();
                        self.refresh_current();
                    }
                    _ => {}
                }
                return;
            }
            match key.code {
                KeyCode::Esc | KeyCode::Char('F') | KeyCode::Char('q') => {
                    self.tree_fullscreen = false;
                    self.releases_fullscreen = false;
                }
                KeyCode::Up | KeyCode::Char('k') => self.move_tree_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_tree_selection(1),
                KeyCode::Char('g') | KeyCode::Home => self.select_tree_edge(false),
                KeyCode::Char('G') | KeyCode::End => self.select_tree_edge(true),
                KeyCode::PageUp => self.move_tree_selection(-10),
                KeyCode::PageDown => self.move_tree_selection(10),
                KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => self.open_tree_selected(),
                KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => self.tree_parent_dir(),
                KeyCode::Char('/') => self.focus_tree_search(),
                KeyCode::Char('d') => self.download_tree_dir(),
                KeyCode::Char('r') => self.refresh_current(),
                _ => {}
            }
            return;
        }
        if self.readme_fullscreen {
            match key.code {
                KeyCode::Esc | KeyCode::Char('F') | KeyCode::Char('q') => {
                    self.readme_fullscreen = false;
                    self.tree_fullscreen = false;
                    self.releases_fullscreen = false;
                }
                KeyCode::Up | KeyCode::Char('k') => self.scroll_repo_pane(-1),
                KeyCode::Down | KeyCode::Char('j') => self.scroll_repo_pane(1),
                KeyCode::Char('g') | KeyCode::Home => self.set_repo_pane_scroll(0),
                KeyCode::Char('G') | KeyCode::End => self.set_repo_pane_scroll(u16::MAX),
                KeyCode::PageUp => self.scroll_repo_pane(-10),
                KeyCode::PageDown => self.scroll_repo_pane(10),
                _ => {}
            }
            return;
        }

        if self.editing_proxy {
            match key.code {
                KeyCode::Enter => self.commit_proxy_edit(),
                KeyCode::Esc => {
                    self.editing_proxy = false;
                    self.proxy_input = TextInput::new(self.config.proxy.clone());
                }
                KeyCode::Backspace => self.proxy_input.backspace(),
                KeyCode::Delete => self.proxy_input.delete(),
                KeyCode::Left => self.proxy_input.left(),
                KeyCode::Right => self.proxy_input.right(),
                KeyCode::Home => self.proxy_input.home(),
                KeyCode::End => self.proxy_input.end(),
                KeyCode::Char(ch) => self.proxy_input.insert(ch),
                _ => {}
            }
            return;
        }

        if self.editing_download_dir {
            match key.code {
                KeyCode::Enter => self.commit_download_dir_edit(),
                KeyCode::Esc => {
                    self.editing_download_dir = false;
                    self.download_input = TextInput::new(self.config.download_dir.clone());
                }
                KeyCode::Backspace => self.download_input.backspace(),
                KeyCode::Delete => self.download_input.delete(),
                KeyCode::Left => self.download_input.left(),
                KeyCode::Right => self.download_input.right(),
                KeyCode::Home => self.download_input.home(),
                KeyCode::End => self.download_input.end(),
                KeyCode::Char(ch) => self.download_input.insert(ch),
                _ => {}
            }
            return;
        }

        if self.editing_clone_dir {
            match key.code {
                KeyCode::Enter => self.commit_clone_dir_edit(),
                KeyCode::Esc => {
                    self.editing_clone_dir = false;
                    self.clone_input = TextInput::new(self.config.clone_dir.clone());
                }
                KeyCode::Backspace => self.clone_input.backspace(),
                KeyCode::Delete => self.clone_input.delete(),
                KeyCode::Left => self.clone_input.left(),
                KeyCode::Right => self.clone_input.right(),
                KeyCode::Home => self.clone_input.home(),
                KeyCode::End => self.clone_input.end(),
                KeyCode::Char(ch) => self.clone_input.insert(ch),
                _ => {}
            }
            return;
        }

        if self.editing_local_clone_dir {
            match key.code {
                KeyCode::Enter => self.commit_local_clone_dir_edit(),
                KeyCode::Esc => {
                    self.editing_local_clone_dir = false;
                    self.local_clone_dir_input =
                        TextInput::new(self.config.local_clone_dir.clone());
                }
                KeyCode::Backspace => self.local_clone_dir_input.backspace(),
                KeyCode::Delete => self.local_clone_dir_input.delete(),
                KeyCode::Left => self.local_clone_dir_input.left(),
                KeyCode::Right => self.local_clone_dir_input.right(),
                KeyCode::Home => self.local_clone_dir_input.home(),
                KeyCode::End => self.local_clone_dir_input.end(),
                KeyCode::Char(ch) => self.local_clone_dir_input.insert(ch),
                _ => {}
            }
            return;
        }

        if self.search_focus {
            match key.code {
                KeyCode::Enter => self.submit_search(),
                KeyCode::Esc => self.search_focus = false,
                KeyCode::Backspace => self.search_input.backspace(),
                KeyCode::Delete => self.search_input.delete(),
                KeyCode::Left => self.search_input.left(),
                KeyCode::Right => self.search_input.right(),
                KeyCode::Home => self.search_input.home(),
                KeyCode::End => self.search_input.end(),
                KeyCode::Tab => {
                    self.search_focus = false;
                    self.navigate_next_page();
                }
                KeyCode::Char(ch) => self.search_input.insert(ch),
                _ => {}
            }
            return;
        }

        if self.list_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => {
                    self.list_filter_focus = false;
                }
                KeyCode::Tab => {
                    self.list_filter_focus = false;
                    self.navigate_next_page();
                }
                KeyCode::Backspace => self.filter_for_mut(self.page).backspace(),
                KeyCode::Delete => self.filter_for_mut(self.page).delete(),
                KeyCode::Left => self.filter_for_mut(self.page).left(),
                KeyCode::Right => self.filter_for_mut(self.page).right(),
                KeyCode::Home => self.filter_for_mut(self.page).home(),
                KeyCode::End => self.filter_for_mut(self.page).end(),
                KeyCode::Char(ch) => self.filter_for_mut(self.page).insert(ch),
                _ => {}
            }
            self.clamp_selection();
            return;
        }

        if self.release_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => {
                    self.release_filter_focus = false;
                }
                KeyCode::Tab => {
                    self.release_filter_focus = false;
                    self.cycle_repo_pane();
                }
                KeyCode::Backspace => self.release_filter.backspace(),
                KeyCode::Delete => self.release_filter.delete(),
                KeyCode::Left => self.release_filter.left(),
                KeyCode::Right => self.release_filter.right(),
                KeyCode::Home => self.release_filter.home(),
                KeyCode::End => self.release_filter.end(),
                KeyCode::Char(ch) => self.release_filter.insert(ch),
                _ => {}
            }
            self.page_scroll = 0;
            return;
        }

        if self.release_asset_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => {
                    self.release_asset_filter_focus = false;
                }
                KeyCode::Backspace => self.release_asset_filter.backspace(),
                KeyCode::Delete => self.release_asset_filter.delete(),
                KeyCode::Left => self.release_asset_filter.left(),
                KeyCode::Right => self.release_asset_filter.right(),
                KeyCode::Home => self.release_asset_filter.home(),
                KeyCode::End => self.release_asset_filter.end(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.release_asset_filter = TextInput::new("");
                }
                KeyCode::Char(ch) => self.release_asset_filter.insert(ch),
                _ => {}
            }
            self.clamp_release_asset_selection();
            return;
        }

        if self.user_stars_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.user_stars_filter_focus = false,
                KeyCode::Backspace => self.user_stars_filter.backspace(),
                KeyCode::Delete => self.user_stars_filter.delete(),
                KeyCode::Left => self.user_stars_filter.left(),
                KeyCode::Right => self.user_stars_filter.right(),
                KeyCode::Home => self.user_stars_filter.home(),
                KeyCode::End => self.user_stars_filter.end(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.user_stars_filter = TextInput::new("");
                }
                KeyCode::Char(ch) => self.user_stars_filter.insert(ch),
                _ => {}
            }
            self.user_stars_selected = self.user_star_indices().first().copied().unwrap_or(0);
            return;
        }

        if self.stargazers_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.stargazers_filter_focus = false,
                KeyCode::Backspace => self.stargazers_filter.backspace(),
                KeyCode::Delete => self.stargazers_filter.delete(),
                KeyCode::Left => self.stargazers_filter.left(),
                KeyCode::Right => self.stargazers_filter.right(),
                KeyCode::Home => self.stargazers_filter.home(),
                KeyCode::End => self.stargazers_filter.end(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.stargazers_filter = TextInput::new("");
                }
                KeyCode::Char(ch) => self.stargazers_filter.insert(ch),
                _ => {}
            }
            self.stargazers_selected = self.stargazer_indices().first().copied().unwrap_or(0);
            return;
        }

        if self.issue_filter_focus {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.issue_filter_focus = false,
                KeyCode::Tab => {
                    self.issue_filter_focus = false;
                    self.navigate_next_page();
                }
                KeyCode::Backspace => self.issue_filter.backspace(),
                KeyCode::Delete => self.issue_filter.delete(),
                KeyCode::Left => self.issue_filter.left(),
                KeyCode::Right => self.issue_filter.right(),
                KeyCode::Home => self.issue_filter.home(),
                KeyCode::End => self.issue_filter.end(),
                KeyCode::Char(ch) => self.issue_filter.insert(ch),
                _ => {}
            }
            self.issue_selected = 0;
            self.clamp_issue_selection();
            return;
        }

        if self.commit_filter_focus {
            let before_filter = self.commit_filter.value.clone();
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.commit_filter_focus = false,
                KeyCode::Tab => {
                    self.commit_filter_focus = false;
                    self.navigate_next_page();
                }
                KeyCode::Backspace => self.commit_filter.backspace(),
                KeyCode::Delete => self.commit_filter.delete(),
                KeyCode::Left => self.commit_filter.left(),
                KeyCode::Right => self.commit_filter.right(),
                KeyCode::Home => self.commit_filter.home(),
                KeyCode::End => self.commit_filter.end(),
                KeyCode::Char(ch) => self.commit_filter.insert(ch),
                _ => {}
            }
            if self.commit_filter.value != before_filter {
                self.commit_selected = 0;
                self.commit_scroll = 0;
                self.commit_scroll_max = 0;
                self.schedule_commit_detail(false);
            }
            return;
        }

        if self.settings_only {
            match key.code {
                KeyCode::Esc => {
                    self.quit();
                    return;
                }
                KeyCode::Tab => {
                    self.move_settings_category(1);
                    return;
                }
                KeyCode::BackTab => {
                    self.move_settings_category(-1);
                    return;
                }
                KeyCode::Char('h') => {
                    self.adjust_settings(-1);
                    return;
                }
                KeyCode::Char('l') => {
                    self.adjust_settings(1);
                    return;
                }
                KeyCode::Char('?') => {
                    self.set_status(
                        StatusKind::Info,
                        "j/k 选  h/l 调  Tab 换分类  Enter 操作  Ctrl+S 保存  Esc 退出喵~",
                    );
                    return;
                }
                KeyCode::Char('1'..='6')
                | KeyCode::Char('0')
                | KeyCode::Char('9')
                | KeyCode::Char('I')
                | KeyCode::Char('E')
                | KeyCode::Char('P')
                | KeyCode::Char('T')
                | KeyCode::Char(':')
                | KeyCode::Char('/')
                | KeyCode::Char('s')
                | KeyCode::Char('a')
                | KeyCode::Char('R')
                | KeyCode::Char('x')
                | KeyCode::Char('y')
                | KeyCode::Char('f')
                | KeyCode::Char('e')
                | KeyCode::Char('o')
                | KeyCode::Char('t') => return,
                _ => {}
            }
        }

        if self.page == Page::Settings
            && !self.editing_proxy
            && !self.editing_download_dir
            && !self.editing_clone_dir
            && matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
        {
            self.move_settings_category(if key.code == KeyCode::Tab { 1 } else { -1 });
            return;
        }
        if self.page == Page::Repo && key.code == KeyCode::Tab {
            self.cycle_repo_pane();
            return;
        }
        if self.page == Page::Repo
            && (self.repo_pane == RepoPane::Tree || self.tree_fullscreen)
            && self.overlay.is_none()
            && self.tree_search.value.trim().is_empty()
            && !self.tree_search_focus
        {
            let mut handled = true;
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => self.move_tree_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_tree_selection(1),
                KeyCode::PageUp => self.move_tree_selection(-10),
                KeyCode::PageDown => self.move_tree_selection(10),
                KeyCode::Home | KeyCode::Char('g') => self.select_tree_edge(false),
                KeyCode::End | KeyCode::Char('G') => self.select_tree_edge(true),
                KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => self.open_tree_selected(),
                KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => self.tree_parent_dir(),
                KeyCode::Char('d') => self.download_tree_dir(),
                _ => handled = false,
            }
            if handled {
                return;
            }
        }
        if self.page == Page::Repo {
            match key.code {
                KeyCode::Left => {
                    self.repo_actions_offset = self.repo_actions_offset.saturating_sub(1);
                    return;
                }
                KeyCode::Right => {
                    self.repo_actions_offset += 1;
                    return;
                }
                KeyCode::Char('w') => {
                    self.open_forks();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::RepoStats {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Char('q') => self.quit(),
                KeyCode::Char('r') => self.fetch_repo_languages(true),
                KeyCode::Char('j') | KeyCode::Down => {
                    let viewport = self.repo_language_viewport.max(1);
                    let max = self.repo_languages.len().saturating_sub(viewport);
                    self.repo_language_offset = (self.repo_language_offset + 1).min(max);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.repo_language_offset = self.repo_language_offset.saturating_sub(1);
                }
                KeyCode::Char('g') | KeyCode::Home => self.repo_language_offset = 0,
                KeyCode::Char('G') | KeyCode::End => {
                    let viewport = self.repo_language_viewport.max(1);
                    self.repo_language_offset = self.repo_languages.len().saturating_sub(viewport);
                }
                KeyCode::Char('o') => {
                    if let Some(repo) = self.page_repo.clone() {
                        self.open_url(&repo.html_url);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.page == Page::Forks {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Char('q') => self.quit(),
                KeyCode::Char('j') | KeyCode::Down => self.move_forks_selection(1),
                KeyCode::Char('k') | KeyCode::Up => self.move_forks_selection(-1),
                KeyCode::Char('g') | KeyCode::Home => self.select_fork(0),
                KeyCode::Char('G') | KeyCode::End => {
                    self.select_fork(self.forks.len().saturating_sub(1))
                }
                KeyCode::PageUp => self.move_forks_selection(-5),
                KeyCode::PageDown => self.move_forks_selection(5),
                KeyCode::Enter => self.open_selected_fork(),
                KeyCode::Char('o') => self.open_fork_browser(),
                KeyCode::Char('y') | KeyCode::Char('u') => self.copy_fork_clone(),
                KeyCode::Char('r') => self.refresh_forks(),
                _ => {}
            }
            return;
        }
        if self.page == Page::Branches {
            if self.branch_filter_focus {
                match key.code {
                    KeyCode::Enter | KeyCode::Esc => self.branch_filter_focus = false,
                    KeyCode::Backspace => {
                        self.branch_filter.backspace();
                        self.branch_selected = 0;
                        self.branch_offset = 0;
                    }
                    KeyCode::Delete => {
                        self.branch_filter.delete();
                        self.branch_selected = 0;
                        self.branch_offset = 0;
                    }
                    KeyCode::Left => self.branch_filter.left(),
                    KeyCode::Right => self.branch_filter.right(),
                    KeyCode::Home => self.branch_filter.home(),
                    KeyCode::End => self.branch_filter.end(),
                    KeyCode::Char(ch) if !ch.is_control() => {
                        self.branch_filter.insert(ch);
                        self.branch_selected = 0;
                        self.branch_offset = 0;
                    }
                    _ => {}
                }
                self.clamp_branch_selection();
                return;
            }
            match key.code {
                KeyCode::Esc => self.close_branches_page(),
                KeyCode::Char('q') => self.quit(),
                KeyCode::Up | KeyCode::Char('k') => self.move_branch_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_branch_selection(1),
                KeyCode::Char('g') | KeyCode::Home => {
                    self.branch_selected = 0;
                    self.branch_offset = 0;
                }
                KeyCode::Char('G') | KeyCode::End => {
                    let len = self.branch_indices().len();
                    if len > 0 {
                        self.branch_selected = len - 1;
                        let viewport = self.branch_viewport.max(1);
                        self.branch_offset = len.saturating_sub(viewport);
                    }
                }
                KeyCode::Char('/') => {
                    self.branch_filter_focus = true;
                    self.list_filter_focus = false;
                }
                KeyCode::Char('y') => self.copy_branch_name(),
                KeyCode::Char('o') => self.open_selected_branch_page(),
                KeyCode::PageUp => self.move_branch_selection(-5),
                KeyCode::PageDown => self.move_branch_selection(5),
                KeyCode::Enter => {
                    if let Some(branch) = self.selected_branch() {
                        self.choose_branch(branch.name);
                    }
                }
                KeyCode::Char('r') => self.fetch_branches(true),
                _ => {}
            }
            return;
        }
        if self.page == Page::Tags {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Char('q') => self.quit(),
                KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
                KeyCode::Char('j') | KeyCode::Down => self.move_tag_selection(1),
                KeyCode::Char('k') | KeyCode::Up => self.move_tag_selection(-1),
                KeyCode::PageUp => self.move_tag_selection(-5),
                KeyCode::PageDown => self.move_tag_selection(5),
                KeyCode::Char('g') | KeyCode::Home => self.select_tag(0),
                KeyCode::Char('G') | KeyCode::End => {
                    self.select_tag(self.tags.len().saturating_sub(1))
                }
                KeyCode::Enter | KeyCode::Char('o') => self.open_selected_tag_page(),
                KeyCode::Char('y') => self.copy_selected_tag_name(),
                KeyCode::Char('z') => self.download_selected_tag_archive(true),
                KeyCode::Char('Z') => self.download_selected_tag_archive(false),
                KeyCode::Char('u') => self.copy_ssh_clone(),
                KeyCode::Char('N') => self.copy_full_name(),
                KeyCode::Char('r') => self.fetch_tags(true),
                _ => {}
            }
            return;
        }
        if self.page == Page::ActionRunDetail {
            // Tab 换焦点：任务 / 步骤 / 产物喵~
            let focus = self.action_detail_focus;
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Tab => self.cycle_action_detail_focus(),
                KeyCode::Up | KeyCode::Char('k') => match focus {
                    ActionDetailFocus::Jobs => self.move_action_detail_job(-1),
                    ActionDetailFocus::Artifacts => self.move_action_artifact_selection(-1),
                    ActionDetailFocus::Steps => self.scroll_action_detail(-1),
                },
                KeyCode::Down | KeyCode::Char('j') => match focus {
                    ActionDetailFocus::Jobs => self.move_action_detail_job(1),
                    ActionDetailFocus::Artifacts => self.move_action_artifact_selection(1),
                    ActionDetailFocus::Steps => self.scroll_action_detail(1),
                },
                KeyCode::PageUp => self.scroll_action_detail(-10),
                KeyCode::PageDown => self.scroll_action_detail(10),
                KeyCode::Home | KeyCode::Char('g') => match focus {
                    ActionDetailFocus::Jobs => self.select_action_detail_job(0),
                    ActionDetailFocus::Artifacts => self.select_action_artifact(0),
                    ActionDetailFocus::Steps => self.scroll_action_detail(-1_000_000),
                },
                KeyCode::End | KeyCode::Char('G') => match focus {
                    ActionDetailFocus::Jobs => self.select_action_detail_job(usize::MAX),
                    ActionDetailFocus::Artifacts => {
                        self.select_action_artifact(usize::MAX)
                    }
                    ActionDetailFocus::Steps => self.scroll_action_detail(1_000_000),
                },
                KeyCode::Enter if focus == ActionDetailFocus::Artifacts => {
                    self.download_selected_action_artifact()
                }
                KeyCode::Enter => self.open_action_detail_job(),
                KeyCode::Char('d') => self.download_selected_action_artifact(),
                KeyCode::Char('O') => self.open_action_detail_job_page(),
                KeyCode::Char('r') => self.refresh_action_run_detail(),
                KeyCode::Char('o') => {
                    if let Some(run) = self.action_run_detail.clone() {
                        self.open_url(&run.html_url);
                    }
                }
                KeyCode::Char('R') => {
                    self.sync_action_selection_to_detail();
                    self.rerun_action_run();
                }
                KeyCode::Char('X') => {
                    self.sync_action_selection_to_detail();
                    self.open_cancel_action_run();
                }
                _ => {}
            }
            return;
        }
        if self.page == Page::ActionJobLog {
            if self.action_log_search_focus {
                match key.code {
                    KeyCode::Esc | KeyCode::Enter => {
                        self.action_log_search_focus = false;
                        self.recompute_action_log_matches();
                        self.scroll_to_action_log_match();
                    }
                    KeyCode::Tab => {
                        self.action_log_search_focus = false;
                        self.navigate_next_page();
                    }
                    KeyCode::Backspace => {
                        self.action_log_search.backspace();
                        self.recompute_action_log_matches();
                    }
                    KeyCode::Delete => {
                        self.action_log_search.delete();
                        self.recompute_action_log_matches();
                    }
                    KeyCode::Left => self.action_log_search.left(),
                    KeyCode::Right => self.action_log_search.right(),
                    KeyCode::Home => self.action_log_search.home(),
                    KeyCode::End => self.action_log_search.end(),
                    KeyCode::Char(ch) => {
                        self.action_log_search.insert(ch);
                        self.recompute_action_log_matches();
                    }
                    _ => {}
                }
                return;
            }
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Up | KeyCode::Char('k') => self.scroll_action_log(-1),
                KeyCode::Down | KeyCode::Char('j') => self.scroll_action_log(1),
                KeyCode::PageUp => self.scroll_action_log(-12),
                KeyCode::PageDown => self.scroll_action_log(12),
                KeyCode::Home | KeyCode::Char('g') => self.scroll_action_log(-1_000_000),
                KeyCode::End | KeyCode::Char('G') => self.scroll_action_log(1_000_000),
                KeyCode::Left | KeyCode::Char('h') => self.scroll_action_log_x(-4),
                KeyCode::Right | KeyCode::Char('l') => self.scroll_action_log_x(4),
                KeyCode::Char('/') => self.focus_action_log_search(),
                KeyCode::Char('n') => self.move_action_log_match(1),
                KeyCode::Char('N') => self.move_action_log_match(-1),
                KeyCode::Char('r') => self.refresh_action_job_log(),
                KeyCode::Char('o') => self.open_action_log_page(),
                _ => {}
            }
            return;
        }
        if self.page == Page::Starred {
            match key.code {
                KeyCode::Char('m') | KeyCode::Char('F') => {
                    self.open_star_folders();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Actions {
            match key.code {
                KeyCode::Char('R') => {
                    self.rerun_action_run();
                    return;
                }
                KeyCode::Char('X') => {
                    self.open_cancel_action_run();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::UserStars {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Up | KeyCode::Char('k') => self.move_user_star_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_user_star_selection(1),
                KeyCode::PageUp => self.move_user_star_selection(-6),
                KeyCode::PageDown => self.move_user_star_selection(6),
                KeyCode::Char('g') | KeyCode::Home => self.move_user_star_selection(-1_000_000),
                KeyCode::Char('G') | KeyCode::End => self.move_user_star_selection(1_000_000),
                KeyCode::Enter => self.open_selected_user_star(),
                KeyCode::Char('o') => self.open_selected_user_star_page(),
                KeyCode::Char('/') | KeyCode::Char('s') => self.focus_user_star_filter(),
                KeyCode::Char('r') => self.fetch_user_stars(true),
                _ => {}
            }
            return;
        }

        if self.page == Page::Cache {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Up | KeyCode::Char('k') => {
                    self.move_cache_row(-1);
                    self.cache_file_scroll = 0;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.move_cache_row(1);
                    self.cache_file_scroll = 0;
                }
                KeyCode::PageUp => {
                    self.cache_file_scroll = self.cache_file_scroll.saturating_sub(6);
                }
                KeyCode::PageDown => {
                    self.cache_file_scroll = self.cache_file_scroll.saturating_add(6);
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    self.cache_row = 0;
                    self.cache_file_scroll = 0;
                }
                KeyCode::End | KeyCode::Char('G') => {
                    self.cache_row = cache_groups().len().saturating_sub(1);
                    self.cache_file_scroll = 0;
                }
                KeyCode::Enter => self.clear_cache_group(self.cache_row),
                KeyCode::Char('p') => self.prune_cache_group(self.cache_row),
                KeyCode::Char('P') => self.prune_all_cache(),
                KeyCode::Char('X') => self.clear_cache(),
                KeyCode::Char('o') => self.open_cache_dir(),
                KeyCode::Char('y') => self.copy_cache_dir(),
                KeyCode::Char('r') => self.refresh_cache_page(),
                _ => {}
            }
            return;
        }

        if self.page == Page::Stargazers {
            match key.code {
                KeyCode::Esc => self.go_back(),
                KeyCode::Up | KeyCode::Char('k') => self.move_stargazer_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_stargazer_selection(1),
                KeyCode::PageUp => self.move_stargazer_selection(-6),
                KeyCode::PageDown => self.move_stargazer_selection(6),
                KeyCode::Char('g') | KeyCode::Home => self.move_stargazer_selection(-1_000_000),
                KeyCode::Char('G') | KeyCode::End => self.move_stargazer_selection(1_000_000),
                KeyCode::Enter => self.open_selected_stargazer(),
                KeyCode::Char('o') => self.open_selected_stargazer_page(),
                KeyCode::Char('/') | KeyCode::Char('s') => self.focus_stargazer_filter(),
                KeyCode::Char('r') => self.fetch_stargazers(true),
                _ => {}
            }
            return;
        }

        if self.page == Page::Repo
            && self.repo_pane == RepoPane::Tree
            && !self.tree_search.value.trim().is_empty()
            && !self.tree_search_focus
        {
            let mut handled = true;
            match key.code {
                KeyCode::Esc => self.clear_tree_search(),
                KeyCode::Up | KeyCode::Char('k') => self.move_tree_search_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => self.move_tree_search_selection(1),
                KeyCode::Char('g') | KeyCode::Home => self.move_tree_search_selection(-1_000_000),
                KeyCode::Char('G') | KeyCode::End => self.move_tree_search_selection(1_000_000),
                KeyCode::PageUp => self.move_tree_search_selection(-8),
                KeyCode::PageDown => self.move_tree_search_selection(8),
                KeyCode::Enter => self.open_selected_tree_search(),
                KeyCode::Char('/') => self.focus_tree_search(),
                KeyCode::Tab => self.cycle_repo_pane(),
                KeyCode::Char('F') => self.toggle_tree_fullscreen(),
                KeyCode::Char('r') => {
                    self.refresh_tree_search();
                    self.refresh_current();
                }
                KeyCode::Char('q') => self.quit(),
                _ => handled = false,
            }
            if handled {
                return;
            }
        }

        if self.page.is_repo_page() {
            match key.code {
                KeyCode::Char('u') => {
                    self.copy_ssh_clone();
                    return;
                }
                KeyCode::Char('N') => {
                    self.copy_full_name();
                    return;
                }
                KeyCode::Char('v') if self.page == Page::Repo => {
                    self.open_tags();
                    return;
                }
                KeyCode::Char('n') if matches!(self.page, Page::Repo | Page::ReleaseDetail) => {
                    self.open_publish_release();
                    return;
                }
                KeyCode::Char('e')
                    if self.page == Page::ReleaseDetail
                        || (self.page == Page::Repo && self.repo_pane == RepoPane::Releases) =>
                {
                    self.edit_selected_release();
                    return;
                }
                KeyCode::Char('D') if self.page == Page::ReleaseDetail => {
                    self.open_delete_release_asset();
                    return;
                }
                KeyCode::Char('y') if self.page == Page::ReleaseDetail => {
                    self.copy_selected_asset_url();
                    return;
                }
                KeyCode::Char('y') if self.page == Page::Commits => {
                    self.copy_commit_sha();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Issues {
            match key.code {
                KeyCode::Char('n') => {
                    self.open_new_issue();
                    return;
                }
                KeyCode::Char('v') => {
                    self.cycle_issue_kind();
                    return;
                }
                KeyCode::Char('s') => {
                    self.cycle_issue_state();
                    return;
                }
                _ => {}
            }
        }
        if self.page == Page::Notifications {
            match key.code {
                KeyCode::Char('u') => {
                    self.toggle_notification_filter();
                    return;
                }
                KeyCode::Char('m') => {
                    self.mark_selected_notification_read();
                    return;
                }
                KeyCode::Char('M') => {
                    self.mark_all_notifications_read();
                    return;
                }
                _ => {}
            }
        }
        match key.code {
            KeyCode::Char('q') => self.quit(),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('/')
                if matches!(
                    self.page,
                    Page::Repositories | Page::Starred | Page::Profile
                ) =>
            {
                self.focus_list_filter()
            }
            KeyCode::Char('/') if matches!(self.page, Page::Search | Page::Trending) => {
                self.focus_list_filter()
            }
            KeyCode::Char('/') if self.page == Page::Issues => {
                self.issue_filter_focus = true;
            }
            KeyCode::Char('/') if self.page == Page::Commits => {
                self.commit_filter_focus = true;
            }
            KeyCode::Char('/')
                if self.page == Page::Repo && self.repo_pane == RepoPane::Releases =>
            {
                self.focus_release_filter()
            }
            KeyCode::Char('/') | KeyCode::Char('s') if self.page == Page::ReleaseDetail => {
                self.focus_release_asset_filter()
            }
            KeyCode::Char('s') if self.page == Page::Profile => self.open_user_stars(),
            KeyCode::Char('S') if self.page == Page::Repo => self.open_stargazers(),
            KeyCode::Char('/')
                if self.page == Page::Repo
                    && (self.repo_pane == RepoPane::Tree || self.tree_fullscreen) =>
            {
                self.focus_tree_search()
            }
            KeyCode::Char('/') | KeyCode::Char('s') => self.focus_search(),
            KeyCode::Char('1') => self.navigate(Page::Repositories),
            KeyCode::Char('0') => self.navigate(Page::Home),
            KeyCode::Char('2') => self.navigate(Page::Starred),
            KeyCode::Char('3') => self.navigate(Page::Search),
            KeyCode::Char('4') => self.open_account(),
            KeyCode::Char('5') => self.navigate(Page::Notifications),
            KeyCode::Char('6') => self.navigate(Page::Trending),
            KeyCode::Char('7') => self.navigate(Page::Gists),
            KeyCode::Char('8') => self.navigate(Page::LocalClones),
            KeyCode::Char('9') | KeyCode::F(9) => self.open_backlog(),
            KeyCode::Char('I') => self.navigate(Page::Insights),
            KeyCode::Char('E') => self.random_repo(),
            KeyCode::Char('P') => self.toggle_pin(),
            KeyCode::Char('T') => self.open_themes(),
            KeyCode::Char(':') => self.open_palette(),
            KeyCode::Char('p') if self.page == Page::Trending => {
                self.set_trending_period(self.trending_period.next())
            }
            KeyCode::Char('F') if self.page == Page::Repo => {
                if self.releases_fullscreen || self.repo_pane == RepoPane::Releases {
                    self.toggle_releases_fullscreen();
                } else if self.tree_fullscreen || self.repo_pane == RepoPane::Tree {
                    self.toggle_tree_fullscreen();
                } else {
                    self.toggle_readme_fullscreen();
                }
            }
            KeyCode::Tab => self.navigate_next_page(),
            KeyCode::Esc => match self.page {
                Page::Repo
                | Page::Profile
                | Page::Actions
                | Page::ActionRunDetail
                | Page::Issues
                | Page::ReleaseDetail
                | Page::IssueDetail
                | Page::Gists
                | Page::Compare
                | Page::Files
                | Page::Forks
                | Page::RepoStats
                | Page::Branches
                | Page::Cache
                | Page::Network => self.go_back(),
                Page::Search => {
                    if self.search_submitted.is_some() {
                        self.reset_search();
                    }
                }
                Page::Settings
                | Page::Account
                | Page::Notifications
                | Page::Home
                | Page::Insights
                | Page::LocalClones => self.navigate(Page::Repositories),
                _ => {}
            },
            KeyCode::Char('r') => self.refresh_current(),
            KeyCode::Char('o') => match self.page {
                Page::Actions => self.open_action_run(None),
                Page::Issues => self.open_selected_issue_browser(),
                Page::Commits => self.open_selected_commit(),
                Page::ReleaseDetail => self.open_selected_release_page(),
                Page::Notifications => self.open_selected_notification(),
                Page::Network => self.open_selected_network_browser(),
                _ => self.open_current(),
            },
            KeyCode::Char('b') if self.page.is_repo_page() => self.open_branches(),
            KeyCode::Char('m') if self.page.is_repo_page() => self.open_compare(),
            KeyCode::Char('C') if self.page.is_repo_page() => self.open_commits(),
            KeyCode::Char('a') => self.open_actions(),
            KeyCode::Char('L') if self.page.is_repo_page() => self.open_repo_stats(),
            KeyCode::Char('i') => self.open_issues(IssueKind::All),
            KeyCode::Char('Y') if self.page == Page::Repo => self.open_fork_repo(),
            KeyCode::Char('D') if self.page == Page::Repo => self.open_delete_repo(),
            KeyCode::Char('R') | KeyCode::Char('x') if self.page == Page::Actions => {
                self.open_workflow_runner()
            }
            KeyCode::Char('c') => self.open_cache_manager(),
            KeyCode::Char('x') if self.page == Page::Search && self.search_submitted.is_none() => {
                self.clear_search_history()
            }
            KeyCode::Char('y') => self.copy_clone(),
            KeyCode::Char('f') if self.page == Page::Profile => self.toggle_profile_follow(),
            KeyCode::Char('f') => self.toggle_current_star(),
            KeyCode::Char('e') => self.open_repo_edit(),
            KeyCode::Char('[') => self.prev_list_page(),
            KeyCode::Char(']') => self.next_list_page(),
            KeyCode::Char('l') => {
                if matches!(
                    self.page,
                    Page::Repositories | Page::Starred | Page::Trending
                ) || (self.page == Page::Search
                    && self.search_scope == SearchScope::Repositories)
                {
                    self.open_languages();
                }
            }
            KeyCode::Char('t') => self.cycle_theme(1),
            KeyCode::Enter => match self.page {
                Page::Settings => self.activate_settings_row(),
                Page::Repo => self.open_current(),
                Page::Account => self.open_profile(),
                Page::Actions => self.open_action_run_detail(),
                Page::Issues => self.open_selected_issue(),
                Page::Commits => self.open_commit_detail_view(),
                Page::ReleaseDetail => self.download_selected_release_asset(),
                Page::Notifications => self.open_selected_notification_detail(),
                Page::IssueDetail => self.start_issue_comment(),
                Page::Gists => self.open_gist_browser(),
                Page::Compare => self.fetch_compare(),
                Page::Files => self.refresh_file(),
                Page::Network => self.open_selected_network_profile(),
                Page::LocalClones => self.enter_selected_local_clone(),
                Page::Home => {
                    if self.home_items_len() == 0 {
                        self.navigate(Page::Search);
                    } else {
                        self.open_home_item(self.home_selected);
                    }
                }
                Page::Search if self.search_scope == SearchScope::Users => {
                    self.open_selected_search_user()
                }
                _ => self.open_repo_page(),
            },
            KeyCode::Up | KeyCode::Char('k') => self.key_up(),
            KeyCode::Down | KeyCode::Char('j') => self.key_down(),
            KeyCode::Char('g')
                if key.modifiers.contains(KeyModifiers::CONTROL) && self.page.is_repo_page() =>
            {
                self.clone_current_repo()
            }
            KeyCode::Char('g') | KeyCode::Home => self.key_home(),
            KeyCode::Char('G') | KeyCode::End => self.key_end(),
            KeyCode::PageUp => self.key_page_up(),
            KeyCode::PageDown => self.key_page_down(),
            KeyCode::Left => self.key_left(),
            KeyCode::Right => self.key_right(),
            _ => {}
        }
    }

    fn navigate_next_page(&mut self) {
        let current = self
            .page
            .nav_index()
            .unwrap_or_else(|| self.return_page.nav_index().unwrap_or(0));
        let next = (current + 1) % 10; // 0..9：首页到本地，再溜到洞察喵~
        self.navigate(Page::from_nav(next));
    }

    fn key_up(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(-1);
            return;
        }
        match self.page {
            Page::Repo => self.scroll_repo_pane(-1),
            Page::Actions => self.move_action_selection(-1),
            Page::Issues => self.move_issue_selection(-1),
            Page::Commits => self.move_commit_selection(-1),
            Page::ReleaseDetail => self.move_release_asset_selection(-1),
            Page::Notifications => self.move_notification_selection(-1),
            Page::Settings => self.move_settings_row(-1),
            Page::Home => self.move_home_selection(-1),
            Page::IssueDetail => self.issue_scroll_by(-1),
            Page::Gists => self.move_gist_selection(-1),
            Page::Compare => self.move_compare_selection(-1),
            Page::Files => self.file_scroll_by(-1),
            Page::Network => self.move_network_selection(-1),
            Page::LocalClones => self.move_local_clone_selection(-1),
            Page::Insights => {}
            _ => self.move_selection(-1),
        }
    }

    fn key_down(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(1);
            return;
        }
        match self.page {
            Page::Repo => self.scroll_repo_pane(1),
            Page::Actions => self.move_action_selection(1),
            Page::Issues => self.move_issue_selection(1),
            Page::Commits => self.move_commit_selection(1),
            Page::ReleaseDetail => self.move_release_asset_selection(1),
            Page::Notifications => self.move_notification_selection(1),
            Page::Settings => self.move_settings_row(1),
            Page::Home => self.move_home_selection(1),
            Page::IssueDetail => self.issue_scroll_by(1),
            Page::Gists => self.move_gist_selection(1),
            Page::Compare => self.move_compare_selection(1),
            Page::Files => self.file_scroll_by(1),
            Page::Network => self.move_network_selection(1),
            Page::LocalClones => self.move_local_clone_selection(1),
            Page::Insights => {}
            _ => self.move_selection(1),
        }
    }

    fn key_home(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.select_search_user(0);
            return;
        }
        match self.page {
            Page::Repo => self.set_repo_pane_scroll(0),
            Page::Settings => self.settings_row = 0,
            Page::Actions => self.select_action_run(0),
            Page::Issues => self.select_issue(0),
            Page::Commits => self.select_commit(0),
            Page::ReleaseDetail => {
                if let Some(first) = self.release_asset_indices().first().copied() {
                    self.release_asset_selected = first;
                }
            }
            Page::Notifications => self.notification_selected = 0,
            Page::Account => {}
            Page::Home => self.home_selected = 0,
            Page::IssueDetail => self.issue_scroll = 0,
            Page::Gists => self.select_gist(0),
            Page::Compare => self.select_compare_row(0),
            Page::Files => self.file_scroll = 0,
            Page::Network => self.select_network_row(0),
            Page::LocalClones => self.select_local_clone(0),
            Page::Insights => {}
            _ => self.first_list_page(),
        }
    }

    fn key_end(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            let last = self.search_user_indices().len().saturating_sub(1);
            self.select_search_user(last);
            return;
        }
        match self.page {
            Page::Repo => self.set_repo_pane_scroll(u16::MAX),
            Page::Settings => {
                self.settings_row = settings_category_len(self.settings_category).saturating_sub(1)
            }
            Page::Actions => {
                self.select_action_run(self.action_runs.len().saturating_sub(1));
            }
            Page::Issues => {
                let last = self.issue_indices().len().saturating_sub(1);
                self.select_issue(last);
            }
            Page::Commits => {
                let last = self.commits.len().saturating_sub(1);
                self.select_commit(last);
            }
            Page::ReleaseDetail => {
                if let Some(last) = self.release_asset_indices().last().copied() {
                    self.release_asset_selected = last;
                }
            }
            Page::Notifications => {
                self.notification_selected = self.notifications.len().saturating_sub(1);
            }
            Page::Account => {}
            Page::Home => {
                self.home_selected = self.home_items_len().saturating_sub(1);
            }
            Page::IssueDetail => self.issue_scroll = self.issue_scroll_max,
            Page::Gists => self.select_gist(self.gists.len().saturating_sub(1)),
            Page::Compare => self.select_compare_row(self.compare_row_count().saturating_sub(1)),
            Page::Files => self.file_scroll = self.file_scroll_max,
            Page::Network => self.select_network_row(self.network_row_count().saturating_sub(1)),
            Page::LocalClones => self.select_local_clone(self.local_clones.len().saturating_sub(1)),
            Page::Insights => {}
            _ => self.last_list_page(),
        }
    }

    fn key_page_up(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(-5);
            return;
        }
        match self.page {
            Page::Repo => self.scroll_repo_pane(-10),
            Page::Actions => {
                self.action_jobs_scroll = self.action_jobs_scroll.saturating_sub(10);
            }
            Page::Issues => self.move_issue_selection(-5),
            Page::Commits => self.scroll_commit_message(-10),
            Page::ReleaseDetail => {
                self.release_scroll = self.release_scroll.saturating_sub(10);
            }
            Page::Notifications => self.move_notification_selection(-5),
            Page::IssueDetail => self.issue_scroll_by(-10),
            Page::Gists => self.gist_scroll_by(-10),
            Page::Compare => self.compare_scroll_by(-10),
            Page::Files => self.file_scroll_by(-10),
            Page::Network => self.move_network_selection(-5),
            Page::LocalClones => self.move_local_clone_selection(-5),
            Page::Settings => self.move_settings_row(-3),
            Page::Account => {}
            _ => self.prev_list_page(),
        }
    }

    fn key_page_down(&mut self) {
        if self.page == Page::Search && self.search_scope == SearchScope::Users {
            self.move_search_user(5);
            return;
        }
        match self.page {
            Page::Repo => self.scroll_repo_pane(10),
            Page::Actions => {
                self.action_jobs_scroll =
                    (self.action_jobs_scroll + 10).min(self.action_jobs_scroll_max);
            }
            Page::Issues => self.move_issue_selection(5),
            Page::Commits => self.scroll_commit_message(10),
            Page::ReleaseDetail => {
                self.release_scroll = (self.release_scroll + 10).min(self.release_scroll_max);
            }
            Page::Notifications => self.move_notification_selection(5),
            Page::IssueDetail => self.issue_scroll_by(10),
            Page::Gists => self.gist_scroll_by(10),
            Page::Compare => self.compare_scroll_by(10),
            Page::Files => self.file_scroll_by(10),
            Page::Network => self.move_network_selection(5),
            Page::LocalClones => self.move_local_clone_selection(5),
            Page::Settings => self.move_settings_row(3),
            Page::Account => {}
            _ => self.next_list_page(),
        }
    }

    pub fn cycle_repo_pane(&mut self) {
        self.release_filter_focus = false;
        let order = [RepoPane::Tree, RepoPane::Releases, RepoPane::Readme];
        let enabled = |pane: RepoPane| match pane {
            RepoPane::Tree => self.config.show_file_tree,
            RepoPane::Readme => self.config.show_readme,
            RepoPane::Releases => true,
        };
        let start = order
            .iter()
            .position(|pane| *pane == self.repo_pane)
            .unwrap_or(1);
        for step in 1..=order.len() {
            let pane = order[(start + step) % order.len()];
            if enabled(pane) {
                self.repo_pane = pane;
                return;
            }
        }
    }

    pub fn set_repo_pane(&mut self, pane: RepoPane) {
        self.release_filter_focus = false;
        let available = match pane {
            RepoPane::Tree => self.config.show_file_tree,
            RepoPane::Readme => self.config.show_readme,
            RepoPane::Releases => true,
        };
        if available {
            self.repo_pane = pane;
        }
    }

    fn scroll_repo_pane(&mut self, delta: i32) {
        match self.repo_pane {
            RepoPane::Tree => {
                let max = self.tree_scroll_max as i32;
                self.tree_scroll = (self.tree_scroll as i32 + delta).clamp(0, max) as u16;
            }
            RepoPane::Readme => {
                let max = self.readme_scroll_max as i32;
                self.readme_scroll = (self.readme_scroll as i32 + delta).clamp(0, max) as u16;
            }
            RepoPane::Releases => {
                let max = self.page_scroll_max as i32;
                self.page_scroll = (self.page_scroll as i32 + delta).clamp(0, max) as u16;
            }
        }
    }

    fn set_repo_pane_scroll(&mut self, value: u16) {
        match self.repo_pane {
            RepoPane::Tree => {
                self.tree_scroll = if value == u16::MAX {
                    self.tree_scroll_max
                } else {
                    value
                };
            }
            RepoPane::Readme => {
                self.readme_scroll = if value == u16::MAX {
                    self.readme_scroll_max
                } else {
                    value
                };
            }
            RepoPane::Releases => {
                self.page_scroll = if value == u16::MAX {
                    self.page_scroll_max
                } else {
                    value
                };
            }
        }
    }

    fn key_left(&mut self) {
        match self.page {
            Page::Settings => self.adjust_settings(-1),
            Page::Files => self.file_scroll_x(-4),
            Page::Compare => self.focus_compare_side(CompareSide::Base),
            Page::Starred => self.cycle_star_folder_filter(-1),
            Page::Gists => {}
            _ => {}
        }
    }

    fn key_right(&mut self) {
        match self.page {
            Page::Settings => self.adjust_settings(1),
            Page::Files => self.file_scroll_x(4),
            Page::Compare => self.focus_compare_side(CompareSide::Head),
            Page::Starred => self.cycle_star_folder_filter(1),
            _ => {}
        }
    }

    fn adjust_settings(&mut self, direction: i32) {
        match (self.settings_category, self.settings_row) {
            (0, 0) => self.cycle_theme(direction),
            (0, 1) => self.toggle_transparent(),
            (0, 2) => self.cycle_default_page(direction),
            (1, 0) => self.toggle_file_tree(),
            (1, 1) => self.toggle_readme(),
            (1, 2) => self.toggle_language_icons(),
            (1, 3) => self.adjust_commit_limit(direction),
            (1, 4) => self.toggle_search_forks(),
            (2, 0) => self.adjust_ttl(TtlKind::Repositories, direction),
            (2, 1) => self.adjust_ttl(TtlKind::Detail, direction),
            (2, 2) => self.adjust_ttl(TtlKind::Search, direction),
            (5, 0) => self.toggle_release_default(ReleaseField::Draft),
            (5, 1) => self.toggle_release_default(ReleaseField::Prerelease),
            (5, 2) => self.toggle_release_default(ReleaseField::GenerateNotes),
            (5, 3) => self.toggle_release_default(ReleaseField::Latest),
            _ => {}
        }
    }

    fn activate_settings_row(&mut self) {
        match (self.settings_category, self.settings_row) {
            (0, 0) => self.open_themes(),
            (0, 1) => self.toggle_transparent(),
            (0, 2) => self.cycle_default_page(1),
            (1, 0) => self.toggle_file_tree(),
            (1, 1) => self.toggle_readme(),
            (1, 2) => self.toggle_language_icons(),
            (1, 3) => self.adjust_commit_limit(1),
            (1, 4) => self.toggle_search_forks(),
            (2, 0) => self.adjust_ttl(TtlKind::Repositories, 1),
            (2, 1) => self.adjust_ttl(TtlKind::Detail, 1),
            (2, 2) => self.adjust_ttl(TtlKind::Search, 1),
            (2, 3) => self.clear_cache(),
            (2, 4) => self.open_cache_manager(),
            (3, 0) => self.start_proxy_edit(),
            (4, 0) => self.start_download_dir_edit(),
            (4, 1) => self.start_clone_dir_edit(),
            (5, 0) => self.toggle_release_default(ReleaseField::Draft),
            (5, 1) => self.toggle_release_default(ReleaseField::Prerelease),
            (5, 2) => self.toggle_release_default(ReleaseField::GenerateNotes),
            (5, 3) => self.toggle_release_default(ReleaseField::Latest),
            _ => {}
        }
    }

    fn move_settings_category(&mut self, delta: i32) {
        let last = SETTINGS_CATEGORIES.len() as i32 - 1;
        self.settings_category = (self.settings_category as i32 + delta).clamp(0, last) as usize;
        self.settings_row = 0;
    }

    fn move_settings_row(&mut self, delta: i32) {
        let last = settings_category_len(self.settings_category) as i32 - 1;
        self.settings_row = (self.settings_row as i32 + delta).clamp(0, last) as usize;
    }

    pub fn cycle_default_page(&mut self, direction: i32) {
        let current = Page::from_default_name(&self.config.default_page);
        let index = Page::DEFAULT_PAGES
            .iter()
            .position(|page| *page == current)
            .unwrap_or(0) as i32;
        let next = (index + direction).rem_euclid(Page::DEFAULT_PAGES.len() as i32) as usize;
        let page = Page::DEFAULT_PAGES[next];
        self.config.default_page = page.default_name().to_string();
        self.config_dirty = true;
        self.settings_category = 0;
        self.settings_row = 2;
        self.set_status(
            StatusKind::Info,
            &format!(
                "下次启动会进「{}」，记得到设置页保存哦喵~",
                page.default_label()
            ),
        );
    }

    pub fn adjust_commit_limit(&mut self, direction: i32) {
        let step = 10_i64 * i64::from(direction.signum());
        let next = (self.config.commit_limit as i64 + step).clamp(10, 100);
        self.config.commit_limit = next as usize;
        self.config_dirty = true;
        // 每页条数变了，下次打开提交页就按新条数重新读第一页喵~
        self.commits_fetched_at = None;
        self.settings_category = 1;
        self.settings_row = 3;
        self.set_status(
            StatusKind::Info,
            &format!("提交页每次读 {} 条，记得到设置页保存哦喵~", next),
        );
    }

    pub fn cycle_theme(&mut self, direction: i32) {
        let index = self
            .themes
            .iter()
            .position(|flavor| *flavor == self.theme.flavor)
            .unwrap_or(0) as i32;
        let next = (index + direction).rem_euclid(self.themes.len() as i32) as usize;
        self.set_theme(self.themes[next].clone());
    }

    pub fn set_theme(&mut self, flavor: String) {
        if !Theme::exists(&self.paths, &flavor) {
            return;
        }
        let mut theme = Theme::load(&self.paths, &flavor);
        theme.transparent = self.config.transparent;
        self.theme = theme;
        self.config.theme = flavor;
        self.config_dirty = true;
        self.settings_category = 0;
        self.settings_row = 0;
        self.set_status(
            StatusKind::Info,
            &format!(
                "主题换成 {} 啦，记得到设置页保存哦喵~",
                self.theme.display_name()
            ),
        );
    }

    pub fn start_proxy_edit(&mut self) {
        self.editing_proxy = true;
        self.proxy_input = TextInput::new(self.config.proxy.clone());
        self.settings_category = 3;
        self.settings_row = 0;
    }

    pub fn start_download_dir_edit(&mut self) {
        self.editing_download_dir = true;
        self.download_input = TextInput::new(self.config.download_dir.clone());
        self.settings_category = 4;
        self.settings_row = 0;
    }

    pub fn start_clone_dir_edit(&mut self) {
        self.editing_clone_dir = true;
        self.clone_input = TextInput::new(self.config.clone_dir.clone());
        self.settings_category = 4;
        self.settings_row = 1;
    }

    fn commit_download_dir_edit(&mut self) {
        let value = self.download_input.value.trim().to_string();
        if value.is_empty() {
            self.set_status(StatusKind::Error, "下载目录不能空着呀，给人家一个路径嘛喵~");
            return;
        }
        let expanded = crate::config::expand_tilde(&value);
        if !expanded.is_absolute() {
            self.set_status(
                StatusKind::Error,
                "下载目录最好写绝对路径，或者用 ~/ 开头的路径哦喵~",
            );
            return;
        }
        self.config.download_dir = value;
        self.editing_download_dir = false;
        self.config_dirty = true;
        if let Err(error) = std::fs::create_dir_all(self.config.expanded_download_dir()) {
            self.set_status(
                StatusKind::Error,
                &format!("下载目录建不出来：{error}，换一个路径试试嘛喵~"),
            );
            return;
        }
        self.set_status(
            StatusKind::Info,
            &format!(
                "下载目录改成 {} 啦，记得保存哦喵~",
                self.download_path_label()
            ),
        );
    }

    fn commit_clone_dir_edit(&mut self) {
        let value = self.clone_input.value.trim().to_string();
        if value.is_empty() {
            self.set_status(StatusKind::Error, "克隆目录不能空着呀，给人家一个路径嘛喵~");
            return;
        }
        let expanded = crate::config::expand_tilde(&value);
        if !expanded.is_absolute() {
            self.set_status(
                StatusKind::Error,
                "克隆目录最好写绝对路径，或者用 ~/ 开头的路径哦喵~",
            );
            return;
        }
        self.config.clone_dir = value;
        self.editing_clone_dir = false;
        self.config_dirty = true;
        if let Err(error) = std::fs::create_dir_all(self.config.expanded_clone_dir()) {
            self.set_status(
                StatusKind::Error,
                &format!("克隆目录建不出来：{error}，换一个路径试试嘛喵~"),
            );
            return;
        }
        self.set_status(
            StatusKind::Info,
            &format!(
                "克隆目录改成 {} 啦，记得保存哦喵~",
                format::display_path(&self.config.expanded_clone_dir())
            ),
        );
    }

    pub fn toggle_file_tree(&mut self) {
        self.settings_category = 1;
        self.settings_row = 0;
        self.config.show_file_tree = !self.config.show_file_tree;
        self.config_dirty = true;
        if !self.config.show_file_tree && self.repo_pane == RepoPane::Tree {
            self.repo_pane = RepoPane::Releases;
        }
        if !self.config.show_file_tree {
            self.tree_fullscreen = false;
            self.releases_fullscreen = false;
        }
        if self.config.show_file_tree
            && self.page == Page::Repo
            && let Some(repo) = self.page_repo.clone()
        {
            self.schedule_repo_extras(&repo, false);
        }
        self.set_status(
            StatusKind::Info,
            if self.config.show_file_tree {
                "文件树预览打开啦，到仓库页就能看到呢喵~"
            } else {
                "文件树预览关掉啦喵~"
            },
        );
    }

    pub fn toggle_readme(&mut self) {
        self.settings_category = 1;
        self.settings_row = 1;
        self.config.show_readme = !self.config.show_readme;
        self.config_dirty = true;
        if !self.config.show_readme && self.repo_pane == RepoPane::Readme {
            self.repo_pane = RepoPane::Releases;
        }
        if self.config.show_readme
            && self.page == Page::Repo
            && let Some(repo) = self.page_repo.clone()
        {
            self.schedule_repo_extras(&repo, false);
        }
        self.set_status(
            StatusKind::Info,
            if self.config.show_readme {
                "README 预览打开啦，会放在仓库页最下面哦喵~"
            } else {
                "README 预览关掉啦喵~"
            },
        );
    }

    pub fn toggle_transparent(&mut self) {
        self.settings_category = 0;
        self.settings_row = 1;
        self.config.transparent = !self.config.transparent;
        self.theme.transparent = self.config.transparent;
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            if self.config.transparent {
                "透明背景打开啦，记得保存设置喵~"
            } else {
                "透明背景关掉啦喵~"
            },
        );
    }

    pub fn toggle_language_icons(&mut self) {
        self.settings_category = 1;
        self.settings_row = 2;
        self.config.language_icons = !self.config.language_icons;
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            if self.config.language_icons {
                "语言图标打开啦，没有图标语言还是会显示文字喵~"
            } else {
                "语言改回文字显示啦喵~"
            },
        );
    }

    /// 搜索要不要把 Fork 也算进去，默认关掉喵~
    pub fn toggle_search_forks(&mut self) {
        self.settings_category = 1;
        self.settings_row = 4;
        self.config.search_forks = !self.config.search_forks;
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            if self.config.search_forks {
                "搜索会把 Fork 也算进去啦，记得保存设置喵~"
            } else {
                "搜索只看本体仓库啦，Fork 先藏起来喵~"
            },
        );
    }

    pub fn toggle_release_default(&mut self, field: ReleaseField) {
        let row = match field {
            ReleaseField::Draft => 0,
            ReleaseField::Prerelease => 1,
            ReleaseField::GenerateNotes => 2,
            ReleaseField::Latest => 3,
            _ => return,
        };
        self.settings_category = 5;
        self.settings_row = row;
        let (enabled, label) = match field {
            ReleaseField::Draft => {
                self.config.release_default_draft = !self.config.release_default_draft;
                (self.config.release_default_draft, "默认草稿")
            }
            ReleaseField::Prerelease => {
                self.config.release_default_prerelease = !self.config.release_default_prerelease;
                (self.config.release_default_prerelease, "默认预发布")
            }
            ReleaseField::GenerateNotes => {
                self.config.release_default_generate_notes =
                    !self.config.release_default_generate_notes;
                (self.config.release_default_generate_notes, "默认自动说明")
            }
            ReleaseField::Latest => {
                self.config.release_default_latest = !self.config.release_default_latest;
                (self.config.release_default_latest, "默认标记最新")
            }
            _ => return,
        };
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            &format!(
                "{label}{}啦，下次打开发布表单就按这个来喵~",
                if enabled { "打开" } else { "关掉" }
            ),
        );
    }

    fn commit_proxy_edit(&mut self) {
        let value = self
            .proxy_input
            .value
            .trim()
            .trim_end_matches('/')
            .to_string();
        if !(value.starts_with("https://") || value.starts_with("http://")) {
            self.set_status(
                StatusKind::Error,
                "代理地址要以 http:// 或 https:// 开头哦喵~",
            );
            return;
        }
        self.config.proxy = value.clone();
        self.client.set_proxy(&value);
        self.editing_proxy = false;
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            "代理地址改好啦，保存之后才会写进配置文件哦喵~",
        );
    }

    pub fn adjust_ttl(&mut self, kind: TtlKind, direction: i32) {
        let current = match kind {
            TtlKind::Repositories => self.config.repos_ttl_secs,
            TtlKind::Detail => self.config.detail_ttl_secs,
            TtlKind::Search => self.config.search_ttl_secs,
        };
        let next = cycle_ttl(current, direction);
        match kind {
            TtlKind::Repositories => self.config.repos_ttl_secs = next,
            TtlKind::Detail => {
                self.config.detail_ttl_secs = next;
            }
            TtlKind::Search => self.config.search_ttl_secs = next,
        }
        self.settings_category = 2;
        self.settings_row = match kind {
            TtlKind::Repositories => 0,
            TtlKind::Detail => 1,
            TtlKind::Search => 2,
        };
        self.config_dirty = true;
        self.set_status(
            StatusKind::Info,
            &format!("缓存时间调成 {} 了，记得保存哦喵~", format::ttl_label(next)),
        );
    }

    pub fn save_config(&mut self, announce: bool) {
        if let Err(error) = self.config.save(&self.paths) {
            self.set_status(
                StatusKind::Error,
                &format!("配置文件没写进去呢：{error}喵~"),
            );
            return;
        }
        self.client.set_proxy(&self.config.proxy);
        let _ = std::fs::create_dir_all(self.config.expanded_download_dir());
        let _ = std::fs::create_dir_all(self.config.expanded_local_clone_dir());
        self.config_dirty = false;
        if announce {
            self.set_status(
                StatusKind::Ok,
                &format!(
                    "配置写好啦：{}喵~",
                    format::display_path(&self.paths.config_file())
                ),
            );
        }
    }

    pub fn clear_cache(&mut self) {
        match self.cache.clear() {
            Ok(()) => {
                self.cache_file_scroll = 0;
                if self.page == Page::Cache {
                    self.refresh_cache_page();
                } else {
                    self.refresh_cache_stats_now();
                }
                self.set_status(StatusKind::Ok, "缓存清干净啦，下次人家会重新取喵~");
            }
            Err(error) => self.set_status(StatusKind::Error, &format!("缓存没清掉呢：{error}喵~")),
        }
    }

    pub fn handle_settings_row(&mut self, row: usize) {
        self.settings_row =
            row.min(settings_category_len(self.settings_category).saturating_sub(1));
    }

    pub fn handle_settings_category(&mut self, category: usize) {
        self.settings_category = category.min(SETTINGS_CATEGORIES.len() - 1);
        self.settings_row = 0;
    }

    pub fn handle_paste(&mut self, text: &str) {
        if self.overlay == Some(Overlay::PublishRelease) {
            if let Some(draft) = self.release_draft.as_mut()
                && !draft.publishing
            {
                let field = draft.field;
                let multiline = field == ReleaseField::Notes;
                if let Some(input) = field.text_input_mut(draft) {
                    for ch in text.chars() {
                        if ch == '\r'
                            || (ch == '\n' && !multiline)
                            || (ch.is_control() && ch != '\n')
                        {
                            continue;
                        }
                        input.insert(ch);
                    }
                }
            }
            return;
        }
        if self.overlay == Some(Overlay::EditRepo) {
            if let Some(edit) = self.repo_edit.as_mut()
                && edit.editing
            {
                for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                    match edit.row {
                        0 => edit.name.insert(ch),
                        1 => edit.description.insert(ch),
                        2 => edit.homepage.insert(ch),
                        3 => edit.topics.insert(ch),
                        _ => {}
                    }
                }
            }
            return;
        }
        if self.overlay == Some(Overlay::LocalClone) {
            if self.local_clone_busy.is_none() {
                for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                    self.local_clone_input.insert(ch);
                }
            }
            return;
        }
        if self.overlay == Some(Overlay::RunWorkflow) {
            if self.workflow_running {
                return;
            }
            if self.workflow_ref_editing {
                for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                    self.workflow_ref.insert(ch);
                }
                return;
            }
            if self.workflow_inputs_editing {
                for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                    self.workflow_inputs.insert(ch);
                }
                return;
            }
        }
        if self.overlay == Some(Overlay::NewIssue) {
            if !self.new_issue_saving {
                let multiline = self.new_issue_body_focus;
                let input = self.active_new_issue_input();
                for ch in text.chars() {
                    if ch == '\r' {
                        continue;
                    }
                    if ch == '\n' && !multiline {
                        continue;
                    }
                    if !ch.is_control() {
                        input.insert(ch);
                    }
                }
            }
            return;
        }
        if self.overlay == Some(Overlay::NewPull) {
            if !self.pull_saving {
                let multiline = self.pull_field == PullField::Body;
                let input = if self.pull_field == PullField::Title {
                    &mut self.pull_title
                } else {
                    &mut self.pull_body
                };
                for ch in text.chars() {
                    if ch == '\r' {
                        continue;
                    }
                    if ch == '\n' && !multiline {
                        continue;
                    }
                    if !ch.is_control() || ch == '\n' {
                        input.insert(ch);
                    }
                }
            }
            return;
        }
        if self.overlay.is_some() {
            return;
        }
        if self.page == Page::IssueDetail && self.issue_comment_focus {
            if !self.issue_comment_saving {
                for ch in text.chars() {
                    if ch == '\r' {
                        continue;
                    }
                    if !ch.is_control() || ch == '\n' {
                        self.issue_comment_input.insert(ch);
                    }
                }
            }
            return;
        }
        if self.editing_download_dir {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.download_input.insert(ch);
            }
        } else if self.editing_local_clone_dir {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.local_clone_dir_input.insert(ch);
            }
        } else if self.editing_proxy {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.proxy_input.insert(ch);
            }
        } else if self.release_filter_focus {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.release_filter.insert(ch);
            }
            self.page_scroll = 0;
        } else if self.release_asset_filter_focus {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.release_asset_filter.insert(ch);
            }
            self.clamp_release_asset_selection();
        } else if self.list_filter_focus {
            let page = self.page;
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.filter_for_mut(page).insert(ch);
            }
            self.clamp_selection();
        } else if self.search_focus {
            for ch in text.chars().filter(|ch| *ch != '\n' && *ch != '\r') {
                self.search_input.insert(ch);
            }
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Moved => {
                self.hover = self
                    .hit_at(mouse.column, mouse.row)
                    .map(|hit| hit.action.clone());
            }
            MouseEventKind::ScrollUp => self.scroll(mouse.column, mouse.row, -1),
            MouseEventKind::ScrollDown => self.scroll(mouse.column, mouse.row, 1),
            MouseEventKind::Down(MouseButton::Left) => {
                if self.overlay == Some(Overlay::Languages) {
                    if let Some(hit) = self.hit_at(mouse.column, mouse.row).cloned() {
                        self.handle_action(hit.action);
                    } else if !self
                        .layout
                        .contains(self.layout.overlay, mouse.column, mouse.row)
                    {
                        self.close_language_overlay();
                    }
                    return;
                }
                if self.overlay == Some(Overlay::PublishRelease) {
                    let busy = self
                        .release_draft
                        .as_ref()
                        .is_some_and(|draft| draft.publishing);
                    if busy {
                        return;
                    }
                    if let Some(hit) = self.hit_at(mouse.column, mouse.row).cloned() {
                        self.handle_action(hit.action);
                    } else if !self
                        .layout
                        .contains(self.layout.overlay, mouse.column, mouse.row)
                    {
                        self.overlay = None;
                        self.release_draft = None;
                    }
                    return;
                }
                if let Some(hit) = self.hit_at(mouse.column, mouse.row).cloned() {
                    self.handle_action(hit.action);
                }
            }
            _ => {}
        }
    }

    fn hit_at(&self, x: u16, y: u16) -> Option<&HitBox> {
        self.hitboxes.iter().rev().find(|hit| {
            x >= hit.rect.x
                && x < hit.rect.x.saturating_add(hit.rect.width)
                && y >= hit.rect.y
                && y < hit.rect.y.saturating_add(hit.rect.height)
        })
    }

    pub fn handle_action(&mut self, action: Action) {
        match action {
            Action::Navigate(page) => self.navigate(page),
            Action::SelectVisible(index) => {
                let key = format!("{}:{}", self.page.title(), index);
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.search_focus = false;
                self.list_filter_focus = false;
                self.select_visible(index);
                if double {
                    self.open_repo_page();
                }
            }
            Action::Language(language) => self.set_language(language),
            Action::SetRepoSort(sort) => self.set_repo_sort(sort),
            Action::SetStarSort(sort) => self.set_star_sort(sort),
            Action::SetSearchSort(sort) => self.set_search_sort(sort),
            Action::SetSearchScope(scope) => self.set_search_scope(scope),
            Action::SetSearchUserSort(sort) => self.set_search_user_sort(sort),
            Action::SelectSearchUser(index) => {
                let key = format!("search-user:{index}");
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.search_focus = false;
                self.select_search_user(index);
                if double {
                    self.open_selected_search_user();
                }
            }
            Action::SetTrendingPeriod(period) => self.set_trending_period(period),
            Action::ToggleReadmeFullscreen => self.toggle_readme_fullscreen(),
            Action::SearchFocus => self.focus_search(),
            Action::ListFilterFocus => self.focus_list_filter(),
            Action::ReleaseFilterFocus => self.focus_release_filter(),
            Action::ReleaseAssetFilterFocus => self.focus_release_asset_filter(),
            Action::SearchHistory(query) => self.select_search_history(query),
            Action::SubmitSearch => self.submit_search(),
            Action::ClearSearchHistory => self.clear_search_history(),
            Action::ResetSearch => self.reset_search(),
            Action::OpenPage => self.open_repo_page(),
            Action::Back => {
                if self.overlay == Some(Overlay::Backlog) {
                    self.overlay = None;
                } else if self.page == Page::CommitFile {
                    self.close_commit_file_page();
                } else if self.page == Page::CommitDetail {
                    self.close_commit_detail();
                } else {
                    self.go_back();
                }
            }
            Action::Refresh => {
                if self.overlay == Some(Overlay::Backlog) {
                    self.refresh_backlog();
                } else {
                    self.refresh_current();
                }
            }
            Action::OpenCurrent => self.open_current(),
            Action::RepoActionsLeft => {
                self.repo_actions_offset = self.repo_actions_offset.saturating_sub(1)
            }
            Action::RepoActionsRight => self.repo_actions_offset += 1,
            Action::CopyClone => self.copy_clone(),
            Action::CopyRepoUrl => self.copy_repo_url(),
            Action::SetTheme(flavor) => self.set_theme(flavor),
            Action::CycleTheme => self.cycle_theme(1),
            Action::OpenThemes => self.open_themes(),
            Action::OpenPalette => self.open_palette(),
            Action::OpenHelp => self.overlay = Some(Overlay::Help),
            Action::SetHelpCategory(index) => {
                self.help_category = index.min(HELP_SECTIONS.len().saturating_sub(1));
            }
            Action::RandomRepo => self.random_repo(),
            Action::TogglePin => self.toggle_pin(),
            Action::OpenPin(index) => self.open_home_item(index),
            Action::NavLeft => self.nav_offset = self.nav_offset.saturating_sub(1),
            Action::NavRight => self.nav_offset = (self.nav_offset + 1).min(9),
            Action::StartProxyEdit => self.start_proxy_edit(),
            Action::StartDownloadDirEdit => self.start_download_dir_edit(),
            Action::StartCloneDirEdit => self.start_clone_dir_edit(),
            Action::CloneRepo => self.clone_current_repo(),
            Action::ConfirmClone => self.confirm_clone_repo(),
            Action::CloneLocalRepo => self.start_local_clone_for_repo(),
            Action::ConfirmLocalClone => self.confirm_local_clone(),
            Action::RefreshLocalClones => self.refresh_local_clones(true),
            Action::SelectLocalClone(index) => {
                let key = format!("{}:{}", self.page.title(), index);
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.select_local_clone(index);
                if double {
                    self.enter_selected_local_clone();
                }
            }
            Action::EnterLocalClone => self.enter_selected_local_clone(),
            Action::PullLocalClone => self.pull_selected_local_clone(),
            Action::CheckLocalClone => self.check_selected_local_clone(),
            Action::DeleteLocalClone => self.open_delete_local_clone(),
            Action::ConfirmDeleteLocalClone => self.confirm_delete_local_clone(),
            Action::OpenLocalCloneDir => self.open_local_clone_dir(),
            Action::OpenLocalClonesDir => self.open_local_clones_root(),
            Action::OpenLocalCloneBranches => self.open_local_clone_branches(),
            Action::SelectLocalBranch(index) => self.select_local_branch(index),
            Action::CopyLocalClonePath => self.copy_local_clone_path(),
            Action::OpenLocalCloneRemote => self.open_selected_local_clone_remote(),
            Action::StartLocalClone => self.start_local_clone(),
            Action::StartLocalCloneDirEdit => self.start_local_clone_dir_edit(),
            Action::ToggleFileTree => self.toggle_file_tree(),
            Action::FocusTreeSearch => self.focus_tree_search(),
            Action::OpenTreeSearch(index) => self.open_tree_search_entry(index),
            Action::ToggleFileMarkdown => self.toggle_file_markdown(),
            Action::FocusFileMdSearch => self.focus_file_md_search(),
            Action::FileMdNextMatch => self.move_file_md_match(1),
            Action::FileMdPrevMatch => self.move_file_md_match(-1),
            Action::ToggleReadme => self.toggle_readme(),
            Action::ToggleTransparent => self.toggle_transparent(),
            Action::ToggleLanguageIcons => self.toggle_language_icons(),
            Action::Ttl(kind, direction) => self.adjust_ttl(kind, direction),
            Action::ClearCache => self.clear_cache(),
            Action::SaveConfig => self.save_config(true),
            Action::OpenDownloadDir => self.open_download_dir(),
            Action::OpenBacklog => self.open_backlog(),
            Action::SelectDownload(index) => {
                self.select_download(index);
                let key = format!("{}:{}", self.page.title(), index);
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                if double {
                    self.open_selected_download();
                }
            }
            Action::OpenDownloadFile => self.open_selected_download(),
            Action::OpenDownloadLocation => self.open_download_location(),
            Action::CopyDownloadPath => self.copy_download_path(),
            Action::ClearDownloadHistory => self.clear_download_history(),
            Action::SetSettingsRow(row) => self.handle_settings_row(row),
            Action::SetSettingsCategory(category) => self.handle_settings_category(category),
            Action::CommitLimit(direction) => {
                self.settings_category = 1;
                self.settings_row = 3;
                self.adjust_commit_limit(direction);
            }
            Action::OpenLanguages => self.open_languages(),
            Action::DownloadAsset { release, asset } => self.download_asset(release, asset),
            Action::DownloadSource => self.download_source_zip(),
            Action::OpenReleasePage(index) => self.open_release_page(index),
            Action::OpenReleaseDetail(index) => self.open_release_detail(index),
            Action::OpenTreePath { path, directory } => self.open_tree_path(&path, directory),
            Action::DownloadTreeDir => self.download_tree_dir(),
            Action::ToggleTreeFullscreen => self.toggle_tree_fullscreen(),
            Action::ToggleReleasesFullscreen => self.toggle_releases_fullscreen(),
            Action::FocusRepoPane(pane) => self.set_repo_pane(pane),
            Action::OpenExternal(url) => self.open_external_url(&url),
            Action::CopyCommitHash => self.copy_commit_sha(),
            Action::OpenProfile(login) => self.open_user_profile(login),
            Action::ForkRepo => self.open_fork_repo(),
            Action::ConfirmFork => self.confirm_fork_repo(),
            Action::DeleteRepo => self.open_delete_repo(),
            Action::ConfirmDeleteRepo => self.confirm_delete_repo(),
            Action::ToggleStar => self.toggle_current_star(),
            Action::OpenStarFolders => self.open_star_folders(),
            Action::SetStarFolder(filter) => self.set_star_folder_filter(filter),
            Action::SelectStarFolder(index) => self.select_star_folder(index),
            Action::ToggleStarFolderTarget => self.toggle_star_folder_target(),
            Action::ApplyStarFolder => self.apply_star_folder_selection(),
            Action::StartNewStarFolder => self.start_new_star_folder(),
            Action::StartAddStarFolderRepo => self.start_add_star_folder_repo(),
            Action::StartRenameStarFolder => self.start_rename_star_folder(),
            Action::DeleteStarFolder => self.delete_star_folder(),
            Action::CloseOverlay => {
                if self.overlay == Some(Overlay::NewIssue) && self.new_issue_saving {
                    return;
                }
                if self.overlay == Some(Overlay::NewGist) && self.gist_saving {
                    return;
                }
                if self.overlay == Some(Overlay::NewPull) && self.pull_saving {
                    return;
                }
                if self.overlay == Some(Overlay::DeleteGist) && self.gist_deleting {
                    return;
                }
                if self.overlay == Some(Overlay::DeleteLocalClone)
                    && self.local_clone_busy.is_some()
                {
                    return;
                }
                if self.overlay == Some(Overlay::MergePr) && self.issue_action_loading {
                    return;
                }
                if self.overlay == Some(Overlay::PublishRelease)
                    && self
                        .release_draft
                        .as_ref()
                        .is_some_and(|draft| draft.publishing)
                {
                    return;
                }
                self.close_language_overlay();
                self.repo_edit = None;
                self.release_draft = None;
                self.release_asset_delete = None;
                self.release_asset_deleting = false;
                self.release_asset_error = None;
                self.delete_repo = None;
                self.clone_target = None;
                self.local_clone_delete = None;
                self.local_clone_error = None;
                self.cancel_run = None;
                self.overlay = None;
            }
            Action::PrevListPage => self.prev_list_page(),
            Action::NextListPage => self.next_list_page(),
            Action::OpenRepoEdit => self.open_repo_edit(),
            Action::EditRepoRow(row) => {
                let row = row.min(REPO_EDIT_LAST_ROW);
                if let Some(edit) = self.repo_edit.as_mut() {
                    edit.row = row;
                    edit.editing = row <= 4;
                }
                match row {
                    5 => self.toggle_repo_visibility(),
                    6 => self.toggle_repo_archived(),
                    7..=REPO_EDIT_LAST_ROW => self.toggle_repo_flag(row),
                    _ => {}
                }
            }
            Action::SaveRepoEdit => self.save_repo_edit(),
            Action::OpenPublishRelease => self.open_publish_release(),
            Action::EditRelease => self.open_edit_release(),
            Action::DeleteReleaseAsset => self.open_delete_release_asset(),
            Action::ConfirmDeleteReleaseAsset => self.confirm_delete_release_asset(),
            Action::ToggleReleaseDefault(field) => self.toggle_release_default(field),
            Action::FocusReleaseField(field) => {
                if let Some(draft) = self.release_draft.as_mut() {
                    draft.field = field;
                    match field {
                        ReleaseField::Tag => draft.tag.end(),
                        ReleaseField::Title => draft.title.end(),
                        ReleaseField::Target => draft.target.end(),
                        ReleaseField::Assets => draft.assets.end(),
                        ReleaseField::Notes => draft.notes.end(),
                        _ => {}
                    }
                }
            }
            Action::ToggleReleaseField(field) => self.toggle_release_field(field),
            Action::ToggleReleaseEditAsset(index) => {
                if let Some(draft) = self.release_draft.as_mut() {
                    draft.field = ReleaseField::ExistingAssets;
                    draft.asset_selected = index;
                    draft.toggle_existing_asset_delete(index);
                }
            }
            Action::SubmitRelease => self.submit_release(),
            Action::ConfirmRelease => self.confirm_release(),
            Action::ClearReleaseDraft => self.clear_release_draft(),
            Action::RefreshRateLimit => self.fetch_rate_limit(true),
            Action::OpenActions => self.open_actions(),
            Action::OpenBranches => self.open_branches(),
            Action::ChooseBranch(branch) => self.choose_branch(branch),
            Action::CopyBranchName => self.copy_branch_name(),
            Action::OpenBranchTree => self.open_selected_branch_page(),
            Action::FocusBranchFilter => {
                self.branch_filter_focus = true;
                self.list_filter_focus = false;
            }
            Action::OpenCommits => self.open_commits(),
            Action::SelectActionRun(index) => {
                let key = format!("action-run:{index}");
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.select_action_run(index);
                if double {
                    self.open_action_run_detail();
                }
            }
            Action::SelectActionJob(index) => {
                if self.page == Page::ActionRunDetail {
                    self.action_detail_focus = ActionDetailFocus::Jobs;
                    self.select_action_detail_job(index);
                }
            }
            Action::SelectActionArtifact(index) => {
                if self.page == Page::ActionRunDetail {
                    self.action_detail_focus = ActionDetailFocus::Artifacts;
                    self.select_action_artifact(index);
                }
            }
            Action::OpenActionJobLog => {
                if self.page == Page::ActionRunDetail {
                    self.open_action_detail_job();
                } else if self.page == Page::ActionJobLog {
                    self.refresh_action_job_log();
                }
            }
            Action::DownloadActionArtifact => self.download_selected_action_artifact(),
            Action::FocusActionLogSearch => {
                if self.page == Page::ActionJobLog {
                    self.focus_action_log_search();
                }
            }
            Action::OpenIssues => self.open_issues(IssueKind::Issues),
            Action::OpenPullRequests => self.open_issues(IssueKind::PullRequests),
            Action::SelectIssue(index) => {
                let key = format!("{}:{}", self.page.title(), index);
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.select_issue(index);
                if double {
                    self.open_selected_issue();
                }
            }
            Action::SelectCommit(index) => {
                let key = format!("commit:{index}");
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.select_commit(index);
                if double {
                    self.open_commit_detail_view();
                }
            }
            Action::OpenCommitFile(index) => self.open_commit_file(index),
            Action::SetIssueKind(kind) => self.set_issue_kind(kind),
            Action::SetIssueState(state) => self.set_issue_state(state),
            Action::SelectNotification(index) => {
                let key = format!("{}:{}", self.page.title(), index);
                let now = Instant::now();
                let double = self
                    .last_click
                    .as_ref()
                    .map(|(at, last)| at.elapsed() < Duration::from_millis(420) && last == &key)
                    .unwrap_or(false);
                self.last_click = Some((now, key));
                self.select_notification(index);
                if double {
                    self.open_selected_notification_detail();
                }
            }
            Action::SetNotificationFilter(all) => self.set_notification_filter(all),
            Action::MarkNotificationRead => self.mark_selected_notification_read(),
            Action::MarkAllNotificationsRead => self.mark_all_notifications_read(),
            Action::ToggleIssueState => self.toggle_issue_state(),
            Action::FocusIssueComment => self.start_issue_comment(),
            Action::SubmitIssueComment => self.submit_issue_comment(),
            Action::MergePull => self.open_merge_confirm(),
            Action::ConfirmMergePull => self.confirm_merge_pull(),
            Action::OpenNetwork => self.open_network(None),
            Action::OpenNetworkTab(tab) => self.open_network_tab(tab),
            Action::SelectGist(index) => self.select_gist(index),
            Action::SelectGistFile(index) => {
                let count = self.gist_file_names().len();
                if count > 0 {
                    self.gist_file_selected = index.min(count - 1);
                    self.gist_scroll = 0;
                }
            }
            Action::StartNewGist => self.open_new_gist(),
            Action::DeleteGist => self.open_delete_gist(),
            Action::ConfirmDeleteGist => self.confirm_delete_gist(),
            Action::ToggleGistPublic => self.gist_public = !self.gist_public,
            Action::FocusGistField(field) => self.gist_field = field,
            Action::SubmitNewGist => self.submit_new_gist(),
            Action::CopyGistUrl => self.copy_gist_url(),
            Action::RefreshGists => self.fetch_gists(true),
            Action::SelectCompareRow(index) => self.select_compare_row(index),
            Action::PickCompareBranch(side) => self.open_compare_branches(side),
            Action::RefreshCompare => self.fetch_compare(),
            Action::ToggleCompareView => self.toggle_compare_view(),
            Action::StartNewPull => self.start_new_pull(),
            Action::ConfirmNewPull => self.submit_new_pull(),
            Action::TogglePullDraft => self.pull_draft = !self.pull_draft,
            Action::FocusPullField(field) => self.pull_field = field,
            Action::SelectNetwork(index) => self.select_network_row(index),
            Action::SetNetworkTab(tab) => self.set_network_tab(tab),
            Action::ToggleFollow => self.toggle_follow(),
            Action::ToggleFileWrap => self.toggle_file_wrap(),
            Action::CopyFilePath => self.copy_file_path(),
            Action::DownloadFile => self.download_file(),
            Action::OpenCacheManager => self.open_cache_manager(),
            Action::ClearCacheGroup(index) => self.clear_cache_group(index),
            Action::ClearCacheAll => self.clear_cache(),
            Action::PruneCacheGroup(index) => self.prune_cache_group(index),
            Action::PruneCacheAll => self.prune_all_cache(),
            Action::CopyCacheDir => self.copy_cache_dir(),
            Action::SelectCacheRow(index) => {
                let last = cache_groups().len().saturating_sub(1);
                self.cache_row = index.min(last);
                self.cache_file_scroll = 0;
            }
            Action::OpenCacheDir => self.open_cache_dir(),
            Action::OpenRepoStats => self.open_repo_stats(),
            Action::ToggleSearchForks => self.toggle_search_forks(),
            Action::OpenTopics => self.open_topics(),
            Action::OpenTags => self.open_tags(),
            Action::OpenForks => self.open_forks(),
            Action::OpenUserStars => self.open_user_stars(),
            Action::OpenStargazers => self.open_stargazers(),
            Action::SelectUserStar(index) => self.select_user_star(index),
            Action::SelectStargazer(index) => self.select_stargazer(index),
            Action::OpenStargazerProfile => self.open_selected_stargazer(),
            Action::OpenStargazerBrowser => self.open_selected_stargazer_page(),
            Action::FocusUserStarFilter => self.focus_user_star_filter(),
            Action::FocusStargazerFilter => self.focus_stargazer_filter(),
            Action::SelectFork(index) => self.select_fork(index),
            Action::OpenFork => self.open_selected_fork(),
            Action::OpenForkBrowser => self.open_fork_browser(),
            Action::CopyForkClone => self.copy_fork_clone(),
            Action::OpenTagPage => self.open_selected_tag_page(),
            Action::SelectTag(index) => self.select_tag(index),
            Action::CopyTagName => self.copy_selected_tag_name(),
            Action::DownloadTagZip => self.download_selected_tag_archive(true),
            Action::DownloadTagTarball => self.download_selected_tag_archive(false),
            Action::CopySsh => self.copy_ssh_clone(),
            Action::CopyFullName => self.copy_full_name(),
            Action::CopyAssetUrl { asset } => {
                self.release_asset_selected = asset;
                self.copy_selected_asset_url();
            }
            Action::FocusIssueFilter => {
                self.issue_filter_focus = true;
                self.list_filter_focus = false;
            }
            Action::FocusCommitFilter => {
                self.commit_filter_focus = true;
                self.list_filter_focus = false;
            }
            Action::RerunActionRun => {
                if self.page == Page::ActionRunDetail {
                    self.sync_action_selection_to_detail();
                }
                self.rerun_action_run();
            }
            Action::CancelActionRun => {
                if self.page == Page::ActionRunDetail {
                    self.sync_action_selection_to_detail();
                }
                self.open_cancel_action_run();
            }
            Action::ConfirmCancelRun => self.confirm_cancel_action_run(),
            Action::StartNewIssue => self.open_new_issue(),
            Action::FocusNewIssue(body) => self.new_issue_body_focus = body,
            Action::SubmitNewIssue => self.submit_new_issue(),
            Action::OpenWorkflowRunner => self.open_workflow_runner(),
            Action::SelectWorkflow(index) => {
                if !self.workflow_running {
                    let last = self.action_workflows.len().saturating_sub(1);
                    self.workflow_selected = index.min(last);
                }
            }
            Action::EditWorkflowRef => {
                if !self.workflow_running {
                    self.workflow_ref_editing = true;
                    self.workflow_inputs_editing = false;
                }
            }
            Action::EditWorkflowInputs => {
                if !self.workflow_running {
                    self.workflow_inputs_editing = true;
                    self.workflow_ref_editing = false;
                }
            }
            Action::RunWorkflow => self.dispatch_selected_workflow(),
            Action::RefreshWorkflows => {
                if !self.workflow_running {
                    self.fetch_workflows(true);
                }
            }
        }
    }

    pub fn quit(&mut self) {
        if self.editing_download_dir {
            self.commit_download_dir_edit();
        }
        if self.editing_clone_dir {
            self.commit_clone_dir_edit();
        }
        if self.editing_local_clone_dir {
            self.commit_local_clone_dir_edit();
        }
        if self.editing_proxy {
            self.commit_proxy_edit();
        }
        if self.config_dirty {
            self.save_config(false);
        }
        self.should_quit = true;
    }
}

fn should_schedule_selected_detail(page: Page) -> bool {
    matches!(
        page,
        Page::Repositories | Page::Starred | Page::Search | Page::Trending
    )
}

fn return_page_when_opening(current: Page, return_page: Page) -> Page {
    if current.is_repo_page() {
        return_page
    } else {
        current
    }
}

fn notification_issue(item: &Notification) -> Option<(Repo, Issue)> {
    if !item.is_thread_subject() {
        return None;
    }
    let number = item.subject_number()?;
    let mut repo = item.repository.clone();
    if repo.display_full_name().trim().is_empty() {
        let full_name = item.subject_repo_full_name()?;
        repo.name = full_name.rsplit('/').next()?.to_string();
        repo.full_name = full_name;
    }
    let issue = Issue {
        number,
        title: item.subject.title.clone(),
        state: "open".to_string(),
        html_url: item.html_url(),
        pull_request: (item.subject.subject_type == "PullRequest").then(PullRequestLink::default),
        ..Default::default()
    };
    Some((repo, issue))
}

fn back_target(page: Page, return_page: Page, has_repo: bool) -> Option<Page> {
    if !page.is_repo_page() {
        return None;
    }
    if page != Page::Repo && has_repo {
        return Some(Page::Repo);
    }
    if return_page.is_repo_page() {
        Some(Page::Repositories)
    } else {
        Some(return_page)
    }
}

fn tree_recursive_cache_key(name: &str, branch: &str) -> String {
    format!("tree_recursive_{}_{}", key_part(name), key_part(branch))
}

fn tree_dir_cache_key(name: &str, branch: &str, dir: &str) -> String {
    format!(
        "tree_{}_{}_{}",
        key_part(name),
        key_part(branch),
        key_part(dir.trim_matches('/'))
    )
}

fn readme_cache_key(name: &str, branch: &str) -> String {
    format!("readme_{}_{}", key_part(name), key_part(branch))
}

fn branches_cache_key(name: &str) -> String {
    format!("branches_{}", key_part(name))
}

fn commits_cache_key(name: &str, branch: &str) -> String {
    format!("commits_{}_{}", key_part(name), key_part(branch))
}

fn actions_cache_key(name: &str) -> String {
    format!("actions_{}", key_part(name))
}

fn action_jobs_cache_key(run_id: u64) -> String {
    format!("actions_jobs_{run_id}")
}

fn action_artifacts_cache_key(run_id: u64) -> String {
    format!("actions_artifacts_{run_id}")
}

fn workflows_cache_key(name: &str) -> String {
    format!("actions_workflows_{}", key_part(name))
}

fn user_stars_cache_key(login: &str) -> String {
    format!("user_stars_{}", key_part(login))
}

fn stargazers_cache_key(name: &str) -> String {
    format!("stargazers_{}", key_part(name))
}

fn languages_cache_key(name: &str) -> String {
    format!("languages_{}", key_part(name))
}

fn commit_detail_cache_key(name: &str, sha: &str) -> String {
    format!("commit_{}_{}", key_part(name), key_part(sha))
}

fn issues_cache_key(name: &str, state: IssueState) -> String {
    format!("issues_{}_{}", key_part(name), state.api_value())
}

fn issue_detail_cache_key(name: &str, number: u64) -> String {
    format!("issues_detail_{}_{number}", key_part(name))
}

fn issue_comments_cache_key(name: &str, number: u64) -> String {
    format!("issues_comments_{}_{number}", key_part(name))
}

fn issue_timeline_cache_key(name: &str, number: u64) -> String {
    format!("issues_timeline_{}_{number}", key_part(name))
}

fn pull_files_cache_key(name: &str, number: u64) -> String {
    format!("pr_files_{}_{number}", key_part(name))
}

fn notifications_cache_key(all: bool) -> String {
    format!("notifications_{}", if all { "all" } else { "unread" })
}

fn trending_key(period: TrendingPeriod) -> String {
    search_key(&format!("trending:{}", period.key()), "stars")
}

fn user_search_key(query: &str, sort: UserSort) -> String {
    search_key(&format!("users:{query}"), sort.key())
}

/// 搜索缓存的 key 要把「包含 Fork」也算进去，不然开关一切就串味啦喵~
fn repo_search_key(query: &str, sort: SearchSort, include_forks: bool) -> String {
    if include_forks {
        search_key(&format!("{query}|fork:1"), sort.key())
    } else {
        search_key(query, sort.key())
    }
}

fn parse_workflow_inputs(raw: &str) -> Result<Option<serde_json::Value>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return Ok(None);
    }
    let value: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|err| format!("inputs 要写成 JSON 对象喵~（{err}）"))?;
    match value {
        serde_json::Value::Object(map) if !map.is_empty() => {
            Ok(Some(serde_json::Value::Object(map)))
        }
        serde_json::Value::Object(_) => Ok(None),
        _ => Err(r#"inputs 要写成 JSON 对象，比如 {"env":"prod"}喵~"#.to_string()),
    }
}

fn safe_download_name(name: &str) -> String {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("download");
    let mut out: String = base
        .chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        .take(180)
        .collect();
    out = out.trim().trim_matches('.').to_string();
    if out.is_empty() {
        "download".to_string()
    } else {
        out
    }
}

fn unique_download_path(
    directory: &std::path::Path,
    filename: &str,
    reserved: &[std::path::PathBuf],
) -> std::path::PathBuf {
    let taken = |path: &std::path::Path| {
        path.exists() || reserved.iter().any(|item| item.as_path() == path)
    };
    let path = directory.join(filename);
    if !taken(&path) {
        return path;
    }
    let path_buf = std::path::Path::new(filename);
    let stem = path_buf
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(filename);
    let extension = path_buf
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    for index in 1..=10_000 {
        let candidate = directory.join(format!("{stem} ({index}){extension}"));
        if !taken(&candidate) {
            return candidate;
        }
    }
    directory.join(format!("{stem}-{}{extension}", std::process::id()))
}

fn sort_star_indices(raw: &[Repo], indices: &mut [usize], sort: StarSort) {
    match sort {
        StarSort::Starred => indices.sort_by(|left, right| {
            let a = raw[*left].starred_at.as_deref();
            let b = raw[*right].starred_at.as_deref();
            match (a, b) {
                (Some(a), Some(b)) => b.cmp(a),
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Less,
                (Some(_), None) => std::cmp::Ordering::Greater,
            }
        }),
        StarSort::Updated => sort_indices(raw, indices, RepoSort::Updated),
        StarSort::Stars => sort_indices(raw, indices, RepoSort::Stars),
        StarSort::Name => sort_indices(raw, indices, RepoSort::Name),
    }
}

fn sort_indices(raw: &[Repo], indices: &mut [usize], sort: RepoSort) {
    indices.sort_by(|left, right| {
        let a = &raw[*left];
        let b = &raw[*right];
        match sort {
            RepoSort::Updated => b.updated_at().cmp(a.updated_at()),
            RepoSort::Stars => b.stargazers_count.cmp(&a.stargazers_count),
            RepoSort::Name => a
                .display_full_name()
                .to_ascii_lowercase()
                .cmp(&b.display_full_name().to_ascii_lowercase()),
        }
    });
}

fn repos_cache_key(login: &str) -> String {
    format!("repos_{}", key_part(login))
}

fn starred_cache_key(login: &str) -> String {
    format!("starred_{}", key_part(login))
}

fn cycle_ttl(current: u64, direction: i32) -> u64 {
    const STEPS: [u64; 8] = [60, 300, 600, 900, 1800, 3600, 21_600, 86_400];
    let position = STEPS
        .iter()
        .position(|value| *value >= current)
        .unwrap_or(STEPS.len() - 1) as i32;
    let next = (position + direction).clamp(0, STEPS.len() as i32 - 1) as usize;
    STEPS[next]
}

fn page_count(len: usize, size: usize) -> usize {
    len.div_ceil(size.max(1)).max(1)
}

fn page_index(selected: usize, size: usize) -> usize {
    selected / size.max(1)
}

fn page_start(selected: usize, size: usize) -> usize {
    page_index(selected, size) * size.max(1)
}

fn run_git_clone(url: &str, destination: &std::path::Path) -> Result<(), String> {
    let output = std::process::Command::new("git")
        .arg("clone")
        .arg("--")
        .arg(url)
        .arg(destination)
        .output()
        .map_err(|err| format!("跑不了 git 喵~：{err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if detail.is_empty() {
        "git clone 没有成功喵~".to_string()
    } else {
        detail
    })
}

fn open_external(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };
    command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("没能调起浏览器：{error}喵~"))
}

/// 标签列表变成 sha -> 标签名 的小字典，提交页一眼就知道哪个提交被打了 tag 喵~
fn build_tag_map(tags: &[Tag]) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for tag in tags {
        let sha = tag.commit.sha.trim();
        if sha.is_empty() || tag.name.trim().is_empty() {
            continue;
        }
        map.entry(sha.to_string())
            .or_default()
            .push(tag.name.clone());
    }
    for names in map.values_mut() {
        names.sort();
        names.dedup();
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_cycle_clamps() {
        assert_eq!(cycle_ttl(60, -1), 60);
        assert_eq!(cycle_ttl(60, 1), 300);
        assert_eq!(cycle_ttl(300, 1), 600);
        assert_eq!(cycle_ttl(86_400, 1), 86_400);
    }

    #[test]
    fn download_names_are_safe() {
        assert_eq!(safe_download_name("../../evil.tar.gz"), "evil.tar.gz");
        assert_eq!(safe_download_name("a/b/c.zip"), "c.zip");
        assert_eq!(safe_download_name(""), "download");
        assert!(!safe_download_name("a:b?.zip").contains(':'));
    }

    #[test]
    fn unique_download_path_keeps_existing_files() {
        let dir = std::env::temp_dir().join(format!("gitx-download-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = unique_download_path(&dir, "app.zip", &[]);
        assert_eq!(first.file_name().unwrap(), "app.zip");
        std::fs::write(&first, b"x").unwrap();
        let second = unique_download_path(&dir, "app.zip", &[]);
        assert_eq!(second.file_name().unwrap(), "app (1).zip");
        let third = unique_download_path(&dir, "app.zip", std::slice::from_ref(&second));
        assert_eq!(third.file_name().unwrap(), "app (2).zip");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tree_selection_opens_folders_and_goes_parent() {
        let dir = std::env::temp_dir().join(format!("gitx-tree-nav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.config.show_file_tree = true;
        app.page = Page::Repo;
        app.repo_pane = RepoPane::Tree;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        app.tree = Some(TreeResponse {
            tree: vec![
                TreeEntry {
                    path: "README.md".to_string(),
                    kind: "blob".to_string(),
                    ..Default::default()
                },
                TreeEntry {
                    path: "src".to_string(),
                    kind: "tree".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        app.tree_dirs.insert(
            String::new(),
            app.tree.as_ref().unwrap().tree.clone(),
        );
        app.tree_dirs.insert(
            "src".to_string(),
            vec![TreeEntry {
                path: "src/main.rs".to_string(),
                kind: "blob".to_string(),
                ..Default::default()
            }],
        );
        assert_eq!(app.tree_row_count(), 2);
        // 目录排在文件前面，第一行就是 src 喵~
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.tree_dir, "src");
        assert_eq!(app.tree_selected, 0);
        app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.tree_selected, 1);
        app.handle_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert_eq!(app.tree_dir, "");
        assert_eq!(app.tree_selected, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pagination_math_is_stable() {
        assert_eq!(page_count(0, 4), 1);
        assert_eq!(page_count(8, 4), 2);
        assert_eq!(page_count(9, 4), 3);
        assert_eq!(page_index(0, 4), 0);
        assert_eq!(page_index(5, 4), 1);
        assert_eq!(page_start(5, 4), 4);
        assert_eq!(page_start(9, 4), 8);
    }

    #[test]
    fn repo_edit_normalizes_topics() {
        let repo = Repo {
            name: "demo".to_string(),
            owner: crate::model::Owner {
                login: "me".to_string(),
                ..Default::default()
            },
            topics: vec!["Rust".to_string(), "CLI".to_string()],
            ..Default::default()
        };
        let mut edit = RepoEdit::from_repo(&repo);
        edit.topics = TextInput::new("#Rust, cli  TUI");
        assert_eq!(edit.topics_list(), vec!["rust", "cli", "tui"]);

        edit.squash_merge_commit_title = "COMMIT_OR_PR_TITLE".to_string();
        edit.cycle_squash_title();
        assert_eq!(edit.squash_merge_commit_title, "PR_TITLE");
        edit.cycle_squash_message();
        assert_eq!(edit.squash_merge_commit_message, "COMMIT_MESSAGES");
        edit.merge_commit_message = "BLANK".to_string();
        edit.cycle_merge_message();
        assert_eq!(edit.merge_commit_message, "PR_BODY");
    }

    #[test]
    fn release_draft_builds_payload_and_asset_list() {
        let repo = Repo {
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        };
        let mut draft = ReleaseDraft::new(repo);
        assert_eq!(draft.target.value, "main");
        assert_eq!(draft.payload()["tag_name"], "");
        assert_eq!(draft.payload()["generate_release_notes"], true);
        draft.tag = TextInput::new("v1.0.7");
        draft.title = TextInput::new("Release 1.0.7");
        draft.notes = TextInput::new("notes");
        draft.draft = true;
        draft.prerelease = true;
        draft.latest = true;
        draft.assets = TextInput::new("/tmp/a.zip, \"/tmp/b.tar.gz\"");
        let payload = draft.payload();
        assert_eq!(payload["tag_name"], "v1.0.7");
        assert_eq!(payload["name"], "Release 1.0.7");
        assert_eq!(payload["body"], "notes");
        assert_eq!(payload["draft"], true);
        assert_eq!(payload["prerelease"], true);
        assert_eq!(payload["make_latest"], "true");
        assert_eq!(payload["target_commitish"], "main");
        assert!(payload.get("generate_release_notes").is_none());
        assert_eq!(draft.assets_list(), vec!["/tmp/a.zip", "/tmp/b.tar.gz"]);
    }

    #[test]
    fn recent_repos_dedupe_and_cap_at_eight() {
        let dir = std::env::temp_dir().join(format!("gxt-recent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        for index in 0..10 {
            app.remember_recent(&Repo {
                name: format!("repo{index}"),
                full_name: format!("me/repo{index}"),
                ..Default::default()
            });
        }
        app.remember_recent(&Repo {
            name: "repo5".to_string(),
            full_name: "me/repo5".to_string(),
            ..Default::default()
        });
        assert_eq!(app.config.recent_repos.len(), 8);
        assert_eq!(app.config.recent_repos[0], "me/repo5");
        assert_eq!(app.recent_list()[0].display_full_name(), "me/repo5");
        assert_eq!(app.home_items_len(), app.recent_list().len());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_history_dedupes_same_file() {
        let dir = std::env::temp_dir().join(format!("gxt-download-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("download test dir");
        let file = dir.join("asset.bin");
        std::fs::write(&file, b"zip").expect("download test file");
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.record_download("asset.bin", &file, "me/demo", "https://example.com/a");
        app.record_download("asset.bin", &file, "me/demo", "https://example.com/a");
        assert_eq!(app.download_history.len(), 1);
        assert_eq!(app.download_history[0].size, 3);
        assert_eq!(app.download_history[0].source, "me/demo");
        assert_eq!(app.config.download_history.len(), 1);
        app.open_backlog();
        assert_eq!(app.overlay, Some(Overlay::Backlog));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn clone_records_land_in_download_history() {
        let dir = std::env::temp_dir().join(format!("gxt-clone-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clone = dir.join("demo");
        std::fs::create_dir_all(clone.join(".git")).expect("clone dir");
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.record_clone("me/demo", &clone, "me/demo", "https://github.com/me/demo");
        assert_eq!(app.download_history.len(), 1);
        let record = &app.download_history[0];
        assert!(record.is_clone(), "克隆记录要打上 clone 标记");
        assert_eq!(record.label, "me/demo");
        assert_eq!(record.kind, "clone");
        assert_eq!(app.config.download_history.len(), 1);
        assert_eq!(app.config.download_history[0].kind, "clone");
        // 同一个目录再克隆一次（比如重新拉）不会出现两条喵~
        app.record_clone("me/demo", &clone, "me/demo", "https://github.com/me/demo");
        assert_eq!(app.download_history.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn notification_thread_maps_to_issue_detail() {
        let item = Notification {
            subject: crate::model::NotificationSubject {
                title: "修一下导航喵~".to_string(),
                url: Some("https://api.github.com/repos/me/demo/issues/7".to_string()),
                subject_type: "Issue".to_string(),
            },
            repository: Repo {
                name: "demo".to_string(),
                full_name: "me/demo".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };
        let (repo, issue) = notification_issue(&item).expect("issue notification");
        assert_eq!(repo.full_name, "me/demo");
        assert_eq!(issue.number, 7);
        assert!(!issue.is_pull_request());

        let mut release = item;
        release.subject.subject_type = "Release".to_string();
        assert!(notification_issue(&release).is_none());
    }

    #[test]
    fn closing_language_picker_starts_animation() {
        let root = std::env::temp_dir().join(format!("gitx-language-anim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.open_languages();
        assert_eq!(app.overlay, Some(Overlay::Languages));
        app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.overlay, None);
        assert!(matches!(
            app.language_overlay_closing,
            Some((Overlay::Languages, _))
        ));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn starred_language_filter_narrows_list() {
        let dir = std::env::temp_dir().join(format!("gxt-star-lang-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.starred = vec![
            Repo {
                full_name: "me/rust".to_string(),
                language: Some("Rust".to_string()),
                ..Default::default()
            },
            Repo {
                full_name: "me/go".to_string(),
                language: Some("Go".to_string()),
                ..Default::default()
            },
        ];
        app.page = Page::Starred;
        app.language_filter = Some("Rust".to_string());
        let indices = app.visible_indices();
        assert_eq!(indices.len(), 1);
        assert_eq!(app.raw_repo(indices[0]).language.as_deref(), Some("Rust"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn workflow_inputs_must_be_json_object() {
        assert!(parse_workflow_inputs("").unwrap().is_none());
        assert!(parse_workflow_inputs("{}").unwrap().is_none());
        let parsed = parse_workflow_inputs(r#"{"env":"prod","dry_run":"true"}"#)
            .unwrap()
            .unwrap();
        assert_eq!(parsed["env"], "prod");
        assert!(parse_workflow_inputs("[1,2]").is_err());
        assert!(parse_workflow_inputs("env=prod").is_err());
    }

    #[test]
    fn commit_paging_syncs_and_loads_at_bottom() {
        let dir = std::env::temp_dir().join(format!("gitx-commit-paging-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.config.commit_limit = 50;

        // 缓存里 0 / 50 / 120 / 150 条时推算的页码和是否还有下一页喵~
        app.commits.clear();
        app.sync_commit_paging_from_list();
        assert_eq!((app.commits_page, app.commits_has_more), (0, true));

        let commit = |i: usize| crate::model::Commit {
            sha: format!("{i:040x}"),
            commit: crate::model::CommitInfo {
                message: format!("第 {i} 个提交喵~"),
                author: crate::model::CommitAuthor {
                    date: "2026-01-01T00:00:00Z".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        };

        app.commits = (0..50).map(commit).collect();
        app.sync_commit_paging_from_list();
        assert_eq!((app.commits_page, app.commits_has_more), (1, true));

        app.commits = (0..120).map(commit).collect();
        app.sync_commit_paging_from_list();
        assert_eq!((app.commits_page, app.commits_has_more), (2, false));

        app.commits = (0..150).map(commit).collect();
        app.sync_commit_paging_from_list();
        assert_eq!((app.commits_page, app.commits_has_more), (3, true));

        // 50 条、一屏 10 行时，滑到第 44 个（尾巴前 6 个）才算到底喵~
        app.commits = (0..50).map(commit).collect();
        app.commits_page = 1;
        app.commits_has_more = true;
        app.commits_viewport = 10;
        app.commit_selected = 43;
        assert!(!app.commit_reached_bottom());
        app.commit_selected = 44;
        assert!(app.commit_reached_bottom());
        app.commit_selected = 49;
        assert!(app.commit_reached_bottom());

        // 没有下一页了就不再去接喵~
        app.commits_has_more = false;
        assert!(!app.commit_reached_bottom());
        app.commits_has_more = true;

        // 正在加载时不会重复去触发喵~
        app.commits_loading = Some(("me/demo".to_string(), "main".to_string(), 2));
        app.maybe_load_more_commits();
        assert_eq!(
            app.commits_loading.as_ref().map(|(_, _, page)| *page),
            Some(2)
        );
        app.commits_loading = None;

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn release_filter_matches_tag_and_title() {
        let release = Release {
            tag_name: "v0.1.4".to_string(),
            name: Some("发行版喵".to_string()),
            body: Some("compare v0.1.3...v0.1.4".to_string()),
            ..Default::default()
        };
        assert!(App::release_matches_filter(&release, "0.1.4"));
        assert!(App::release_matches_filter(&release, "发行版"));
        assert!(!App::release_matches_filter(&release, "compare"));
    }

    #[test]
    fn release_asset_filter_narrows_and_clamps_selection() {
        let dir = std::env::temp_dir().join(format!("gxt-release-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.releases = vec![Release {
            tag_name: "v1".to_string(),
            assets: vec![
                ReleaseAsset {
                    name: "gxt-linux.tar.gz".to_string(),
                    ..Default::default()
                },
                ReleaseAsset {
                    name: "gxt-windows.zip".to_string(),
                    ..Default::default()
                },
                ReleaseAsset {
                    name: "notes.txt".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }];
        app.release_asset_filter = TextInput::new("zip");
        assert_eq!(app.release_asset_indices(), vec![1]);
        assert_eq!(app.release_asset_selected, 0);
        assert!(app.selected_release_asset().is_none());
        app.clamp_release_asset_selection();
        assert_eq!(app.release_asset_selected, 1);
        app.move_release_asset_selection(1);
        assert_eq!(app.release_asset_selected, 1);
        app.release_asset_filter = TextInput::new("missing");
        app.clamp_release_asset_selection();
        assert!(app.selected_release_asset().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn star_sort_orders_by_starred_time() {
        let repos = vec![
            Repo {
                full_name: "old/repo".to_string(),
                starred_at: Some("2024-01-01T00:00:00Z".to_string()),
                ..Default::default()
            },
            Repo {
                full_name: "new/repo".to_string(),
                starred_at: Some("2026-01-01T00:00:00Z".to_string()),
                ..Default::default()
            },
            Repo {
                full_name: "just/starred".to_string(),
                ..Default::default()
            },
        ];
        let mut indices = vec![0, 1, 2];
        sort_star_indices(&repos, &mut indices, StarSort::Starred);
        assert_eq!(indices, vec![2, 1, 0]);
    }

    #[test]
    fn issue_and_commit_filters_follow_selection() {
        let dir = std::env::temp_dir().join(format!("gxt-filter-test-{}", std::process::id()));
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.issues = vec![
            crate::model::Issue {
                title: "crash on start".to_string(),
                ..Default::default()
            },
            crate::model::Issue {
                title: "docs typo".to_string(),
                ..Default::default()
            },
        ];
        app.issue_filter = TextInput::new("crash");
        assert_eq!(app.issue_indices(), vec![0]);
        assert_eq!(
            app.selected_issue().map(|issue| issue.title),
            Some("crash on start".to_string())
        );
        app.select_issue(9);
        assert_eq!(app.issue_selected, 0);

        app.commits = vec![
            crate::model::Commit {
                sha: "abcdef1234".to_string(),
                commit: crate::model::CommitInfo {
                    message: "fix parser".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            },
            crate::model::Commit {
                sha: "1234567890".to_string(),
                commit: crate::model::CommitInfo {
                    message: "docs update".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            },
        ];
        app.commit_filter = TextInput::new("parser");
        assert_eq!(app.commit_indices(), vec![0]);
        assert_eq!(
            app.selected_commit().map(|commit| commit.sha),
            Some("abcdef1234".to_string())
        );
        app.move_commit_selection(5);
        assert_eq!(app.commit_selected, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn list_filter_matches_repo_fields() {
        let repo = Repo {
            full_name: "me/gitx-tui".to_string(),
            description: Some("终端 GitHub 工作台".to_string()),
            language: Some("Rust".to_string()),
            topics: vec!["tui".to_string(), "git".to_string()],
            ..Default::default()
        };
        assert!(App::repo_matches_filter(&repo, "gitx"));
        assert!(App::repo_matches_filter(&repo, "rust"));
        assert!(App::repo_matches_filter(&repo, "终端"));
        assert!(App::repo_matches_filter(&repo, "tui"));
        assert!(!App::repo_matches_filter(&repo, "python"));
    }

    #[test]
    fn detail_rescheduling_skips_open_repo_pages() {
        assert!(should_schedule_selected_detail(Page::Starred));
        assert!(should_schedule_selected_detail(Page::Search));
        assert!(!should_schedule_selected_detail(Page::Repo));
        assert!(!should_schedule_selected_detail(Page::ReleaseDetail));
        assert!(!should_schedule_selected_detail(Page::Profile));
    }

    fn test_repo(owner: &str, name: &str) -> Repo {
        Repo {
            name: name.to_string(),
            full_name: format!("{owner}/{name}"),
            owner: crate::model::Owner {
                login: owner.to_string(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn unstar_from_open_favorite_keeps_current_repo_detail() {
        let dir = std::env::temp_dir().join(format!("gitx-unstar-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        let opened = test_repo("octocat", "hello");
        let other = test_repo("octocat", "world");
        app.page = Page::Repo;
        app.return_page = Page::Starred;
        app.page_repo = Some(opened.clone());
        app.starred = vec![opened.clone(), other];
        app.star_selected = 0;
        app.detail_for = Some(opened.display_full_name());
        app.detail = Some(opened.clone());
        app.releases = vec![Release {
            tag_name: "v1".to_string(),
            ..Default::default()
        }];
        app.handle_message(Msg::StarToggled {
            name: opened.display_full_name(),
            starred: false,
            result: Ok(()),
        });
        assert_eq!(app.detail_for.as_deref(), Some("octocat/hello"));
        assert_eq!(app.releases.len(), 1);
        assert_eq!(app.releases[0].tag_name, "v1");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn deleted_repo_leaves_lists_and_returns_to_source() {
        let dir = std::env::temp_dir().join(format!("gitx-delete-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        let repo = test_repo("me", "gone");
        app.repos = vec![repo.clone()];
        app.page = Page::Repo;
        app.return_page = Page::Repositories;
        app.page_repo = Some(repo.clone());
        app.detail = Some(repo.clone());
        app.releases = vec![Release {
            tag_name: "v1".to_string(),
            ..Default::default()
        }];
        app.finish_deleted_repo(&repo.display_full_name());
        assert!(app.repos.is_empty());
        assert!(app.page_repo.is_none());
        assert!(app.releases.is_empty());
        assert_eq!(app.page, Page::Repositories);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_back_navigation_keeps_list_page() {
        let mut return_page = return_page_when_opening(Page::Repositories, Page::Repositories);
        assert_eq!(return_page, Page::Repositories);

        return_page = return_page_when_opening(Page::Repo, return_page);
        assert_eq!(return_page, Page::Repositories);

        return_page = return_page_when_opening(Page::Repo, return_page);
        assert_eq!(return_page, Page::Repositories);

        assert_eq!(
            back_target(Page::Actions, return_page, true),
            Some(Page::Repo)
        );
        assert_eq!(
            back_target(Page::Repo, return_page, true),
            Some(Page::Repositories)
        );
    }

    #[test]
    fn subpage_without_repo_returns_to_origin() {
        assert_eq!(
            return_page_when_opening(Page::Starred, Page::Repositories),
            Page::Starred
        );
        assert_eq!(
            back_target(Page::Issues, Page::Starred, false),
            Some(Page::Starred)
        );
        assert_eq!(back_target(Page::Search, Page::Repositories, false), None);
    }

    #[test]
    fn text_input_edits_unicode() {
        let mut input = TextInput::new("仓库");
        input.insert('!');
        assert_eq!(input.value, "仓库!");
        input.backspace();
        assert_eq!(input.value, "仓库");
        input.home();
        input.delete();
        assert_eq!(input.value, "库");
        input.insert('A');
        assert_eq!(input.value, "A库");
        assert_eq!(input.cursor, 1);
    }

    #[test]
    fn default_page_names_round_trip() {
        assert_eq!(Page::from_default_name("home"), Page::Home);
        assert_eq!(Page::from_default_name("trending"), Page::Trending);
        assert_eq!(Page::from_default_name("insights"), Page::Insights);
        assert_eq!(Page::from_default_name("nonsense"), Page::Home);
        for page in Page::DEFAULT_PAGES {
            assert_eq!(Page::from_default_name(page.default_name()), page);
        }
    }

    #[test]
    fn default_page_setting_cycles_and_marks_dirty() {
        let root = std::env::temp_dir().join(format!("gitx-default-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.config.default_page = "home".to_string();
        app.cycle_default_page(1);
        assert_eq!(app.config.default_page, "repositories");
        assert_eq!(app.settings_category, 0);
        assert_eq!(app.settings_row, 2);
        assert!(app.config_dirty);
        app.cycle_default_page(-1);
        assert_eq!(app.config.default_page, "home");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn settings_tab_switches_categories_and_resets_row() {
        let root = std::env::temp_dir().join(format!("gitx-settings-tabs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_row = 2;
        app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.settings_category, 1);
        assert_eq!(app.settings_row, 0);
        app.handle_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
        assert_eq!(app.settings_category, 0);
        assert_eq!(app.settings_row, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn toggle_transparent_updates_theme_live() {
        let root = std::env::temp_dir().join(format!("gitx-transparent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        let before = app.config.transparent;
        app.toggle_transparent();
        assert_eq!(app.config.transparent, !before);
        assert_eq!(app.theme.transparent, !before);
        assert!(app.config_dirty);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn boot_loads_unread_notifications_for_home() {
        let root = std::env::temp_dir().join(format!("gitx-home-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        std::fs::create_dir_all(paths.cache_dir()).unwrap();
        std::fs::write(
            paths.cache_dir().join("notifications_unread.json"),
            format!(
                "{{\"fetched_at\":{},\"data\":[{{\"id\":\"1\",\"unread\":true}}]}}",
                now_epoch()
            ),
        )
        .unwrap();
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Home;
        app.boot();
        assert_eq!(app.unread_notifications(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn dashboard_pages_do_not_schedule_list_detail() {
        assert!(!should_schedule_selected_detail(Page::Home));
        assert!(!should_schedule_selected_detail(Page::Insights));
        assert!(!should_schedule_selected_detail(Page::Settings));
    }

    #[test]
    fn issue_enter_opens_detail_page() {
        let root = std::env::temp_dir().join(format!("gitx-issue-enter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Issues;
        app.issue_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            ..Default::default()
        });
        app.issues = vec![Issue {
            number: 3,
            title: "打开详情".to_string(),
            ..Default::default()
        }];
        app.issue_selected = 0;
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.page, Page::IssueDetail);
        assert_eq!(app.issue_open_number, Some(3));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn issue_keyword_matches_number_state_and_kind() {
        let root = std::env::temp_dir().join(format!("gitx-issue-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.issues = vec![
            Issue {
                number: 12,
                title: "bug".to_string(),
                state: "open".to_string(),
                ..Default::default()
            },
            Issue {
                number: 34,
                title: "feature".to_string(),
                state: "open".to_string(),
                pull_request: Some(PullRequestLink::default()),
                ..Default::default()
            },
        ];
        app.issue_filter = TextInput::new("#12");
        assert_eq!(app.issue_indices(), vec![0]);
        app.issue_filter = TextInput::new("34");
        assert_eq!(app.issue_indices(), vec![1]);
        app.issue_filter = TextInput::new("合并请求");
        assert_eq!(app.issue_indices(), vec![1]);
        app.issue_filter = TextInput::new("打开");
        assert_eq!(app.issue_indices(), vec![0, 1]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn issue_detail_keeps_its_keys_and_scrolls() {
        let root = std::env::temp_dir().join(format!("gitx-issue-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::IssueDetail;
        app.issue_open = Some(Issue {
            number: 1,
            title: "demo".to_string(),
            state: "open".to_string(),
            ..Default::default()
        });
        app.issue_scroll_max = 20;
        for ch in ['s', 'b', 'i', 'C', 'm', 'L', 'a', 'n'] {
            app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
            assert_eq!(app.page, Page::IssueDetail, "key {ch} should stay in detail");
        }
        app.handle_key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
        assert_eq!(app.issue_scroll, 10);
        app.handle_key(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE));
        assert_eq!(app.issue_scroll, 20);
        app.handle_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE));
        assert_eq!(app.issue_scroll, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn tags_scroll_moves_tags_not_hidden_repo_list() {
        let root = std::env::temp_dir().join(format!("gitx-tags-scroll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Tags;
        app.return_page = Page::Repositories;
        app.tags = (0..4)
            .map(|index| Tag {
                name: format!("v1.{index}"),
                ..Default::default()
            })
            .collect();
        app.tag_selected = 2;
        app.repo_selected = 1;
        app.layout.list = Rect::new(0, 0, 40, 10);
        app.scroll(1, 1, -1);
        assert_eq!(app.tag_selected, 1);
        assert_eq!(app.repo_selected, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn new_pull_and_comment_accept_paste() {
        let root = std::env::temp_dir().join(format!("gitx-paste-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.overlay = Some(Overlay::NewPull);
        app.pull_field = PullField::Body;
        app.handle_paste("第一行\n第二行");
        assert_eq!(app.pull_body.value, "第一行\n第二行");
        app.overlay = None;
        app.page = Page::IssueDetail;
        app.issue_open = Some(Issue {
            number: 1,
            title: "demo".to_string(),
            ..Default::default()
        });
        app.issue_comment_focus = true;
        app.handle_paste("评论一\n评论二");
        assert_eq!(app.issue_comment_input.value, "评论一\n评论二");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn gist_files_cycle_and_compare_rows_clamp() {
        let root = std::env::temp_dir().join(format!("gitx-feature-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;

        let files = std::collections::HashMap::from([
            (
                "b.md".to_string(),
                crate::model::GistFile {
                    filename: "b.md".to_string(),
                    content: Some("# b".to_string()),
                    ..Default::default()
                },
            ),
            (
                "a.txt".to_string(),
                crate::model::GistFile {
                    filename: "a.txt".to_string(),
                    content: Some("a".to_string()),
                    ..Default::default()
                },
            ),
        ]);
        app.gists = vec![crate::model::Gist {
            id: "g1".to_string(),
            files,
            ..Default::default()
        }];
        app.gist_selected = 0;
        assert_eq!(app.gist_file_names(), vec!["a.txt", "b.md"]);
        app.cycle_gist_file();
        assert_eq!(app.gist_file_selected, 1);
        app.cycle_gist_file();
        assert_eq!(app.gist_file_selected, 0);
        assert_eq!(
            app.current_gist_file().map(|file| file.filename),
            Some("a.txt".to_string())
        );

        app.compare_result = Some(crate::model::CompareResult {
            ahead_by: 1,
            commits: vec![crate::model::Commit {
                sha: "abcdef1234".to_string(),
                ..Default::default()
            }],
            files: vec![crate::model::PullFile {
                filename: "src/main.rs".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        });
        app.compare_view = CompareView::Commits;
        assert_eq!(app.compare_row_count(), 1);
        app.move_compare_selection(9);
        assert_eq!(app.compare_selected, 0);
        app.toggle_compare_view();
        assert_eq!(app.compare_view, CompareView::Files);
        assert_eq!(app.compare_row_count(), 1);
        app.select_compare_row(9);
        assert_eq!(app.compare_selected, 0);

        app.network_users = vec![
            User {
                login: "a".to_string(),
                ..Default::default()
            },
            User {
                login: "b".to_string(),
                ..Default::default()
            },
            User {
                login: "c".to_string(),
                ..Default::default()
            },
        ];
        app.network_tab = NetworkTab::Followers;
        app.move_network_selection(5);
        assert_eq!(app.network_selected, 2);
        assert_eq!(app.selected_network_login().as_deref(), Some("c"));
        app.network_tab = NetworkTab::Orgs;
        app.network_orgs = vec![crate::model::Org {
            login: "org".to_string(),
            ..Default::default()
        }];
        app.network_selected = 0;
        assert_eq!(app.selected_network_login().as_deref(), Some("org"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn profile_f_follows_instead_of_starring() {
        let root = std::env::temp_dir().join(format!("gitx-profile-f-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.client = crate::api::ApiClient::without_auth(String::new());
        app.login = Some("me".to_string());
        app.profile_login = Some("alice".to_string());
        app.page = Page::Profile;
        app.handle_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert!(app.status.text.contains("关注"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn palette_and_pin_keys_work() {
        let root = std::env::temp_dir().join(format!("gitx-pin-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repositories;
        let repo = Repo {
            name: "hello-world".to_string(),
            full_name: "octocat/hello-world".to_string(),
            ..Default::default()
        };
        app.repos = vec![repo];
        app.handle_key(KeyEvent::new(KeyCode::Char('P'), KeyModifiers::NONE));
        assert_eq!(app.config.pinned_repos, vec!["octocat/hello-world"]);
        assert_eq!(app.pinned_list().len(), 1);

        app.handle_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert_eq!(app.overlay, Some(Overlay::Palette));
        app.palette_input = TextInput::new("洞察");
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.page, Page::Insights);
        assert_eq!(app.overlay, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn action_log_search_collects_matching_lines() {
        let dir = std::env::temp_dir().join(format!("gitx-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.action_log_text = "编译开始\nwarning: unused\n编译结束\nwarning: dead code"
            .to_string();
        // 空关键词不该留下任何匹配喵~
        app.recompute_action_log_matches();
        assert!(app.action_log_matches.is_empty());
        app.action_log_search = TextInput::new("WARNING");
        app.recompute_action_log_matches();
        assert_eq!(app.action_log_matches, vec![1, 3]);
        // n / N 要在匹配之间绕圈圈喵~
        app.action_log_match_index = 0;
        app.move_action_log_match(1);
        assert_eq!(app.action_log_match_index, 1);
        app.move_action_log_match(1);
        assert_eq!(app.action_log_match_index, 0);
        app.move_action_log_match(-1);
        assert_eq!(app.action_log_match_index, 1);
        assert_eq!(app.action_log_line_count(), 4);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn action_detail_focus_cycles_jobs_steps_artifacts() {
        assert_eq!(ActionDetailFocus::Jobs.next(), ActionDetailFocus::Steps);
        assert_eq!(ActionDetailFocus::Steps.next(), ActionDetailFocus::Artifacts);
        assert_eq!(ActionDetailFocus::Artifacts.next(), ActionDetailFocus::Jobs);
    }
}
