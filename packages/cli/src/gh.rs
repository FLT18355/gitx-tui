//! gh 小功能喵~ 工作流、运行记录、PR 和发布版本都包一层好看输出喵~
use crate::paint::{self, Paint};
use clap::ValueEnum;
use serde_json::Value;
use std::process::Command;

const CHECK_ICON: &str = "\u{f00c}";
const CROSS_ICON: &str = "\u{f00d}";
const WORKFLOW_ICON: &str = "\u{f085}";
const RUN_ICON: &str = "\u{f252}";
const PR_ICON: &str = "\u{f407}";
const TAG_ICON: &str = "\u{f02b}";

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum PrState {
    Open,
    Closed,
    Merged,
    All,
}

impl PrState {
    fn as_str(self) -> &'static str {
        match self {
            PrState::Open => "open",
            PrState::Closed => "closed",
            PrState::Merged => "merged",
            PrState::All => "all",
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum IssueState {
    Open,
    Closed,
    All,
}

impl IssueState {
    fn as_str(self) -> &'static str {
        match self {
            IssueState::Open => "open",
            IssueState::Closed => "closed",
            IssueState::All => "all",
        }
    }
}

fn gh_output(args: &[String]) -> Result<String, String> {
    let output = Command::new("gh")
        .args(args)
        .output()
        .map_err(|err| format!("跑不了 gh 喵~先装一下 GitHub CLI 吧喵~：{err}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if detail.is_empty() {
            format!("gh {} 没有成功喵~", args.join(" "))
        } else {
            detail
        })
    }
}

fn gh_json(args: &[String]) -> Result<Value, String> {
    let raw = gh_output(args)?;
    serde_json::from_str(&raw).map_err(|err| format!("gh 返回的数据人家看不懂喵~：{err}"))
}

fn repo_args(args: &mut Vec<String>, repo: Option<&str>) {
    if let Some(repo) = repo {
        args.push("--repo".to_string());
        args.push(repo.to_string());
    }
}

fn clip(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn workflow(repo: Option<&str>, run: Option<&str>, git_ref: Option<&str>) -> Result<(), String> {
    let p = Paint::auto();
    if let Some(name) = run {
        let mut args = vec!["workflow".to_string(), "run".to_string(), name.to_string()];
        if let Some(git_ref) = git_ref {
            args.push("--ref".to_string());
            args.push(git_ref.to_string());
        }
        repo_args(&mut args, repo);
        gh_output(&args)?;
        println!();
        println!(
            "  {} 触发工作流 {} 啦喵~用 gxc gh runs 看看跑得怎么样喵~",
            p.fg(paint::GREEN, CHECK_ICON),
            p.fg(paint::LAVENDER, name)
        );
        return Ok(());
    }
    let mut args = vec![
        "workflow".to_string(),
        "list".to_string(),
        "--all".to_string(),
        "--json".to_string(),
        "id,name,state".to_string(),
    ];
    repo_args(&mut args, repo);
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, WORKFLOW_ICON),
        p.bold("GitHub 工作流")
    );
    println!();
    if list.is_empty() {
        println!("  {}", p.dim("这个仓库还没有工作流喵~"));
        return Ok(());
    }
    for item in list {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("?");
        let state = item.get("state").and_then(Value::as_str).unwrap_or("?");
        let id = item
            .get("id")
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_default();
        let (color, label) = if state == "active" {
            (paint::GREEN, "启用")
        } else {
            (paint::OVERLAY, "停用")
        };
        println!(
            "  {}  {}  {}",
            p.fg(color, label),
            p.fg(paint::TEXT, name),
            p.dim(&format!("id {id}"))
        );
    }
    Ok(())
}

fn status_style(status: &str, conclusion: &str) -> (&'static str, &'static str) {
    let key = if conclusion.is_empty() {
        status
    } else {
        conclusion
    };
    match key {
        "success" => (paint::GREEN, CHECK_ICON),
        "failure" | "timed_out" | "startup_failure" => (paint::RED, CROSS_ICON),
        "in_progress" | "queued" | "waiting" | "pending" | "requested" => {
            (paint::YELLOW, RUN_ICON)
        }
        "cancelled" | "skipped" => (paint::OVERLAY, CROSS_ICON),
        _ => (paint::SUBTEXT, RUN_ICON),
    }
}

pub fn runs(limit: usize, repo: Option<&str>, workflow_filter: Option<&str>) -> Result<(), String> {
    let limit = limit.max(1).to_string();
    let mut args = vec![
        "run".to_string(),
        "list".to_string(),
        "--limit".to_string(),
        limit,
        "--json".to_string(),
        "databaseId,displayTitle,workflowName,status,conclusion,headBranch,createdAt".to_string(),
    ];
    repo_args(&mut args, repo);
    if let Some(workflow_filter) = workflow_filter {
        args.push("--workflow".to_string());
        args.push(workflow_filter.to_string());
    }
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, RUN_ICON),
        p.bold("工作流运行记录")
    );
    println!();
    if list.is_empty() {
        println!("  {}", p.dim("还没有运行记录喵~"));
        return Ok(());
    }
    for item in list {
        let id = item
            .get("databaseId")
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_default();
        let title = item
            .get("displayTitle")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let workflow_name = item
            .get("workflowName")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let status = item.get("status").and_then(Value::as_str).unwrap_or("");
        let conclusion = item.get("conclusion").and_then(Value::as_str).unwrap_or("");
        let branch = item.get("headBranch").and_then(Value::as_str).unwrap_or("");
        let (color, icon) = status_style(status, conclusion);
        let label = if conclusion.is_empty() {
            status
        } else {
            conclusion
        };
        println!(
            "  {} {}  {}  {}",
            p.fg(color, icon),
            p.fg(paint::YELLOW, &clip(&id, 12)),
            p.fg(paint::TEXT, &clip(title, 42)),
            p.dim(&format!("{workflow_name} · {branch} · {label}"))
        );
    }
    Ok(())
}

pub fn run_view(id: &str, log: bool) -> Result<(), String> {
    if log {
        let status = Command::new("gh")
            .args(["run", "view", id, "--log"])
            .status()
            .map_err(|err| format!("跑不了 gh 喵~先装一下 GitHub CLI 吧喵~：{err}"))?;
        if status.success() {
            return Ok(());
        }
        return Err(format!("查看运行 #{id} 的日志没成功喵~"));
    }
    let args = vec![
        "run".to_string(),
        "view".to_string(),
        id.to_string(),
        "--json".to_string(),
        "status,conclusion,workflowName,displayTitle,headBranch,url,jobs".to_string(),
    ];
    let value = gh_json(&args)?;
    let p = Paint::auto();
    let status = value.get("status").and_then(Value::as_str).unwrap_or("");
    let conclusion = value.get("conclusion").and_then(Value::as_str).unwrap_or("");
    let workflow_name = value
        .get("workflowName")
        .and_then(Value::as_str)
        .unwrap_or("?");
    let title = value
        .get("displayTitle")
        .and_then(Value::as_str)
        .unwrap_or("?");
    let branch = value.get("headBranch").and_then(Value::as_str).unwrap_or("");
    let url = value.get("url").and_then(Value::as_str).unwrap_or("");
    let (color, icon) = status_style(status, conclusion);
    println!();
    println!(
        "  {}  {} {}",
        p.fg(color, icon),
        p.bold(workflow_name),
        p.dim(&format!("#{id}"))
    );
    println!("  {}  {}", p.fg(paint::OVERLAY, "标题"), p.fg(paint::TEXT, title));
    println!(
        "  {}  {} · {}",
        p.fg(paint::OVERLAY, "分支"),
        p.fg(paint::LAVENDER, branch),
        p.fg(
            color,
            if conclusion.is_empty() {
                status
            } else {
                conclusion
            }
        )
    );
    if !url.is_empty() {
        println!("  {}  {}", p.fg(paint::OVERLAY, "链接"), p.fg(paint::BLUE, url));
    }
    let jobs = value
        .get("jobs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !jobs.is_empty() {
        println!();
        println!("  {}", p.fg(paint::MAUVE, "任务"));
        for job in jobs {
            let name = job.get("name").and_then(Value::as_str).unwrap_or("?");
            let job_status = job.get("status").and_then(Value::as_str).unwrap_or("");
            let job_conclusion = job.get("conclusion").and_then(Value::as_str).unwrap_or("");
            let (job_color, job_icon) = status_style(job_status, job_conclusion);
            let label = if job_conclusion.is_empty() {
                job_status
            } else {
                job_conclusion
            };
            println!(
                "    {} {}  {}",
                p.fg(job_color, job_icon),
                p.fg(paint::TEXT, name),
                p.dim(label)
            );
        }
    }
    Ok(())
}

pub fn prs(limit: usize, repo: Option<&str>, state: PrState) -> Result<(), String> {
    let limit = limit.max(1).to_string();
    let mut args = vec![
        "pr".to_string(),
        "list".to_string(),
        "--limit".to_string(),
        limit,
        "--state".to_string(),
        state.as_str().to_string(),
        "--json".to_string(),
        "number,title,author,headRefName,state,url".to_string(),
    ];
    repo_args(&mut args, repo);
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!("  {} {}", p.fg(paint::MAUVE, PR_ICON), p.bold("拉取请求"));
    println!();
    if list.is_empty() {
        println!("  {}", p.dim("这里没有拉取请求喵~"));
        return Ok(());
    }
    for item in list {
        let number = item
            .get("number")
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_default();
        let title = item.get("title").and_then(Value::as_str).unwrap_or("?");
        let author = item
            .get("author")
            .and_then(|author| author.get("login"))
            .and_then(Value::as_str)
            .unwrap_or("?");
        let branch = item.get("headRefName").and_then(Value::as_str).unwrap_or("");
        let pr_state = item.get("state").and_then(Value::as_str).unwrap_or("");
        let color = match pr_state {
            "OPEN" => paint::GREEN,
            "MERGED" => paint::MAUVE,
            "CLOSED" => paint::RED,
            _ => paint::SUBTEXT,
        };
        println!(
            "  {}  {}  {}  {}",
            p.fg(paint::YELLOW, &format!("#{number}")),
            p.fg(paint::TEXT, &clip(title, 46)),
            p.dim(&format!("{author} · {branch}")),
            p.fg(color, pr_state.to_ascii_lowercase().as_str())
        );
    }
    Ok(())
}

pub fn releases(limit: usize, repo: Option<&str>) -> Result<(), String> {
    let limit = limit.max(1).to_string();
    let mut args = vec![
        "release".to_string(),
        "list".to_string(),
        "--limit".to_string(),
        limit,
        "--json".to_string(),
        "tagName,name,isPrerelease,publishedAt".to_string(),
    ];
    repo_args(&mut args, repo);
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!("  {} {}", p.fg(paint::MAUVE, TAG_ICON), p.bold("发布版本"));
    println!();
    if list.is_empty() {
        println!("  {}", p.dim("这里还没有发布版本喵~"));
        return Ok(());
    }
    for item in list {
        let tag = item.get("tagName").and_then(Value::as_str).unwrap_or("?");
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let prerelease = item
            .get("isPrerelease")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let published = item
            .get("publishedAt")
            .and_then(Value::as_str)
            .unwrap_or("");
        let date = published.get(..10).unwrap_or(published);
        let badge = if prerelease {
            p.fg(paint::YELLOW, "预发布")
        } else {
            p.fg(paint::GREEN, "正式版")
        };
        println!(
            "  {}  {}  {}  {}",
            badge,
            p.fg(paint::LAVENDER, tag),
            p.fg(paint::TEXT, &clip(name, 36)),
            p.dim(date)
        );
    }
    Ok(())
}

pub fn issues(limit: usize, repo: Option<&str>, state: IssueState) -> Result<(), String> {
    let limit = limit.max(1).to_string();
    let mut args = vec![
        "issue".to_string(),
        "list".to_string(),
        "--limit".to_string(),
        limit,
        "--state".to_string(),
        state.as_str().to_string(),
        "--json".to_string(),
        "number,title,author,labels,state".to_string(),
    ];
    repo_args(&mut args, repo);
    let value = gh_json(&args)?;
    let list = value.as_array().cloned().unwrap_or_default();
    let p = Paint::auto();
    println!();
    println!(
        "  {} {}",
        p.fg(paint::MAUVE, PR_ICON),
        p.bold("议题")
    );
    println!();
    if list.is_empty() {
        println!("  {}", p.dim("这里没有议题喵~"));
        return Ok(());
    }
    for item in list {
        let number = item
            .get("number")
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_default();
        let title = item.get("title").and_then(Value::as_str).unwrap_or("?");
        let author = item
            .get("author")
            .and_then(|author| author.get("login"))
            .and_then(Value::as_str)
            .unwrap_or("?");
        let issue_state = item.get("state").and_then(Value::as_str).unwrap_or("");
        let color = if issue_state == "OPEN" {
            paint::GREEN
        } else {
            paint::OVERLAY
        };
        let labels: Vec<String> = item
            .get("labels")
            .and_then(Value::as_array)
            .map(|labels| {
                labels
                    .iter()
                    .filter_map(|label| label.get("name").and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let label_text = if labels.is_empty() {
            String::new()
        } else {
            format!("  [{}]", labels.join(", "))
        };
        println!(
            "  {}  {}  {}{}",
            p.fg(paint::YELLOW, &format!("#{number}")),
            p.fg(paint::TEXT, &clip(title, 46)),
            p.fg(color, &format!("{author} · {}", issue_state.to_ascii_lowercase())),
            p.fg(paint::LAVENDER, &label_text)
        );
    }
    Ok(())
}
