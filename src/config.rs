use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_PROXY: &str = "https://v4.gh-proxy.org";
const DEFAULT_CONFIG: &str = include_str!("../config.toml");

pub fn default_download_dir() -> String {
    "~/Downloads/gitx-tui".to_string()
}

pub fn default_clone_dir() -> String {
    "~/gitx-tui/clones".to_string()
}

pub fn default_local_clone_dir() -> String {
    "~/gitx-tui/local".to_string()
}

pub fn expand_tilde(value: &str) -> PathBuf {
    let value = value.trim();
    if value == "~" {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = value.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(value)
}

/// 一条下载记录，存路径和时间就好，别把文件内容也塞进来喵~
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub label: String,
    pub path: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub url: String,
    pub size: u64,
    pub at: i64,
    /// `clone` 表示这是克隆下来的仓库，空表示普通下载的文件喵~
    #[serde(default)]
    pub kind: String,
}

impl DownloadRecord {
    pub fn is_clone(&self) -> bool {
        self.kind == "clone"
    }
}

/// 运行状态住在缓存目录里喵~ 置顶、最近访问、搜索历史和下载记录
/// 都是会自己变化的小数据，不该混进需要手动维护的 config.toml 喵~
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeState {
    pub pinned_repos: Vec<String>,
    pub recent_repos: Vec<String>,
    pub download_history: Vec<DownloadRecord>,
    pub search_history: Vec<String>,
}

impl RuntimeState {
    pub fn from_config(config: &Config) -> Self {
        Self {
            pinned_repos: config.pinned_repos.clone(),
            recent_repos: config.recent_repos.clone(),
            download_history: config.download_history.clone(),
            search_history: config.search_history.clone(),
        }
        .normalized()
    }

    pub fn load(paths: &Paths) -> Option<Self> {
        let raw = fs::read_to_string(paths.state_file()).ok()?;
        let state = toml::from_str::<Self>(&raw).ok()?;
        Some(state.normalized())
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        fs::create_dir_all(paths.cache_dir())?;
        secure_dir(paths.cache_dir());
        let raw = toml::to_string_pretty(self)
            .map_err(|err| std::io::Error::other(format!("serialize runtime state: {err}")))?;
        let path = paths.state_file();
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, raw)?;
        secure_file(&tmp);
        fs::rename(tmp, path)
    }

    fn normalized(mut self) -> Self {
        let mut recent: Vec<String> = Vec::new();
        for name in self.recent_repos.drain(..) {
            let name = name.trim().to_string();
            if !name.is_empty() && !recent.iter().any(|item| item.eq_ignore_ascii_case(&name)) {
                recent.push(name);
            }
        }
        recent.truncate(8);
        self.recent_repos = recent;

        let mut pinned: Vec<String> = Vec::new();
        for name in self.pinned_repos.drain(..) {
            let name = name.trim().to_string();
            if !name.is_empty() && !pinned.iter().any(|item| item.eq_ignore_ascii_case(&name)) {
                pinned.push(name);
            }
        }
        pinned.truncate(24);
        self.pinned_repos = pinned;

        self.download_history
            .retain(|item| !item.label.trim().is_empty() && !item.path.trim().is_empty());
        self.download_history.truncate(50);

        let mut history: Vec<String> = Vec::new();
        for query in self.search_history.drain(..) {
            let query = query.trim().to_string();
            if !query.is_empty() && !history.contains(&query) {
                history.push(query);
            }
        }
        history.truncate(8);
        self.search_history = history;
        self
    }

    fn is_empty(&self) -> bool {
        self.pinned_repos.is_empty()
            && self.recent_repos.is_empty()
            && self.download_history.is_empty()
            && self.search_history.is_empty()
    }
}

/// 收藏页的收藏夹分类喵~一个仓库可以放进多个收藏夹里~
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct StarFolder {
    #[serde(default)]
    pub name: String,
    /// 存 `owner/name`，比较时不分大小写喵~
    #[serde(default)]
    pub repos: Vec<String>,
}

/// 收藏夹现在单独住在 `star_folders.toml` 里，方便整份复制、分享和迁移喵~
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StarFoldersFile {
    pub version: u32,
    pub folders: Vec<StarFolder>,
}

impl Default for StarFoldersFile {
    fn default() -> Self {
        Self {
            version: 1,
            folders: Vec::new(),
        }
    }
}

impl StarFoldersFile {
    pub fn load(paths: &Paths) -> Self {
        let path = paths.star_folders_file();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut file) = toml::from_str::<StarFoldersFile>(&raw) {
                file.normalize();
                return file;
            }
        }

        // 从旧版 config.toml 里的 [[star_folders]] 自动搬家一次喵~
        #[derive(Debug, Default, Deserialize)]
        struct LegacyConfig {
            #[serde(default)]
            star_folders: Vec<StarFolder>,
        }
        let mut folders = fs::read_to_string(paths.config_file())
            .ok()
            .and_then(|raw| toml::from_str::<LegacyConfig>(&raw).ok())
            .map(|legacy| legacy.star_folders)
            .unwrap_or_default();
        normalize_star_folders(&mut folders);
        let file = Self {
            version: 1,
            folders,
        };
        if !file.folders.is_empty() {
            let _ = file.save(paths);
        }
        file
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        fs::create_dir_all(paths.config_dir())?;
        secure_dir(paths.config_dir());
        let body = toml::to_string_pretty(self)
            .map_err(|err| std::io::Error::other(format!("serialize star folders: {err}")))?;
        let raw = format!(
            "# gitx-tui 收藏夹文件喵~\n# 可以整份复制到另一台设备的 ~/.config/gitx-tui/star_folders.toml\n# repos 里的 owner/name 不要求已经点过星星，未收藏的项目也会显示在收藏夹里喵~\n\n{body}"
        );
        let path = paths.star_folders_file();
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, raw)?;
        secure_file(&tmp);
        fs::rename(tmp, path)
    }

    fn normalize(&mut self) {
        self.version = 1;
        normalize_star_folders(&mut self.folders);
    }
}

/// 收藏夹名和仓库清单都去掉空白、去重，并限制最多 32 个收藏夹喵~
pub fn normalize_star_folders(folders: &mut Vec<StarFolder>) {
    let mut clean: Vec<StarFolder> = Vec::new();
    for folder in folders.drain(..) {
        let name = folder.name.trim().to_string();
        if name.is_empty()
            || clean
                .iter()
                .any(|item| item.name.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let mut repos: Vec<String> = Vec::new();
        for repo in folder.repos {
            let repo = repo.trim().to_string();
            let repo = normalize_repo_full_name(&repo).unwrap_or(repo);
            if !repo.is_empty() && !repos.iter().any(|item| item.eq_ignore_ascii_case(&repo)) {
                repos.push(repo);
            }
        }
        clean.push(StarFolder { name, repos });
        if clean.len() >= 32 {
            break;
        }
    }
    *folders = clean;
}

/// 手动加仓库时把 GitHub 地址、`git@` 地址或带 `.git` 的写法都收拾成 owner/name 喵~
pub fn normalize_repo_full_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("git@github.com:"))
        .unwrap_or(trimmed)
        .trim()
        .trim_end_matches('/');
    let value = value.strip_suffix(".git").unwrap_or(value);
    let mut parts = value.split('/').filter(|part| !part.trim().is_empty());
    let owner = parts.next()?.trim();
    let repo = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    };
    if !valid(owner) || !valid(repo) {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

#[derive(Debug, Clone)]
pub struct Config {
    pub theme: String,
    pub transparent: bool,
    pub proxy: String,
    pub repos_ttl_secs: u64,
    pub detail_ttl_secs: u64,
    pub search_ttl_secs: u64,
    pub search_history: Vec<String>,
    /// 仓库搜索要不要把 Fork 也一起算上，默认不算喵~
    pub search_forks: bool,
    pub show_file_tree: bool,
    pub show_readme: bool,
    pub language_icons: bool,
    pub release_default_draft: bool,
    pub release_default_prerelease: bool,
    pub release_default_generate_notes: bool,
    pub release_default_latest: bool,
    pub download_dir: String,
    pub clone_dir: String,
    pub local_clone_dir: String,
    pub commit_limit: usize,
    pub pinned_repos: Vec<String>,
    pub recent_repos: Vec<String>,
    pub download_history: Vec<DownloadRecord>,
    pub default_page: String,
    /// gxc 默认下载目录，空表示当前目录喵~
    pub cli_download_dir: String,
    /// gxc clone 默认目录，空表示当前目录喵~
    pub cli_clone_dir: String,
    /// gxc 默认直连 GitHub 喵~
    pub cli_no_proxy: bool,
    /// gxc download --release 列表显示数量喵~
    pub cli_release_limit: usize,
    /// gxc 下载是否断点续传喵~
    pub cli_download_resume: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "mocha".to_string(),
            transparent: false,
            proxy: DEFAULT_PROXY.to_string(),
            repos_ttl_secs: 300,
            detail_ttl_secs: 900,
            search_ttl_secs: 600,
            search_history: Vec::new(),
            search_forks: false,
            show_file_tree: false,
            show_readme: false,
            language_icons: true,
            release_default_draft: false,
            release_default_prerelease: false,
            release_default_generate_notes: true,
            release_default_latest: false,
            download_dir: default_download_dir(),
            clone_dir: default_clone_dir(),
            local_clone_dir: default_local_clone_dir(),
            commit_limit: 50,
            pinned_repos: Vec::new(),
            recent_repos: Vec::new(),
            download_history: Vec::new(),
            default_page: "home".to_string(),
            cli_download_dir: String::new(),
            cli_clone_dir: String::new(),
            cli_no_proxy: false,
            cli_release_limit: 30,
            cli_download_resume: true,
        }
    }
}

// 配置文件按区块组织喵~ 内存里的 Config 还是平铺字段，序列化时再整理成 TOML 表喵~
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct NetworkIn {
    proxy: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct CacheTtlIn {
    repos_secs: Option<u64>,
    detail_secs: Option<u64>,
    search_secs: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct CacheIn {
    ttl: CacheTtlIn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TuiIn {
    theme: Option<String>,
    transparent: Option<bool>,
    default_page: Option<String>,
    show_file_tree: Option<bool>,
    show_readme: Option<bool>,
    language_icons: Option<bool>,
    commit_limit: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SearchIn {
    include_forks: Option<bool>,
    history: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ReleaseDefaultsIn {
    draft: Option<bool>,
    prerelease: Option<bool>,
    generate_notes: Option<bool>,
    latest: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ReleaseIn {
    defaults: ReleaseDefaultsIn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PathsIn {
    download_dir: Option<String>,
    clone_dir: Option<String>,
    local_clone_dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StateIn {
    pinned_repos: Option<Vec<String>>,
    recent_repos: Option<Vec<String>>,
    download_history: Option<Vec<DownloadRecord>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct CliDownloadIn {
    release_limit: Option<usize>,
    resume: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct CliIn {
    download_dir: Option<String>,
    clone_dir: Option<String>,
    no_proxy: Option<bool>,
    download: CliDownloadIn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ConfigIn {
    network: NetworkIn,
    cache: CacheIn,
    tui: TuiIn,
    search: SearchIn,
    release: ReleaseIn,
    paths: PathsIn,
    state: StateIn,
    cli: CliIn,
    // 旧版平铺字段，继续兼容喵~
    theme: Option<String>,
    transparent: Option<bool>,
    proxy: Option<String>,
    repos_ttl_secs: Option<u64>,
    detail_ttl_secs: Option<u64>,
    search_ttl_secs: Option<u64>,
    search_history: Option<Vec<String>>,
    search_forks: Option<bool>,
    show_file_tree: Option<bool>,
    show_readme: Option<bool>,
    language_icons: Option<bool>,
    release_default_draft: Option<bool>,
    release_default_prerelease: Option<bool>,
    release_default_generate_notes: Option<bool>,
    release_default_latest: Option<bool>,
    download_dir: Option<String>,
    clone_dir: Option<String>,
    local_clone_dir: Option<String>,
    commit_limit: Option<usize>,
    pinned_repos: Option<Vec<String>>,
    recent_repos: Option<Vec<String>>,
    download_history: Option<Vec<DownloadRecord>>,
    default_page: Option<String>,
}

impl<'de> Deserialize<'de> for Config {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = ConfigIn::deserialize(deserializer)?;
        let mut config = Config::default();

        // 先吃旧版平铺配置喵~
        if let Some(v) = raw.theme {
            config.theme = v;
        }
        if let Some(v) = raw.transparent {
            config.transparent = v;
        }
        if let Some(v) = raw.proxy {
            config.proxy = v;
        }
        if let Some(v) = raw.repos_ttl_secs {
            config.repos_ttl_secs = v;
        }
        if let Some(v) = raw.detail_ttl_secs {
            config.detail_ttl_secs = v;
        }
        if let Some(v) = raw.search_ttl_secs {
            config.search_ttl_secs = v;
        }
        if let Some(v) = raw.search_history {
            config.search_history = v;
        }
        if let Some(v) = raw.search_forks {
            config.search_forks = v;
        }
        if let Some(v) = raw.show_file_tree {
            config.show_file_tree = v;
        }
        if let Some(v) = raw.show_readme {
            config.show_readme = v;
        }
        if let Some(v) = raw.language_icons {
            config.language_icons = v;
        }
        if let Some(v) = raw.release_default_draft {
            config.release_default_draft = v;
        }
        if let Some(v) = raw.release_default_prerelease {
            config.release_default_prerelease = v;
        }
        if let Some(v) = raw.release_default_generate_notes {
            config.release_default_generate_notes = v;
        }
        if let Some(v) = raw.release_default_latest {
            config.release_default_latest = v;
        }
        if let Some(v) = raw.download_dir {
            config.download_dir = v;
        }
        if let Some(v) = raw.clone_dir {
            config.clone_dir = v;
        }
        if let Some(v) = raw.local_clone_dir {
            config.local_clone_dir = v;
        }
        if let Some(v) = raw.commit_limit {
            config.commit_limit = v;
        }
        if let Some(v) = raw.pinned_repos {
            config.pinned_repos = v;
        }
        if let Some(v) = raw.recent_repos {
            config.recent_repos = v;
        }
        if let Some(v) = raw.download_history {
            config.download_history = v;
        }
        if let Some(v) = raw.default_page {
            config.default_page = v;
        }

        // 新版的区块配置优先级更高喵~
        if let Some(v) = raw.network.proxy {
            config.proxy = v;
        }
        if let Some(v) = raw.cache.ttl.repos_secs {
            config.repos_ttl_secs = v;
        }
        if let Some(v) = raw.cache.ttl.detail_secs {
            config.detail_ttl_secs = v;
        }
        if let Some(v) = raw.cache.ttl.search_secs {
            config.search_ttl_secs = v;
        }
        if let Some(v) = raw.tui.theme {
            config.theme = v;
        }
        if let Some(v) = raw.tui.transparent {
            config.transparent = v;
        }
        if let Some(v) = raw.tui.default_page {
            config.default_page = v;
        }
        if let Some(v) = raw.tui.show_file_tree {
            config.show_file_tree = v;
        }
        if let Some(v) = raw.tui.show_readme {
            config.show_readme = v;
        }
        if let Some(v) = raw.tui.language_icons {
            config.language_icons = v;
        }
        if let Some(v) = raw.tui.commit_limit {
            config.commit_limit = v;
        }
        if let Some(v) = raw.search.include_forks {
            config.search_forks = v;
        }
        if let Some(v) = raw.search.history {
            config.search_history = v;
        }
        if let Some(v) = raw.release.defaults.draft {
            config.release_default_draft = v;
        }
        if let Some(v) = raw.release.defaults.prerelease {
            config.release_default_prerelease = v;
        }
        if let Some(v) = raw.release.defaults.generate_notes {
            config.release_default_generate_notes = v;
        }
        if let Some(v) = raw.release.defaults.latest {
            config.release_default_latest = v;
        }
        if let Some(v) = raw.paths.download_dir {
            config.download_dir = v;
        }
        if let Some(v) = raw.paths.clone_dir {
            config.clone_dir = v;
        }
        if let Some(v) = raw.paths.local_clone_dir {
            config.local_clone_dir = v;
        }
        if let Some(v) = raw.state.pinned_repos {
            config.pinned_repos = v;
        }
        if let Some(v) = raw.state.recent_repos {
            config.recent_repos = v;
        }
        if let Some(v) = raw.state.download_history {
            config.download_history = v;
        }
        if let Some(v) = raw.cli.download_dir {
            config.cli_download_dir = v;
        }
        if let Some(v) = raw.cli.clone_dir {
            config.cli_clone_dir = v;
        }
        if let Some(v) = raw.cli.no_proxy {
            config.cli_no_proxy = v;
        }
        if let Some(v) = raw.cli.download.release_limit {
            config.cli_release_limit = v;
        }
        if let Some(v) = raw.cli.download.resume {
            config.cli_download_resume = v;
        }
        Ok(config)
    }
}

#[derive(Serialize)]
struct NetworkOut<'a> {
    proxy: &'a str,
}

#[derive(Serialize)]
struct CacheTtlOut {
    repos_secs: u64,
    detail_secs: u64,
    search_secs: u64,
}

#[derive(Serialize)]
struct CacheOut {
    ttl: CacheTtlOut,
}

#[derive(Serialize)]
struct TuiOut<'a> {
    theme: &'a str,
    transparent: bool,
    default_page: &'a str,
    show_file_tree: bool,
    show_readme: bool,
    language_icons: bool,
    commit_limit: usize,
}

#[derive(Serialize)]
struct SearchOut {
    include_forks: bool,
}

#[derive(Serialize)]
struct ReleaseDefaultsOut {
    draft: bool,
    prerelease: bool,
    generate_notes: bool,
    latest: bool,
}

#[derive(Serialize)]
struct ReleaseOut {
    defaults: ReleaseDefaultsOut,
}

#[derive(Serialize)]
struct PathsOut<'a> {
    download_dir: &'a str,
    clone_dir: &'a str,
    local_clone_dir: &'a str,
}

#[derive(Serialize)]
struct CliDownloadOut {
    release_limit: usize,
    resume: bool,
}

#[derive(Serialize)]
struct CliOut<'a> {
    download_dir: &'a str,
    clone_dir: &'a str,
    no_proxy: bool,
    download: CliDownloadOut,
}

#[derive(Serialize)]
struct ConfigOut<'a> {
    network: NetworkOut<'a>,
    cache: CacheOut,
    tui: TuiOut<'a>,
    search: SearchOut,
    release: ReleaseOut,
    paths: PathsOut<'a>,
    cli: CliOut<'a>,
}

fn has_legacy_state(raw: &str) -> bool {
    let Ok(table) = toml::from_str::<toml::Table>(raw) else {
        return false;
    };
    table.contains_key("state")
        || [
            "pinned_repos",
            "recent_repos",
            "download_history",
            "search_history",
        ]
        .iter()
        .any(|key| table.contains_key(*key))
        || table
            .get("search")
            .and_then(|value| value.as_table())
            .is_some_and(|search| search.contains_key("history"))
}

impl Serialize for Config {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ConfigOut {
            network: NetworkOut { proxy: &self.proxy },
            cache: CacheOut {
                ttl: CacheTtlOut {
                    repos_secs: self.repos_ttl_secs,
                    detail_secs: self.detail_ttl_secs,
                    search_secs: self.search_ttl_secs,
                },
            },
            tui: TuiOut {
                theme: &self.theme,
                transparent: self.transparent,
                default_page: &self.default_page,
                show_file_tree: self.show_file_tree,
                show_readme: self.show_readme,
                language_icons: self.language_icons,
                commit_limit: self.commit_limit,
            },
            search: SearchOut {
                include_forks: self.search_forks,
            },
            release: ReleaseOut {
                defaults: ReleaseDefaultsOut {
                    draft: self.release_default_draft,
                    prerelease: self.release_default_prerelease,
                    generate_notes: self.release_default_generate_notes,
                    latest: self.release_default_latest,
                },
            },
            paths: PathsOut {
                download_dir: &self.download_dir,
                clone_dir: &self.clone_dir,
                local_clone_dir: &self.local_clone_dir,
            },
            cli: CliOut {
                download_dir: &self.cli_download_dir,
                clone_dir: &self.cli_clone_dir,
                no_proxy: self.cli_no_proxy,
                download: CliDownloadOut {
                    release_limit: self.cli_release_limit,
                    resume: self.cli_download_resume,
                },
            },
        }
        .serialize(serializer)
    }
}

impl Config {
    pub fn load(paths: &Paths) -> Self {
        let path = paths.config_file();
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
                secure_dir(parent);
            }
            let _ = fs::write(&path, DEFAULT_CONFIG);
            secure_file(&path);
        }
        // 先确保旧版 config.toml 里的收藏夹搬到独立文件，CLI 改配置时也不会漏掉喵~
        let _ = StarFoldersFile::load(paths);
        let raw = fs::read_to_string(&path).ok();
        let legacy_state = raw.as_deref().is_some_and(has_legacy_state);
        let mut config = raw
            .as_deref()
            .and_then(|raw| toml::from_str::<Config>(raw).ok())
            .unwrap_or_default();
        config.normalize(paths);
        config.load_runtime_state(paths);
        // 旧配置里还留着运行状态的话，顺手把 config.toml 也洗干净喵~
        if legacy_state {
            let _ = config.save(paths);
        }
        config
    }

    fn load_runtime_state(&mut self, paths: &Paths) {
        if let Some(state) = RuntimeState::load(paths) {
            self.pinned_repos = state.pinned_repos;
            self.recent_repos = state.recent_repos;
            self.download_history = state.download_history;
            self.search_history = state.search_history;
            return;
        }
        // 旧版 config.toml 里的状态第一次会搬到缓存目录喵~
        let state = RuntimeState::from_config(self);
        if !state.is_empty() {
            let _ = state.save(paths);
        }
    }

    fn normalize(&mut self, paths: &Paths) {
        self.theme = self.theme.trim().to_ascii_lowercase();
        if !crate::theme::Theme::exists(paths, &self.theme) {
            self.theme = "mocha".to_string();
        }
        self.proxy = self.proxy.trim().trim_end_matches('/').to_string();
        if self.proxy.is_empty() {
            self.proxy = DEFAULT_PROXY.to_string();
        }
        self.repos_ttl_secs = self.repos_ttl_secs.clamp(60, 86_400);
        self.detail_ttl_secs = self.detail_ttl_secs.clamp(60, 86_400);
        self.search_ttl_secs = self.search_ttl_secs.clamp(60, 86_400);
        self.search_history.truncate(8);
        self.download_dir = self.download_dir.trim().to_string();
        if self.download_dir.is_empty() {
            self.download_dir = default_download_dir();
        }
        self.clone_dir = self.clone_dir.trim().to_string();
        if self.clone_dir.is_empty() {
            self.clone_dir = default_clone_dir();
        }
        self.local_clone_dir = self.local_clone_dir.trim().to_string();
        if self.local_clone_dir.is_empty() {
            self.local_clone_dir = default_local_clone_dir();
        }
        self.cli_download_dir = self.cli_download_dir.trim().to_string();
        self.cli_clone_dir = self.cli_clone_dir.trim().to_string();
        self.cli_release_limit = self.cli_release_limit.clamp(1, 100);
        let state = RuntimeState::from_config(self);
        self.pinned_repos = state.pinned_repos;
        self.recent_repos = state.recent_repos;
        self.download_history = state.download_history;
        self.search_history = state.search_history;
        self.default_page = crate::app::Page::from_default_name(&self.default_page)
            .default_name()
            .to_string();
    }

    pub fn expanded_download_dir(&self) -> PathBuf {
        expand_tilde(&self.download_dir)
    }

    pub fn expanded_clone_dir(&self) -> PathBuf {
        expand_tilde(&self.clone_dir)
    }

    pub fn expanded_local_clone_dir(&self) -> PathBuf {
        expand_tilde(&self.local_clone_dir)
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        RuntimeState::from_config(self).save(paths)?;
        fs::create_dir_all(paths.config_dir())?;
        secure_dir(paths.config_dir());
        let raw = toml::to_string_pretty(self)
            .map_err(|err| std::io::Error::other(format!("serialize config: {err}")))?;
        let path = paths.config_file();
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, raw)?;
        secure_file(&tmp);
        fs::rename(tmp, path)
    }

    pub fn remember_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.search_history.retain(|item| item != query);
        self.search_history.insert(0, query.to_string());
        self.search_history.truncate(8);
    }
}

#[derive(Debug, Clone)]
pub struct Paths {
    config_dir: PathBuf,
    cache_dir: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("gitx-tui");
        let cache_dir = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"))
            .join("gitx-tui");
        Self {
            config_dir,
            cache_dir,
        }
    }

    #[cfg(test)]
    pub fn for_test(config_dir: PathBuf, cache_dir: PathBuf) -> Self {
        Self {
            config_dir,
            cache_dir,
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn state_file(&self) -> PathBuf {
        self.cache_dir.join("state.toml")
    }

    pub fn star_folders_file(&self) -> PathBuf {
        self.config_dir.join("star_folders.toml")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }

    pub fn theme_file(&self, flavor: &str) -> PathBuf {
        self.themes_dir().join(format!("{flavor}.toml"))
    }

    pub fn local_themes_dir() -> PathBuf {
        PathBuf::from("themes")
    }

    pub fn local_theme_file(flavor: &str) -> PathBuf {
        Self::local_themes_dir().join(format!("{flavor}.toml"))
    }
}

fn secure_dir(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn secure_file(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_unique_search_terms() {
        let mut config = Config::default();
        config.remember_search("ratatui");
        config.remember_search("crossterm");
        config.remember_search("ratatui");
        assert_eq!(config.search_history[0], "ratatui");
        assert_eq!(config.search_history.len(), 2);
    }

    #[test]
    fn bundled_config_parses() {
        let config: Config = toml::from_str(DEFAULT_CONFIG).expect("bundled config");
        assert!(crate::theme::FLAVORS.contains(&config.theme.as_str()));
        assert_eq!(config.proxy, DEFAULT_PROXY);
        assert_eq!(config.cli_release_limit, 30);
        assert!(config.cli_download_resume);
        assert!(!config.cli_no_proxy);
    }

    #[test]
    fn nested_sections_roundtrip() {
        let raw = toml::to_string_pretty(&Config::default()).expect("serialize config");
        assert!(raw.contains("[network]"));
        assert!(raw.contains("[cache.ttl]"));
        assert!(raw.contains("[tui]"));
        assert!(raw.contains("[release.defaults]"));
        assert!(raw.contains("[cli]"));
        assert!(raw.contains("[cli.download]"));
        let parsed: Config = toml::from_str(&raw).expect("parse serialized config");
        assert_eq!(parsed.proxy, DEFAULT_PROXY);
        assert_eq!(parsed.theme, "mocha");
        assert_eq!(parsed.cli_release_limit, 30);
        assert!(parsed.cli_download_resume);
    }

    #[test]
    fn nested_config_overrides_defaults() {
        let raw = r#"
[network]
proxy = "https://example.com"

[cache.ttl]
repos_secs = 120

[tui]
theme = "latte"
commit_limit = 80

[cli]
no_proxy = true

[cli.download]
release_limit = 12
resume = false
"#;
        let config: Config = toml::from_str(raw).expect("nested config");
        assert_eq!(config.proxy, "https://example.com");
        assert_eq!(config.repos_ttl_secs, 120);
        assert_eq!(config.theme, "latte");
        assert_eq!(config.commit_limit, 80);
        assert!(config.cli_no_proxy);
        assert_eq!(config.cli_release_limit, 12);
        assert!(!config.cli_download_resume);
    }

    #[test]
    fn old_config_gets_new_defaults() {
        let config: Config =
            toml::from_str("theme = \"latte\"\nproxy = \"https://v4.gh-proxy.org\"\n")
                .expect("old config");
        assert!(!config.show_file_tree);
        assert!(!config.show_readme);
        assert!(!config.search_forks, "旧的配置文件里搜索默认不带 Fork");
        assert!(config.language_icons);
        assert!(!config.transparent);
        assert_eq!(config.download_dir, default_download_dir());
        assert_eq!(config.local_clone_dir, default_local_clone_dir());
    }

    #[test]
    fn expands_home_path() {
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(
                expand_tilde("~/Downloads/gitx-tui"),
                PathBuf::from(home).join("Downloads/gitx-tui")
            );
        }
    }

    #[test]
    fn accepts_custom_theme_from_config_dir() {
        let root =
            std::env::temp_dir().join(format!("gitx-tui-custom-theme-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        fs::create_dir_all(paths.themes_dir()).unwrap();
        fs::write(paths.theme_file("neon"), "name = \"Neon\"\nmocha = 1\n").unwrap();
        fs::create_dir_all(paths.config_dir()).unwrap();
        fs::write(paths.config_file(), "theme = \"neon\"\n").unwrap();
        assert_eq!(Config::load(&paths).theme, "neon");
        fs::remove_file(paths.theme_file("neon")).unwrap();
        assert_eq!(Config::load(&paths).theme, "mocha");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normalizes_default_page() {
        let root = std::env::temp_dir().join(format!("gitx-default-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        fs::create_dir_all(paths.config_dir()).unwrap();
        fs::write(paths.config_file(), "default_page = \"Trending\"\n").unwrap();
        assert_eq!(Config::load(&paths).default_page, "trending");
        fs::write(paths.config_file(), "default_page = \"nowhere\"\n").unwrap();
        assert_eq!(Config::load(&paths).default_page, "home");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normalizes_pinned_repos() {
        let root = std::env::temp_dir().join(format!("gitx-pins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        fs::create_dir_all(paths.config_dir()).unwrap();
        fs::write(
            paths.config_file(),
            "pinned_repos = [\"a/b\", \"A/B\", \"c/d\", \"  \"]\n",
        )
        .unwrap();
        let config = Config::load(&paths);
        assert_eq!(config.pinned_repos, vec!["a/b", "c/d"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_creates_config_file() {
        let root = std::env::temp_dir().join(format!("gitx-tui-config-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = Paths::for_test(root.join("config"), root.join("cache"));
        let config = Config::load(&paths);
        assert!(paths.config_file().exists());
        assert_eq!(config.theme, "mocha");
        let _ = fs::remove_dir_all(&root);
    }
}
