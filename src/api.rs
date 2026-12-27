use crate::archive::ZipWriter;
use crate::format::base64_decode;
use crate::model::{
    Branch, Commit, CommitDetail, CompareResult, ContentEntry, CreatedPull, FileContent, Gist,
    Issue, IssueComment, IssueState, IssueTimelineEvent, LanguageStat, Notification, Org, PullFile,
    RateLimit, ReadmeContent, Release, Repo, SearchOutcome, SearchResponse, SearchSort,
    StarredRepo, Tag, TreeEntry, TreeResponse, TrendingPeriod, User, UserSearchOutcome,
    UserSearchResponse, UserSort, Workflow, WorkflowArtifact, WorkflowArtifactsResponse, WorkflowJob,
    WorkflowJobsResponse, WorkflowListResponse, WorkflowRun, WorkflowRunsResponse,
};
use serde::de::DeserializeOwned;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const API: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("gxt/", env!("CARGO_PKG_VERSION"));
/// 社交页一次抓 50 个人，GitHub 的限流会温柔一点喵~
pub const SOCIAL_PAGE_SIZE: usize = 50;
/// 社交页的详细资料一次只问 5 个，防止 GraphQL 一口气太重喵~
pub const SOCIAL_DETAIL_CHUNK: usize = 5;

#[derive(Clone)]
pub struct ApiClient {
    agent: ureq::Agent,
    download_agent: ureq::Agent,
    token: Option<String>,
    proxy: String,
    proxy_down_until: std::sync::Arc<std::sync::Mutex<Option<Instant>>>,
}

impl ApiClient {
    pub fn new(proxy: String) -> Self {
        let agent = build_agent(Duration::from_secs(15));
        let download_agent = build_agent(Duration::from_secs(3600));
        let token = detect_token();
        Self {
            agent,
            download_agent,
            token,
            proxy: proxy.trim_end_matches('/').to_string(),
            proxy_down_until: Default::default(),
        }
    }

    pub fn without_auth(proxy: String) -> Self {
        Self {
            agent: build_agent(Duration::from_secs(15)),
            download_agent: build_agent(Duration::from_secs(3600)),
            token: None,
            proxy: proxy.trim_end_matches('/').to_string(),
            proxy_down_until: Default::default(),
        }
    }

    pub fn token_present(&self) -> bool {
        self.token.is_some()
    }

    pub fn set_proxy(&mut self, proxy: &str) {
        self.proxy = proxy.trim_end_matches('/').to_string();
        if let Ok(mut down) = self.proxy_down_until.lock() {
            *down = None;
        }
    }

    pub fn proxy(&self) -> &str {
        &self.proxy
    }

    pub fn proxy_url(&self, github_url: &str) -> String {
        join_proxy(&self.proxy, github_url)
    }

    pub fn user(&self) -> Result<User, String> {
        self.get_json(&format!("{API}/user"), true)
    }

    pub fn repositories(&self) -> Result<Vec<Repo>, String> {
        self.get_pages(
            &format!(
                "{API}/user/repos?per_page=100&sort=updated&direction=desc&affiliation=owner,collaborator,organization_member"
            ),
            true,
        )
    }

    pub fn starred(&self) -> Result<Vec<Repo>, String> {
        let url = format!("{API}/user/starred?per_page=100&sort=created&direction=desc");
        let items: Vec<StarredRepo> =
            self.get_pages_accept(&url, true, "application/vnd.github.star+json")?;
        Ok(items
            .into_iter()
            .map(|item| {
                let mut repo = item.repo;
                if !item.starred_at.is_empty() {
                    repo.starred_at = Some(item.starred_at);
                }
                repo
            })
            .collect())
    }

    pub fn repository(&self, full_name: &str, private: bool) -> Result<Repo, String> {
        let url = format!("{API}/repos/{full_name}");
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn user_profile(&self, login: &str) -> Result<User, String> {
        let url = format!("{API}/users/{}", percent_encode(login));
        self.get_public_with_fallback(&url)
    }

    /// 看某个用户公开的星标仓库，别人的也能悄悄瞄一眼喵~
    pub fn user_starred(&self, login: &str) -> Result<Vec<Repo>, String> {
        let url = format!(
            "{API}/users/{}/starred?per_page=100&sort=created&direction=desc",
            percent_encode(login)
        );
        self.get_public_pages(&url)
    }

    /// 仓库的星标者名单，GitHub 一次最多给 100 位喵~
    pub fn stargazers(&self, full_name: &str) -> Result<Vec<User>, String> {
        let url = format!("{API}/repos/{full_name}/stargazers?per_page=100");
        self.get_public_with_fallback(&url)
    }

    pub fn user_repositories(&self, login: &str) -> Result<Vec<Repo>, String> {
        let login = percent_encode(login);
        let mut all = Vec::new();
        for page in 1..=1000 {
            let url = format!(
                "{API}/users/{login}/repos?per_page=100&sort=updated&direction=desc&page={page}"
            );
            let chunk: Vec<Repo> = self.get_public_with_fallback(&url)?;
            let count = chunk.len();
            all.extend(chunk);
            if count < 100 {
                break;
            }
        }
        Ok(all)
    }

    pub fn fork_repository(&self, full_name: &str) -> Result<Repo, String> {
        let Some(token) = self.token.as_deref() else {
            return Err(
                "还没有登录 GitHub，Fork 不了仓库哦喵~先运行 gh auth login 吧喵~".to_string(),
            );
        };
        let response = self
            .agent
            .post(&format!("{API}/repos/{full_name}/forks"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_empty()
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            serde_json::from_str(&body)
                .map_err(|err| format!("GitHub 送回来的 Fork 数据人家看不懂：{err}喵~"))
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn delete_repository(&self, full_name: &str) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，删不了仓库哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let response = self
            .agent
            .delete(&format!("{API}/repos/{full_name}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(status_message(status, &body))
        }
    }

    #[allow(dead_code)]
    pub fn releases_limit(
        &self,
        full_name: &str,
        private: bool,
        limit: usize,
    ) -> Result<Vec<Release>, String> {
        self.releases_page(full_name, private, 1, limit)
    }

    /// 发行版按页取，滚到底再接下一页喵~
    pub fn releases_page(
        &self,
        full_name: &str,
        private: bool,
        page: u32,
        limit: usize,
    ) -> Result<Vec<Release>, String> {
        let limit = limit.clamp(1, 100);
        let page = page.max(1);
        let url = format!(
            "{API}/repos/{full_name}/releases?per_page={limit}&page={page}"
        );
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn tags(&self, full_name: &str, private: bool) -> Result<Vec<Tag>, String> {
        // 标签多的仓库会超过一页，乖乖翻完再回来喵~
        let url = format!("{API}/repos/{full_name}/tags?per_page=100");
        if private {
            self.get_pages(&url, true)
        } else {
            self.get_public_pages(&url)
        }
    }

    /// 一个仓库的 Fork 列表，每次 50 个，滚动到底再要下一页喵~
    pub fn forks(
        &self,
        full_name: &str,
        page: u32,
        sort: &str,
        private: bool,
    ) -> Result<Vec<Repo>, String> {
        let url = format!(
            "{API}/repos/{full_name}/forks?per_page=50&page={}&sort={}",
            page.max(1),
            sort
        );
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn rate_limit(&self) -> Result<RateLimit, String> {
        self.get_json(&format!("{API}/rate_limit"), self.token.is_some())
    }

    pub fn update_repository(
        &self,
        full_name: &str,
        patch: &serde_json::Value,
    ) -> Result<Repo, String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，改不了仓库哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let url = format!("{API}/repos/{full_name}");
        let response = self
            .agent
            .patch(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_json(patch)
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            serde_json::from_str(&body)
                .map_err(|err| format!("GitHub 改完仓库送回来的数据人家看不懂：{err}喵~"))
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn create_release(
        &self,
        full_name: &str,
        payload: &serde_json::Value,
    ) -> Result<Release, String> {
        let url = format!("{API}/repos/{full_name}/releases");
        let response = self.send_json_auth("post", &url, payload, "发布发行版")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 送回来的发行版数据人家看不懂：{err}喵~"))
    }

    pub fn update_release(
        &self,
        full_name: &str,
        release_id: u64,
        payload: &serde_json::Value,
    ) -> Result<Release, String> {
        let url = format!("{API}/repos/{full_name}/releases/{release_id}");
        let response = self.send_json_auth("patch", &url, payload, "修改发行版")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 改完发行版送回来的数据人家看不懂：{err}喵~"))
    }

    pub fn delete_release_asset(&self, full_name: &str, asset_id: u64) -> Result<(), String> {
        let url = format!("{API}/repos/{full_name}/releases/assets/{asset_id}");
        self.send_empty_auth("delete", &url, "删除发行版附件")
    }

    pub fn upload_release_asset(
        &self,
        full_name: &str,
        release_id: u64,
        path: &Path,
    ) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，传不了附件哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("附件名看不懂喵~：{}", path.display()))?;
        let bytes = fs::read(path).map_err(|err| format!("附件读不出来：{err}喵~"))?;
        let url = format!(
            "https://uploads.github.com/repos/{full_name}/releases/{release_id}/assets?name={}",
            percent_encode(name)
        );
        let response = self
            .download_agent
            .post(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/octet-stream")
            .send(bytes)
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn action_runs(&self, full_name: &str, private: bool) -> Result<Vec<WorkflowRun>, String> {
        let url = format!("{API}/repos/{full_name}/actions/runs?per_page=30");
        let response: WorkflowRunsResponse = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        Ok(response.workflow_runs)
    }

    pub fn action_jobs(
        &self,
        full_name: &str,
        run_id: u64,
        private: bool,
    ) -> Result<Vec<WorkflowJob>, String> {
        let url = format!("{API}/repos/{full_name}/actions/runs/{run_id}/jobs?per_page=30");
        let response: WorkflowJobsResponse = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        Ok(response.jobs)
    }

    /// 一次运行留下的构建产物喵~过期了就拿不到了~
    pub fn action_artifacts(
        &self,
        full_name: &str,
        run_id: u64,
        private: bool,
    ) -> Result<Vec<WorkflowArtifact>, String> {
        let url = format!("{API}/repos/{full_name}/actions/runs/{run_id}/artifacts?per_page=50");
        let response: WorkflowArtifactsResponse = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        Ok(response.artifacts)
    }

    /// 任务日志：GitHub 会先给一个 302，跟着跳到签名地址把纯文本拿回来喵~
    pub fn action_job_logs(&self, full_name: &str, job_id: u64, private: bool) -> Result<String, String> {
        let url = format!("{API}/repos/{full_name}/actions/jobs/{job_id}/logs");
        let authenticated = private || self.token.is_some();
        self.fetch_text_accept(&url, authenticated, "application/vnd.github+json")
    }

    pub fn workflows(&self, full_name: &str, private: bool) -> Result<Vec<Workflow>, String> {
        let url = format!("{API}/repos/{full_name}/actions/workflows?per_page=100");
        let response: WorkflowListResponse = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        Ok(response.workflows)
    }

    pub fn issues(
        &self,
        full_name: &str,
        state: IssueState,
        private: bool,
    ) -> Result<Vec<Issue>, String> {
        // 议题和 PR 混在同一份列表里，要翻完全部页才不会漏喵~
        let url = format!(
            "{API}/repos/{full_name}/issues?state={}&sort=updated&direction=desc&per_page=100",
            state.api_value()
        );
        if private {
            self.get_pages(&url, true)
        } else {
            self.get_public_pages(&url)
        }
    }

    pub fn create_issue(&self, full_name: &str, title: &str, body: &str) -> Result<Issue, String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，建不了议题哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let payload = serde_json::json!({ "title": title, "body": body });
        let response = self
            .agent
            .post(&format!("{API}/repos/{full_name}/issues"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_json(&payload)
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            serde_json::from_str(&body)
                .map_err(|err| format!("GitHub 建完议题送回来的数据人家看不懂：{err}喵~"))
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn issue_detail(
        &self,
        full_name: &str,
        number: u64,
        private: bool,
    ) -> Result<Issue, String> {
        let url = format!("{API}/repos/{full_name}/issues/{number}");
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn issue_comments(
        &self,
        full_name: &str,
        number: u64,
        private: bool,
    ) -> Result<Vec<IssueComment>, String> {
        let url = format!("{API}/repos/{full_name}/issues/{number}/comments?per_page=100");
        if private {
            self.get_pages(&url, true)
        } else {
            self.get_public_pages(&url)
        }
    }

    pub fn issue_timeline(
        &self,
        full_name: &str,
        number: u64,
        private: bool,
    ) -> Result<Vec<IssueTimelineEvent>, String> {
        let url = format!("{API}/repos/{full_name}/issues/{number}/timeline?per_page=100");
        let mut events: Vec<IssueTimelineEvent> = if private {
            self.get_pages(&url, true)?
        } else {
            self.get_public_pages(&url)?
        };
        // 来源议题的正文可能很长，时间线只留引用信息，别把缓存撑爆喵~
        for event in &mut events {
            if let Some(issue) = event
                .source
                .as_mut()
                .and_then(|source| source.issue.as_mut())
            {
                issue.body = None;
                issue.labels.clear();
                issue.assignees.clear();
                issue.milestone = None;
                issue.user = None;
            }
        }
        Ok(events)
    }

    pub fn create_issue_comment(
        &self,
        full_name: &str,
        number: u64,
        body: &str,
    ) -> Result<IssueComment, String> {
        let url = format!("{API}/repos/{full_name}/issues/{number}/comments");
        let payload = serde_json::json!({ "body": body });
        let response = self.send_json_auth("post", &url, &payload, "发评论")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 送回来的评论数据人家看不懂：{err}喵~"))
    }

    pub fn set_issue_state(
        &self,
        full_name: &str,
        number: u64,
        state: &str,
    ) -> Result<Issue, String> {
        let url = format!("{API}/repos/{full_name}/issues/{number}");
        let payload = serde_json::json!({ "state": state });
        let response = self.send_json_auth("patch", &url, &payload, "改议题状态")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 送回来的议题数据人家看不懂：{err}喵~"))
    }

    pub fn pull_files(
        &self,
        full_name: &str,
        number: u64,
        private: bool,
    ) -> Result<Vec<PullFile>, String> {
        let url = format!("{API}/repos/{full_name}/pulls/{number}/files?per_page=100");
        if private {
            self.get_pages(&url, true)
        } else {
            self.get_public_pages(&url)
        }
    }

    pub fn merge_pull(&self, full_name: &str, number: u64) -> Result<String, String> {
        let url = format!("{API}/repos/{full_name}/pulls/{number}/merge");
        let payload = serde_json::json!({ "merge_method": "squash" });
        let response = self.send_json_auth("put", &url, &payload, "合并请求")?;
        let value: serde_json::Value = serde_json::from_str(&response).unwrap_or_default();
        Ok(value
            .get("message")
            .and_then(|message| message.as_str())
            .unwrap_or("合并好啦喵~")
            .to_string())
    }

    pub fn compare(
        &self,
        full_name: &str,
        base: &str,
        head: &str,
        private: bool,
    ) -> Result<CompareResult, String> {
        let url = format!(
            "{API}/repos/{full_name}/compare/{}...{}",
            percent_encode(base),
            percent_encode(head)
        );
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_pull_request(
        &self,
        full_name: &str,
        title: &str,
        body: &str,
        head: &str,
        base: &str,
        draft: bool,
    ) -> Result<CreatedPull, String> {
        let url = format!("{API}/repos/{full_name}/pulls");
        let payload = serde_json::json!({
            "title": title,
            "body": body,
            "head": head,
            "base": base,
            "draft": draft
        });
        let response = self.send_json_auth("post", &url, &payload, "建合并请求")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 送回来的合并请求数据人家看不懂：{err}喵~"))
    }

    pub fn gists(&self) -> Result<Vec<Gist>, String> {
        self.get_pages(&format!("{API}/gists?per_page=100"), true)
    }

    pub fn gist(&self, id: &str) -> Result<Gist, String> {
        self.get_json(&format!("{API}/gists/{}", percent_encode(id)), true)
    }

    pub fn create_gist(
        &self,
        description: &str,
        filename: &str,
        content: &str,
        public: bool,
    ) -> Result<Gist, String> {
        let url = format!("{API}/gists");
        let payload = gist_payload(description, filename, content, public);
        let response = self.send_json_auth("post", &url, &payload, "建 Gist")?;
        serde_json::from_str(&response)
            .map_err(|err| format!("GitHub 送回来的 Gist 数据人家看不懂：{err}喵~"))
    }

    pub fn delete_gist(&self, id: &str) -> Result<(), String> {
        let url = format!("{API}/gists/{}", percent_encode(id));
        self.send_empty_auth("delete", &url, "删 Gist")
    }

    pub fn file_content(
        &self,
        full_name: &str,
        path: &str,
        branch: &str,
        private: bool,
    ) -> Result<FileContent, String> {
        let mut url = format!(
            "{API}/repos/{full_name}/contents/{}",
            path.split('/')
                .map(percent_encode)
                .collect::<Vec<_>>()
                .join("/")
        );
        if !branch.trim().is_empty() {
            url.push_str(&format!("?ref={}", percent_encode(branch)));
        }
        let raw: ContentApi = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        if raw.encoding != "base64" {
            return Err("这个文件不是 base64 文本，人家只能在浏览器里看喵~".to_string());
        }
        let bytes = base64_decode(&raw.content)
            .filter(|bytes| !bytes.is_empty())
            .ok_or_else(|| {
                "文件太大了或者内容被 GitHub 省略了，点 o 去浏览器里看嘛喵~".to_string()
            })?;
        let content = String::from_utf8(bytes)
            .map_err(|_| "这个文件不是 UTF-8 文本，人家看不懂呢喵~".to_string())?;
        Ok(FileContent {
            name: raw.name,
            path: raw.path,
            sha: raw.sha,
            size: raw.size,
            html_url: raw.html_url,
            download_url: raw.download_url,
            content,
        })
    }

    /// 粉丝 / 关注列表一次只要 50 个，GitHub 的限流会温柔一点喵~
    pub fn followers(&self, login: &str) -> Result<Vec<User>, String> {
        let url = format!(
            "{API}/users/{}/followers?per_page={SOCIAL_PAGE_SIZE}",
            percent_encode(login)
        );
        self.get_public_pages_of(&url, SOCIAL_PAGE_SIZE)
    }

    pub fn following(&self, login: &str) -> Result<Vec<User>, String> {
        let url = format!(
            "{API}/users/{}/following?per_page={SOCIAL_PAGE_SIZE}",
            percent_encode(login)
        );
        self.get_public_pages_of(&url, SOCIAL_PAGE_SIZE)
    }

    /// 每个 GraphQL 请求里塞几个用户；社交列表一次问 5 个，别把 GitHub 问炸喵~
    pub fn user_summaries(
        &self,
        logins: &[String],
        per_query: usize,
    ) -> Result<Vec<User>, String> {
        if logins.is_empty() || self.token.is_none() {
            return Ok(Vec::new());
        }
        let per_query = per_query.max(1);
        let mut users = Vec::new();
        for chunk in logins.chunks(per_query) {
            let mut query = String::from("query {\n");
            for (index, login) in chunk.iter().enumerate() {
                let login = serde_json::to_string(login)
                    .map_err(|error| format!("用户名读不出来：{error}喵~"))?;
                query.push_str(&format!(
                    "  u{index}: user(login: {login}) {{ login name bio followers {{ totalCount }} following {{ totalCount }} repositories(privacy: PUBLIC, ownerAffiliations: OWNER) {{ totalCount }} }}\n"
                ));
            }
            query.push('}');
            let payload = serde_json::json!({ "query": query });
            let body =
                self.send_json_auth("post", &format!("{API}/graphql"), &payload, "读取用户资料")?;
            let value: serde_json::Value = serde_json::from_str(&body)
                .map_err(|error| format!("用户资料格式不对：{error}喵~"))?;
            // GraphQL 里个别用户（比如组织账号 github）会报 Could not resolve，
            // 但同一批其他用户的数据还是好的，所以这里不整批失败，拿到谁算谁喵~
            let Some(data) = value.get("data").filter(|data| !data.is_null()) else {
                continue;
            };
            for (index, fallback) in chunk.iter().enumerate() {
                let key = format!("u{index}");
                let Some(node) = data.get(key.as_str()).filter(|node| !node.is_null()) else {
                    continue;
                };
                users.push(User {
                    login: node
                        .get("login")
                        .and_then(|value| value.as_str())
                        .unwrap_or(fallback)
                        .to_string(),
                    name: node
                        .get("name")
                        .and_then(|value| value.as_str())
                        .map(str::to_string),
                    bio: node
                        .get("bio")
                        .and_then(|value| value.as_str())
                        .map(str::to_string),
                    followers: node
                        .pointer("/followers/totalCount")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(0),
                    following: node
                        .pointer("/following/totalCount")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(0),
                    public_repos: node
                        .pointer("/repositories/totalCount")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(0),
                    ..Default::default()
                });
            }
        }
        Ok(users)
    }

    pub fn organizations(&self, login: &str) -> Result<Vec<Org>, String> {
        let url = format!("{API}/users/{}/orgs?per_page=100", percent_encode(login));
        self.get_public_pages(&url)
    }

    pub fn set_following(&self, login: &str, following: bool) -> Result<(), String> {
        let url = format!("{API}/user/following/{}", percent_encode(login));
        self.send_empty_auth(if following { "put" } else { "delete" }, &url, "关注")
    }

    pub fn is_following(&self, login: &str) -> Result<bool, String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，看不了关注状态哦喵~".to_string());
        };
        let url = format!("{API}/user/following/{}", percent_encode(login));
        let response = self
            .agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(|err| format_transport_error(&err))?;
        match response.status().as_u16() {
            204 => Ok(true),
            404 => Ok(false),
            status => {
                let mut response = response;
                let body = response.body_mut().read_to_string().unwrap_or_default();
                Err(status_message(status, &body))
            }
        }
    }

    pub fn languages(&self, full_name: &str, private: bool) -> Result<Vec<LanguageStat>, String> {
        let url = format!("{API}/repos/{full_name}/languages");
        let raw: std::collections::HashMap<String, u64> = if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }?;
        let mut languages: Vec<LanguageStat> = raw
            .into_iter()
            .map(|(name, bytes)| LanguageStat { name, bytes })
            .collect();
        languages.sort_by(|left, right| {
            right
                .bytes
                .cmp(&left.bytes)
                .then_with(|| left.name.cmp(&right.name))
        });
        Ok(languages)
    }

    pub fn commit_detail(
        &self,
        full_name: &str,
        sha: &str,
        private: bool,
    ) -> Result<CommitDetail, String> {
        let url = format!("{API}/repos/{full_name}/commits/{sha}");
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    /// 一次 GraphQL 查完列表里所有提交的 CI 汇总状态喵~
    /// shortcut: 依赖 GitHub GraphQL，没登录就静默返回空表喵~
    pub fn commit_statuses(
        &self,
        full_name: &str,
        shas: &[String],
    ) -> Result<std::collections::HashMap<String, String>, String> {
        let mut statuses = std::collections::HashMap::new();
        let Some((owner, name)) = full_name.split_once('/') else {
            return Ok(statuses);
        };
        if self.token.is_none() || shas.is_empty() {
            return Ok(statuses);
        }
        let owner =
            serde_json::to_string(owner).map_err(|error| format!("仓库名读不出来：{error}喵~"))?;
        let name =
            serde_json::to_string(name).map_err(|error| format!("仓库名读不出来：{error}喵~"))?;
        let mut query = format!("query {{ repository(owner: {owner}, name: {name}) {{");
        for (index, sha) in shas.iter().take(100).enumerate() {
            let sha = serde_json::to_string(sha)
                .map_err(|error| format!("提交哈希读不出来：{error}喵~"))?;
            query.push_str(&format!(
                " c{index}: object(oid: {sha}) {{ ... on Commit {{ statusCheckRollup {{ state }} }} }}"
            ));
        }
        query.push_str(" } }");
        let payload = serde_json::json!({ "query": query });
        let body =
            self.send_json_auth("post", &format!("{API}/graphql"), &payload, "读取 CI 状态")?;
        let value: serde_json::Value =
            serde_json::from_str(&body).map_err(|error| format!("CI 状态格式不对：{error}喵~"))?;
        for (index, sha) in shas.iter().take(100).enumerate() {
            if let Some(state) = value
                .pointer(&format!(
                    "/data/repository/c{index}/statusCheckRollup/state"
                ))
                .and_then(serde_json::Value::as_str)
            {
                statuses.insert(sha.clone(), state.to_string());
            }
        }
        Ok(statuses)
    }

    pub fn notifications(&self, all: bool) -> Result<Vec<Notification>, String> {
        self.get_json(&format!("{API}/notifications?all={all}&per_page=100"), true)
    }

    pub fn mark_notification_read(&self, id: &str) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，修不了通知哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let url = format!("{API}/notifications/threads/{id}");
        let response = self
            .agent
            .patch(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_empty();
        self.finish_mutation(response)
    }

    pub fn mark_all_notifications_read(&self) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，修不了通知哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let response = self
            .agent
            .put(&format!("{API}/notifications"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_empty();
        self.finish_mutation(response)
    }

    pub fn dispatch_workflow(
        &self,
        full_name: &str,
        workflow_id: u64,
        git_ref: &str,
        inputs: Option<serde_json::Value>,
    ) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err(
                "还没有登录 GitHub，跑不了工作流哦喵~先运行 gh auth login 吧喵~".to_string(),
            );
        };
        let url = format!("{API}/repos/{full_name}/actions/workflows/{workflow_id}/dispatches");
        let mut payload = serde_json::Map::new();
        payload.insert("ref".to_string(), serde_json::json!(git_ref));
        if let Some(inputs) = inputs {
            payload.insert("inputs".to_string(), inputs);
        }
        let payload = serde_json::Value::Object(payload);
        let response = self
            .agent
            .post(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_json(&payload)
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn rerun_action_run(
        &self,
        full_name: &str,
        run_id: u64,
        private: bool,
    ) -> Result<(), String> {
        self.mutate_action_run(full_name, run_id, private, "rerun")
    }

    pub fn cancel_action_run(
        &self,
        full_name: &str,
        run_id: u64,
        private: bool,
    ) -> Result<(), String> {
        self.mutate_action_run(full_name, run_id, private, "cancel")
    }

    fn mutate_action_run(
        &self,
        full_name: &str,
        run_id: u64,
        _private: bool,
        action: &str,
    ) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，动不了工作流喵~先运行 gh auth login 吧喵~".to_string());
        };
        let url = format!("{API}/repos/{full_name}/actions/runs/{run_id}/{action}");
        let response = self
            .agent
            .post(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_empty();
        self.finish_mutation(response)
    }

    pub fn search(&self, query: &str, sort: SearchSort) -> Result<SearchOutcome, String> {
        self.search_raw(query, sort)
    }

    /// 设置里打开「搜索包含 Fork」才补 fork:true，默认只找本体喵~
    pub fn search_with_forks(
        &self,
        query: &str,
        sort: SearchSort,
        include_forks: bool,
    ) -> Result<SearchOutcome, String> {
        if include_forks {
            self.search_raw(&include_forks_query(query), sort)
        } else {
            self.search_raw(query, sort)
        }
    }

    fn search_raw(&self, query: &str, sort: SearchSort) -> Result<SearchOutcome, String> {
        let encoded = percent_encode(query.trim());
        let url = format!(
            "{API}/search/repositories?q={encoded}&per_page=100{}",
            sort.api_params()
        );
        let response: SearchResponse = self.get_public_with_fallback(&url)?;
        Ok(SearchOutcome {
            total: response.total_count,
            items: response.items,
        })
    }

    pub fn search_users(&self, query: &str, sort: UserSort) -> Result<UserSearchOutcome, String> {
        let encoded = percent_encode(query.trim());
        let url = format!(
            "{API}/search/users?q={encoded}&per_page=100{}",
            sort.api_params()
        );
        let response: UserSearchResponse = self.get_public_with_fallback(&url)?;
        Ok(UserSearchOutcome {
            total: response.total_count,
            items: response.items,
        })
    }

    pub fn trending(&self, period: TrendingPeriod) -> Result<SearchOutcome, String> {
        self.search(
            &format!("created:>{}", days_ago_date(period.days())),
            SearchSort::Stars,
        )
    }

    /// 提交列表按页取，每页条数由 commit_limit 决定（默认 50）喵~
    pub fn commits(
        &self,
        full_name: &str,
        branch: &str,
        limit: usize,
        page: u32,
        private: bool,
    ) -> Result<Vec<Commit>, String> {
        let url = format!(
            "{API}/repos/{full_name}/commits?sha={}&per_page={}&page={}",
            percent_encode(branch),
            limit.clamp(1, 100),
            page.max(1)
        );
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn branches(&self, full_name: &str, private: bool) -> Result<Vec<Branch>, String> {
        let url = format!("{API}/repos/{full_name}/branches?per_page=100");
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    /// 一次性把整棵文件树（递归）搬回来，搜索的时候才好找喵~
    pub fn repo_tree(
        &self,
        full_name: &str,
        branch: &str,
        private: bool,
    ) -> Result<TreeResponse, String> {
        let mut url = format!("{API}/repos/{full_name}/git/trees/");
        if branch.trim().is_empty() {
            url.push_str("HEAD");
        } else {
            url.push_str(&percent_encode(branch));
        }
        url.push_str("?recursive=1");
        if private {
            self.get_json(&url, true)
        } else {
            self.get_public_with_fallback(&url)
        }
    }

    pub fn directory(
        &self,
        full_name: &str,
        branch: &str,
        dir: &str,
        private: bool,
    ) -> Result<TreeResponse, String> {
        let mut url = format!("{API}/repos/{full_name}/contents");
        let dir = dir.trim_matches('/');
        if !dir.is_empty() {
            url.push('/');
            url.push_str(&encode_path(dir));
        }
        if !branch.trim().is_empty() {
            url.push_str(&format!("?ref={}", percent_encode(branch)));
        }
        let entries: Vec<ContentEntry> = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        Ok(TreeResponse {
            tree: entries
                .into_iter()
                .map(|entry| TreeEntry {
                    path: entry.path,
                    kind: if entry.kind == "dir" {
                        "tree".to_string()
                    } else {
                        "blob".to_string()
                    },
                    size: entry.size,
                    sha: entry.sha,
                })
                .collect(),
            ..Default::default()
        })
    }

    /// 把仓库里当前目录打包成 ZIP 喵~先拿递归树找文件，再一个个取 blob，不依赖本机 git~
    pub fn directory_archive<F>(
        &self,
        full_name: &str,
        branch: &str,
        dir: &str,
        private: bool,
        destination: &Path,
        mut progress: F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64, Option<u64>),
    {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("下载目录建不出来：{err}喵~"))?;
        }
        let dir = dir.trim_matches('/').to_string();
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let tree = self.repo_tree(full_name, branch, private)?;
        if tree.truncated {
            return Err("仓库文件太多啦，GitHub 把整棵树截断了喵~这次没法完整打包这个目录哦~".to_string());
        }
        let mut files: Vec<TreeEntry> = tree
            .tree
            .iter()
            .filter(|entry| entry.kind == "blob")
            .filter(|entry| prefix.is_empty() || entry.path.starts_with(&prefix))
            .cloned()
            .collect();
        files.sort_by(|left, right| left.path.cmp(&right.path));
        if files.is_empty() {
            return Err("这个目录里没有能打包的文件喵~换一个目录试试嘛~".to_string());
        }
        let repo_name = full_name.rsplit('/').next().unwrap_or(full_name);
        let clean_branch = if branch.trim().is_empty() {
            "HEAD".to_string()
        } else {
            branch.replace('/', "-")
        };
        let clean_dir = dir.replace('/', "-");
        let top = if clean_dir.is_empty() {
            format!("{repo_name}-{clean_branch}")
        } else {
            format!("{repo_name}-{clean_branch}-{clean_dir}")
        };
        let total: u64 = files.iter().filter_map(|entry| entry.size).sum();
        let mut part = destination.as_os_str().to_os_string();
        part.push(format!(".part-{}", std::process::id()));
        let part = PathBuf::from(part);
        progress(0, Some(total.max(1)));
        let built = (|| -> Result<u64, String> {
            let file = fs::File::create(&part).map_err(|err| {
                let _ = fs::remove_file(&part);
                format!("临时压缩包写不进去：{err}喵~")
            })?;
            let mut zip = ZipWriter::new(file);
            let mut received = 0u64;
            for entry in &files {
                if entry.sha.trim().is_empty() {
                    return Err(format!(
                        "{} 缺少 blob 编号，打不进压缩包喵~",
                        crate::format::truncate(&entry.path, 56)
                    ));
                }
                let bytes = self.blob_bytes(full_name, &entry.sha, private).map_err(|err| {
                    format!(
                        "读取 {} 失败：{err}",
                        crate::format::truncate(&entry.path, 56)
                    )
                })?;
                let relative = if prefix.is_empty() {
                    entry.path.as_str()
                } else {
                    entry.path.strip_prefix(&prefix).unwrap_or(&entry.path)
                };
                zip.add_file(&format!("{top}/{relative}"), &bytes)?;
                received = received.saturating_add(bytes.len() as u64);
                let shown_total = total.max(received).max(1);
                progress(received, Some(shown_total));
            }
            zip.finish()
        })();
        match built {
            Ok(size) => {
                if let Err(err) = fs::rename(&part, destination) {
                    let _ = fs::remove_file(&part);
                    return Err(format!("压缩包写好了，但是改名没成功：{err}喵~"));
                }
                progress(size, Some(size.max(1)));
                Ok(size)
            }
            Err(error) => {
                let _ = fs::remove_file(&part);
                Err(error)
            }
        }
    }

    fn blob_bytes(&self, full_name: &str, sha: &str, private: bool) -> Result<Vec<u8>, String> {
        let url = format!("{API}/repos/{full_name}/git/blobs/{sha}");
        let raw: BlobApi = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        if raw.encoding != "base64" {
            return Err("这个 blob 不是 base64 内容，人家解不开喵~".to_string());
        }
        base64_decode(&raw.content)
            .filter(|bytes| !bytes.is_empty() || raw.size == 0)
            .ok_or_else(|| "这个文件太大了，GitHub 省略了内容喵~".to_string())
    }

    pub fn readme(
        &self,
        full_name: &str,
        branch: &str,
        private: bool,
    ) -> Result<ReadmeContent, String> {
        let mut url = format!("{API}/repos/{full_name}/readme");
        if !branch.trim().is_empty() {
            url.push_str(&format!("?ref={}", percent_encode(branch)));
        }
        let raw: ReadmeApi = if private {
            self.get_json(&url, true)?
        } else {
            self.get_public_with_fallback(&url)?
        };
        if raw.encoding != "base64" {
            return Ok(ReadmeContent {
                name: raw.name,
                path: raw.path,
                html_url: raw.html_url,
                content: raw.content,
            });
        }
        let bytes = base64_decode(&raw.content)
            .ok_or_else(|| "README 的编码人家没看懂，暂时读不出来喵~".to_string())?;
        let content = String::from_utf8(bytes)
            .map_err(|_| "README 不是 UTF-8 文本，人家读不了呢喵~".to_string())?;
        Ok(ReadmeContent {
            name: raw.name,
            path: raw.path,
            html_url: raw.html_url,
            content,
        })
    }

    pub fn set_starred(&self, full_name: &str, starred: bool) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err("还没有登录 GitHub，改不了收藏哦喵~先运行 gh auth login 吧喵~".to_string());
        };
        let url = format!("{API}/user/starred/{full_name}");
        let request = if starred {
            self.agent
                .put(&url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", format!("Bearer {token}"))
                .send_empty()
        } else {
            self.agent
                .delete(&url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", format!("Bearer {token}"))
                .call()
        };
        let response = request.map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(status_message(status, &body))
        }
    }

    pub fn download_asset<F>(
        &self,
        asset_url: &str,
        private: bool,
        expected_size: Option<u64>,
        destination: &Path,
        mut progress: F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64, Option<u64>),
    {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("下载目录建不出来：{err}喵~检查一下设置里的路径嘛喵~"))?;
        }
        let attempts: Vec<(String, bool)> = if private {
            vec![(asset_url.to_string(), true)]
        } else {
            vec![
                (self.accelerated(asset_url), false),
                (asset_url.to_string(), self.token.is_some()),
            ]
        };
        let part = part_path(destination);
        let mut errors = Vec::new();
        for (url, authenticated) in attempts {
            match self.download_resume(
                &url,
                authenticated,
                expected_size,
                destination,
                &part,
                &mut progress,
            ) {
                Ok(size) => return Ok(size),
                Err(error) => errors.push(error),
            }
        }
        Err(format!("下载没有成功：{}喵~", errors.join("；")))
    }

    pub fn accelerated(&self, github_url: &str) -> String {
        join_proxy(&self.proxy, github_url)
    }

    fn get_pages<T: DeserializeOwned>(
        &self,
        base: &str,
        authenticated: bool,
    ) -> Result<Vec<T>, String> {
        self.get_pages_accept(base, authenticated, "application/vnd.github+json")
    }

    fn get_public_pages<T: DeserializeOwned>(&self, base: &str) -> Result<Vec<T>, String> {
        self.get_public_pages_of(base, 100)
    }

    /// `per_page` 要和请求里的 per_page 对上，用不满一页就说明到尾巴啦喵~
    fn get_public_pages_of<T: DeserializeOwned>(
        &self,
        base: &str,
        per_page: usize,
    ) -> Result<Vec<T>, String> {
        let per_page = per_page.max(1);
        let mut all = Vec::new();
        for page in 1..=1000 {
            let separator = if base.contains('?') { '&' } else { '?' };
            let url = format!("{base}{separator}page={page}");
            let chunk: Vec<T> = self.get_public_with_fallback(&url)?;
            let count = chunk.len();
            all.extend(chunk);
            if count < per_page {
                break;
            }
        }
        Ok(all)
    }

    fn send_json_auth(
        &self,
        method: &str,
        url: &str,
        payload: &serde_json::Value,
        hint: &str,
    ) -> Result<String, String> {
        let Some(token) = self.token.as_deref() else {
            return Err(format!(
                "还没有登录 GitHub，{hint}不了哦喵~先运行 gh auth login 吧喵~"
            ));
        };
        let request = match method {
            "post" => self.agent.post(url),
            "put" => self.agent.put(url),
            _ => self.agent.patch(url),
        };
        let response = request
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {token}"))
            .send_json(payload)
            .map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        let mut response = response;
        let body = response.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(status_message(status, &body))
        }
    }

    fn send_empty_auth(&self, method: &str, url: &str, hint: &str) -> Result<(), String> {
        let Some(token) = self.token.as_deref() else {
            return Err(format!(
                "还没有登录 GitHub，{hint}不了哦喵~先运行 gh auth login 吧喵~"
            ));
        };
        let response = match method {
            "put" => self
                .agent
                .put(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", format!("Bearer {token}"))
                .send_empty(),
            "delete" => self
                .agent
                .delete(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", format!("Bearer {token}"))
                .call(),
            _ => self
                .agent
                .patch(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", format!("Bearer {token}"))
                .send_empty(),
        };
        self.finish_mutation(response)
    }

    fn get_pages_accept<T: DeserializeOwned>(
        &self,
        base: &str,
        authenticated: bool,
        accept: &str,
    ) -> Result<Vec<T>, String> {
        let mut all = Vec::new();
        for page in 1..=1000 {
            let separator = if base.contains('?') { '&' } else { '?' };
            let url = format!("{base}{separator}page={page}");
            let chunk: Vec<T> = self.get_json_accept(&url, authenticated, accept)?;
            let count = chunk.len();
            all.extend(chunk);
            if count < 100 {
                break;
            }
        }
        Ok(all)
    }

    /// 断点续传下载喵~临时文件会一直留着，断掉就从已经写好的字节接着下喵~
    fn download_resume<F>(
        &self,
        url: &str,
        authenticated: bool,
        expected_size: Option<u64>,
        destination: &Path,
        part: &Path,
        progress: &mut F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64, Option<u64>),
    {
        const MAX_RETRIES: usize = 4;
        let mut last_error = String::new();
        for attempt in 0..MAX_RETRIES {
            match self.download_attempt(
                url,
                authenticated,
                expected_size,
                destination,
                part,
                progress,
            ) {
                Ok(size) => return Ok(size),
                Err((error, retryable)) => {
                    last_error = error;
                    if !retryable || attempt + 1 >= MAX_RETRIES {
                        break;
                    }
                    // 断线了先喘口气，下一次会从 part 文件的长度接着下喵~
                    let have = fs::metadata(part).map(|meta| meta.len()).unwrap_or(0);
                    progress(have, expected_size);
                    std::thread::sleep(Duration::from_millis(350 * (attempt as u64 + 1)));
                }
            }
        }
        Err(last_error)
    }

    fn download_attempt<F>(
        &self,
        url: &str,
        authenticated: bool,
        expected_size: Option<u64>,
        destination: &Path,
        part: &Path,
        progress: &mut F,
    ) -> Result<u64, (String, bool)>
    where
        F: FnMut(u64, Option<u64>),
    {
        let mut have = fs::metadata(part).map(|meta| meta.len()).unwrap_or(0);
        if let Some(total) = expected_size {
            if have > total {
                let _ = fs::remove_file(part);
                have = 0;
            }
            if have == total && total > 0 {
                return finish_download(part, destination, total, progress)
                    .map_err(|err| (err, false));
            }
        }
        let mut request = self
            .download_agent
            .get(url)
            .header("Accept", "application/octet-stream");
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        if authenticated && let Some(token) = self.token.as_deref() {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let mut response = request
            .call()
            .map_err(|err| (format_transport_error(&err), true))?;
        let status = response.status().as_u16();
        if status == 416 {
            let total = response
                .headers()
                .get("content-range")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.rsplit('/').next())
                .and_then(|value| value.parse::<u64>().ok())
                .or(expected_size);
            if let Some(total) = total
                && have == total
                && total > 0
            {
                return finish_download(part, destination, total, progress)
                    .map_err(|err| (err, false));
            }
            let _ = fs::remove_file(part);
            return Err(("服务器说续传位置不对喵~".to_string(), true));
        }
        let (offset, total) = match status {
            200 => {
                // 服务器不认 Range，只能从头写啦喵~
                let total = response
                    .headers()
                    .get("content-length")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok())
                    .or(expected_size);
                (0_u64, total)
            }
            206 => {
                let range = response
                    .headers()
                    .get("content-range")
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_string);
                let parsed = range.as_deref().and_then(|value| {
                    let body = value.strip_prefix("bytes ")?;
                    let (span, total) = body.split_once('/')?;
                    let (start, _end) = span.split_once('-')?;
                    let start = start.trim().parse::<u64>().ok()?;
                    let total = total.trim().parse::<u64>().ok()?;
                    Some((start, total))
                });
                let Some((start, total)) = parsed else {
                    return Err(("服务器给的分段信息看不懂喵~".to_string(), false));
                };
                if start != have {
                    return Err((format!("续传位置对不上喵~（想要 {have}，给了 {start}）"), true));
                }
                (have, Some(total))
            }
            _ => {
                let body = response.body_mut().read_to_string().unwrap_or_default();
                let retryable = status == 408 || status == 429 || status >= 500;
                return Err((status_message(status, &body), retryable));
            }
        };
        if let (Some(expected), Some(total)) = (expected_size, total)
            && expected != total
        {
            let _ = fs::remove_file(part);
            return Err((
                format!("服务器给的文件大小不对喵~（想要 {expected}，给了 {total}）"),
                true,
            ));
        }
        if offset == 0 {
            // 从头下就把旧的临时文件清掉，免得尾部残留脏数据喵~
            let _ = fs::remove_file(part);
        }
        let mut file = if offset == 0 {
            fs::File::create(part)
        } else {
            fs::OpenOptions::new().append(true).open(part)
        }
        .map_err(|err| (format!("临时文件写不进去：{err}喵~"), false))?;
        let mut reader = response.body_mut().as_reader();
        let mut buffer = [0_u8; 256 * 1024];
        let mut received = offset;
        let mut last_emit = Instant::now();
        progress(received, total.or(expected_size));
        loop {
            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(err) => {
                    let _ = file.flush();
                    return Err((
                        format!("下载到一半断掉了：{err}喵~会从断掉的地方接着下哦喵~"),
                        true,
                    ));
                }
            };
            if let Some(total) = total
                && received + read as u64 > total
            {
                drop(file);
                let _ = fs::remove_file(part);
                return Err(("下载回来的内容比文件本身还长喵~".to_string(), false));
            }
            if let Err(err) = file.write_all(&buffer[..read]) {
                return Err((format!("文件写不进去：{err}喵~"), false));
            }
            received += read as u64;
            if last_emit.elapsed() >= Duration::from_millis(120) {
                progress(received, total.or(expected_size));
                last_emit = Instant::now();
            }
        }
        if let Err(err) = file.flush() {
            return Err((format!("文件没有写完：{err}喵~"), true));
        }
        drop(file);
        let total_known = total.or(expected_size);
        if let Some(total) = total_known
            && received < total
        {
            progress(received, Some(total));
            return Err((format!("只下到 {received}/{total} 喵~会接着补上的喵~"), true));
        }
        if let (Some(expected), Some(got)) = (expected_size, total)
            && expected != got
        {
            let _ = fs::remove_file(part);
            return Err((format!("下载回来的大小不对喵~（{got} != {expected}）"), true));
        }
        finish_download(part, destination, received, progress).map_err(|err| (err, false))
    }


    fn get_public_with_fallback<T: DeserializeOwned>(&self, url: &str) -> Result<T, String> {
        if self.proxy_ready() {
            let accelerated = self.accelerated(url);
            match self.get_json(&accelerated, false) {
                Ok(value) => return Ok(value),
                Err(proxy_error) => {
                    self.mark_proxy_down();
                    let direct = self.get_json(url, self.token.is_some());
                    return match direct {
                        Ok(value) => Ok(value),
                        Err(direct_error) => Err(format!(
                            "加速通道没有成功：{proxy_error}；直连也没有成功：{direct_error}喵~"
                        )),
                    };
                }
            }
        }
        self.get_json(url, self.token.is_some())
    }

    fn proxy_ready(&self) -> bool {
        self.proxy_down_until
            .lock()
            .ok()
            .and_then(|down| *down)
            .is_none_or(|until| Instant::now() >= until)
    }

    fn mark_proxy_down(&self) {
        // shortcut: 代理失败一次就直连 60 秒，避免每个请求都白等一遍喵~
        if let Ok(mut down) = self.proxy_down_until.lock() {
            *down = Some(Instant::now() + Duration::from_secs(60));
        }
    }

    fn finish_mutation(
        &self,
        response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<(), String> {
        let mut response = response.map_err(|err| format_transport_error(&err))?;
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(());
        }
        let body = response.body_mut().read_to_string().unwrap_or_default();
        Err(status_message(status, &body))
    }

    fn get_json<T: DeserializeOwned>(&self, url: &str, authenticated: bool) -> Result<T, String> {
        self.get_json_accept(url, authenticated, "application/vnd.github+json")
    }

    fn get_json_accept<T: DeserializeOwned>(
        &self,
        url: &str,
        authenticated: bool,
        accept: &str,
    ) -> Result<T, String> {
        if authenticated && self.token.is_none() {
            return Err(
                "还没有可用的 GitHub 凭据，人家读不到你的仓库喵~先在终端运行 gh auth login 哦喵~"
                    .to_string(),
            );
        }
        let body = self.fetch_text_accept(url, authenticated, accept)?;
        serde_json::from_str(&body)
            .map_err(|err| format!("GitHub 送来的数据人家看不懂：{err}喵~稍后再试试嘛喵~"))
    }

    fn fetch_text_accept(
        &self,
        url: &str,
        authenticated: bool,
        accept: &str,
    ) -> Result<String, String> {
        let mut last_error = String::new();
        for attempt in 0..2 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(350 * attempt as u64));
            }
            let mut request = self
                .agent
                .get(url)
                .header("Accept", accept)
                .header("X-GitHub-Api-Version", "2022-11-28");
            if authenticated && let Some(token) = self.token.as_deref() {
                request = request.header("Authorization", format!("Bearer {token}"));
            }
            let response = match request.call() {
                Ok(response) => response,
                Err(err) => {
                    last_error = format_transport_error(&err);
                    continue;
                }
            };
            let status = response.status().as_u16();
            let mut response = response;
            let body = match response.body_mut().read_to_string() {
                Ok(body) => body,
                Err(err) => {
                    last_error = format_transport_error(&err);
                    continue;
                }
            };
            if (200..300).contains(&status) {
                return Ok(body);
            }
            if status == 429 || status >= 500 {
                last_error = status_message(status, &body);
                continue;
            }
            return Err(status_message(status, &body));
        }
        if last_error.is_empty() {
            last_error = "网络暂时没有响应，再试一次吧喵~".to_string();
        }
        Err(last_error)
    }
}

#[derive(serde::Deserialize)]
struct BlobApi {
    #[serde(default)]
    content: String,
    #[serde(default)]
    encoding: String,
    #[serde(default)]
    size: u64,
}

#[derive(serde::Deserialize)]
struct ContentApi {
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    sha: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    content: String,
    #[serde(default)]
    encoding: String,
}

#[derive(serde::Deserialize)]
struct ReadmeApi {
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    encoding: String,
}

fn build_agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build();
    config.into()
}

fn detect_token() -> Option<String> {
    if let Ok(output) = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .output()
        && output.status.success()
    {
        let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !token.is_empty() {
            return Some(token);
        }
    }
    for key in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Ok(token) = std::env::var(key) {
            let token = token.trim().to_string();
            if !token.is_empty() {
                return Some(token);
            }
        }
    }
    None
}

fn gist_payload(
    description: &str,
    filename: &str,
    content: &str,
    public: bool,
) -> serde_json::Value {
    let mut files = serde_json::Map::new();
    files.insert(
        filename.to_string(),
        serde_json::json!({ "content": content }),
    );
    serde_json::json!({
        "description": description,
        "public": public,
        "files": files,
    })
}


fn part_path(destination: &Path) -> PathBuf {
    let mut part = destination.as_os_str().to_os_string();
    part.push(".part");
    PathBuf::from(part)
}

fn finish_download<F>(
    part: &Path,
    destination: &Path,
    size: u64,
    progress: &mut F,
) -> Result<u64, String>
where
    F: FnMut(u64, Option<u64>),
{
    if destination.exists() {
        let _ = fs::remove_file(destination);
    }
    if let Err(err) = fs::rename(part, destination) {
        let _ = fs::remove_file(part);
        return Err(format!("下载好了，但是改名没成功：{err}喵~"));
    }
    progress(size, Some(size));
    Ok(size)
}

fn join_proxy(base: &str, github_url: &str) -> String {
    let base = base.trim_end_matches('/');
    if base.is_empty() || github_url.starts_with(&format!("{base}/")) {
        github_url.to_string()
    } else {
        format!("{base}/{github_url}")
    }
}

fn days_ago_date(days: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let day = now.saturating_sub(days.saturating_mul(86_400)) / 86_400;
    let (year, month, day_of_month) = civil_from_days(day as i64);
    format!("{year:04}-{month:02}-{day_of_month:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

pub(crate) fn percent_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

/// contents 接口的路径要保留 `/` 当分隔符，只编码每一段喵~
fn encode_path(path: &str) -> String {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(percent_encode)
        .collect::<Vec<_>>()
        .join("/")
}

fn status_message(status: u16, body: &str) -> String {
    let api_message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|message| message.as_str())
                .map(str::to_string)
        })
        .filter(|message| !message.trim().is_empty());
    match status {
        401 => "GitHub 凭据失效啦，运行 gh auth login 重新登录一下嘛喵~".to_string(),
        404 => "这个仓库人家找不到呢，可能是私有仓库，也可能已经被删掉了喵~".to_string(),
        403 => format!(
            "GitHub 不想给人家开门（403）喵~ {}",
            api_message.unwrap_or_else(|| "可能是访问太频繁啦，等几分钟再试嘛喵~".to_string())
        ),
        429 => "请求有点太密集啦，GitHub 让人家缓一缓喵~过一会儿再刷新嘛喵~".to_string(),
        _ => {
            let detail = api_message.unwrap_or_else(|| {
                let compact = body.split_whitespace().collect::<Vec<_>>().join(" ");
                if compact.is_empty() {
                    "它也没多说呢喵~".to_string()
                } else {
                    compact.chars().take(140).collect()
                }
            });
            format!("GitHub 回了 {status} 呢：{detail} 喵~")
        }
    }
}

fn format_transport_error(error: &ureq::Error) -> String {
    format!("网络没连上呢，人家再试一次：{error}喵~")
}

/// 搜索时自动补上 fork:true；用户自己写了 fork: 就不重复加喵~
fn include_forks_query(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.to_ascii_lowercase().contains("fork:") {
        trimmed.to_string()
    } else {
        format!("{trimmed} fork:true")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_joins_exactly_once() {
        let base = "https://v4.gh-proxy.org";
        let url = "https://api.github.com/repos/ratatui/ratatui";
        let first = join_proxy(base, url);
        assert_eq!(
            first,
            "https://v4.gh-proxy.org/https://api.github.com/repos/ratatui/ratatui"
        );
        assert_eq!(join_proxy(base, &first), first);
    }

    #[test]
    fn encodes_search_queries() {
        assert_eq!(percent_encode("ratatui"), "ratatui");
        assert_eq!(
            percent_encode("topic:cli stars:>100"),
            "topic%3Acli%20stars%3A%3E100"
        );
        assert_eq!(percent_encode("中文"), "%E4%B8%AD%E6%96%87");
    }

    #[test]
    fn civil_dates_are_exact() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(10_957), (2000, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }

    #[test]
    fn gist_payload_uses_dynamic_filename_key() {
        let payload = gist_payload("说明", "hello.rs", "fn main() {}", false);
        assert_eq!(payload["description"], "说明");
        assert_eq!(payload["public"], false);
        assert_eq!(payload["files"]["hello.rs"]["content"], "fn main() {}");
    }

    #[test]
    fn proxy_url_for_release_asset() {
        let base = "https://v4.gh-proxy.org";
        let asset = "https://github.com/owner/repo/releases/download/v1/app.tar.gz";
        assert_eq!(
            join_proxy(base, asset),
            "https://v4.gh-proxy.org/https://github.com/owner/repo/releases/download/v1/app.tar.gz"
        );
    }
}
