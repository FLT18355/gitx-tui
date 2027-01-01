use crate::app::{
    Action, ActionDetailFocus, App, CompareSide, CompareView, DownloadJob, GistField, HELP_SECTIONS, HitBox, IssueKind,
    LANGUAGE_OVERLAY_ANIM_MS, LayoutRects, NetworkTab, Overlay, Page, PullField, ReleaseDraft,
    ReleaseField, RepoPane, SETTINGS_CATEGORIES, SearchScope, StarFolderEdit, StarFolderFilter,
    StatusKind, TaskKind, TextInput, TtlKind, cache_groups,
};
use crate::format;
use crate::icons;
use crate::local;
use crate::model::{
    Issue, IssueState, IssueTimelineEvent, ReleaseAsset, Repo, RepoSort, SearchSort, StarSort,
    TreeEntry, TrendingPeriod, UserSort,
};
use crate::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

const MIN_WIDTH: u16 = 72;
const MIN_HEIGHT: u16 = 22;
const CARD_HEIGHT: u16 = 4;
const CARD_STEP: u16 = 5;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let theme = app.theme.clone();
    fill(frame, area, theme.color("base"));

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        draw_too_small(frame, area, &theme);
        app.hitboxes.clear();
        return;
    }

    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .split(area);
    let mut hits = Vec::new();
    app.layout = LayoutRects::default();
    draw_header(frame, app, &theme, chunks[0], &mut hits);
    match app.page {
        Page::Home => draw_home_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Repositories => draw_repositories_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Starred => draw_starred_page(frame, app, &theme, chunks[1], &mut hits),
        Page::StarFolders => draw_star_folders_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Search => draw_search_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Trending => draw_trending_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Account => draw_account_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Profile => draw_profile_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Notifications => draw_notifications_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Settings => draw_settings_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Insights => draw_insights_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Repo => draw_repo_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Actions => draw_actions_page(frame, app, &theme, chunks[1], &mut hits),
        Page::ActionRunDetail => {
            draw_action_run_detail_page(frame, app, &theme, chunks[1], &mut hits)
        }
        Page::ActionJobLog => draw_action_job_log_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Issues => draw_issues_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Commits => draw_commits_page(frame, app, &theme, chunks[1], &mut hits),
        Page::CommitDetail => draw_commit_detail_page(frame, app, &theme, chunks[1], &mut hits),
        Page::CommitFile => draw_commit_file_page(frame, app, &theme, chunks[1], &mut hits),
        Page::ReleaseDetail => draw_release_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Tags => draw_tags_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Branches => draw_branches_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Forks => draw_forks_page(frame, app, &theme, chunks[1], &mut hits),
        Page::UserStars => draw_user_stars_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Stargazers => draw_stargazers_page(frame, app, &theme, chunks[1], &mut hits),
        Page::RepoStats => draw_repo_stats_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Cache => draw_cache_page(frame, app, &theme, chunks[1], &mut hits),
        Page::IssueDetail => draw_issue_thread_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Gists => draw_gists_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Compare => draw_compare_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Files => draw_file_page(frame, app, &theme, chunks[1], &mut hits),
        Page::Network => draw_network_page(frame, app, &theme, chunks[1], &mut hits),
        Page::LocalClones => draw_local_clones_page(frame, app, &theme, chunks[1], &mut hits),
    }
    draw_footer(frame, app, &theme, chunks[2], &hits);

    // 弹窗：先把底下的页面压暗，再让它从中间卷出来喵~
    // 帮助页和后台任务页是「内容区全屏」，不压暗，顶部页签和底部状态栏仍旧亮着喵~
    let content_fullscreen = matches!(app.overlay, Some(Overlay::Help | Overlay::Backlog));
    if app.overlay.is_some() {
        hits.clear();
        if !content_fullscreen {
            dim_backdrop(frame, &theme, area);
        }
    }
    let dimmed_backdrop =
        (!content_fullscreen && app.overlay_animating()).then(|| frame.buffer_mut().clone());
    match app.overlay {
        Some(Overlay::Help) => {
            draw_help(frame, app, &theme, chunks[1], &mut hits);
            // 把导航栏和状态栏补回来，帮助页只吃掉中间的内容区喵~
            draw_header(frame, app, &theme, chunks[0], &mut hits);
            draw_footer(frame, app, &theme, chunks[2], &hits);
        }
        Some(Overlay::Languages) => draw_languages_overlay(
            frame,
            app,
            &theme,
            area,
            &mut hits,
            language_overlay_progress(app),
        ),
        Some(Overlay::Topics) => draw_topics_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::NewIssue) => draw_new_issue_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::EditRepo) => draw_repo_edit_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::CloneRepo) => draw_clone_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::LocalClone) => draw_local_clone_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::LocalBranches) => {
            draw_local_branch_overlay(frame, app, &theme, area, &mut hits)
        }
        Some(Overlay::DeleteLocalClone) => {
            draw_delete_local_clone_overlay(frame, app, &theme, area, &mut hits)
        }
        Some(Overlay::RunWorkflow) => draw_workflow_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::ForkRepo) => draw_fork_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::DeleteRepo) => draw_delete_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::Palette) => draw_palette(frame, app, &theme, area, &mut hits),
        Some(Overlay::Themes) => draw_theme_studio(frame, app, &theme, area, &mut hits),
        Some(Overlay::CancelRun) => draw_cancel_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::NewGist) => draw_new_gist_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::DeleteGist) => draw_delete_gist_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::NewPull) => draw_new_pull_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::MergePr) => draw_merge_overlay(frame, app, &theme, area, &mut hits),
        Some(Overlay::PublishRelease) => {
            draw_publish_release_overlay(frame, app, &theme, area, &mut hits)
        }
        Some(Overlay::DeleteReleaseAsset) => {
            draw_delete_release_asset_overlay(frame, app, &theme, area, &mut hits)
        }
        Some(Overlay::NotificationDetail) => {
            draw_notification_detail_overlay(frame, app, &theme, area, &mut hits)
        }
        Some(Overlay::Backlog) => {
            draw_backlog_page(frame, app, &theme, chunks[1], &mut hits);
            // 后台任务页也只占中间内容区，顶栏和底栏照样留着喵~
            draw_header(frame, app, &theme, chunks[0], &mut hits);
            draw_footer(frame, app, &theme, chunks[2], &hits);
        }
        None => app.layout.overlay = Rect::default(),
    }

    if let Some(backdrop) = dimmed_backdrop.as_ref() {
        reveal_overlay(frame, backdrop, app.overlay_progress());
    }

    if app.overlay.is_none()
        && let Some((overlay, at)) = app.language_overlay_closing
    {
        let elapsed = at.elapsed().as_millis() as f32;
        if elapsed < LANGUAGE_OVERLAY_ANIM_MS {
            let progress = 1.0 - elapsed / LANGUAGE_OVERLAY_ANIM_MS;
            if overlay == Overlay::Languages {
                draw_languages_overlay(frame, app, &theme, area, &mut hits, progress);
            }
            hits.clear();
        }
    }

    app.hitboxes = hits;
    colorize_icons(frame.buffer_mut(), &theme);
}

fn draw_header(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let rule = |width: usize| {
        Line::from(Span::styled(
            "─".repeat(width),
            Style::default().fg(theme.color("surface1")),
        ))
    };
    let brand = Rect::new(area.x + 2, area.y, area.width.saturating_sub(4), 1);
    let mut title = vec![Span::styled(
        format!("{} ", icons::GITHUB),
        Style::default().fg(theme.color("blue")),
    )];
    let brand_spans = vec![
        (
            "gxt".to_string(),
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD),
        ),
        (
            " · github workspace".to_string(),
            Style::default().fg(theme.color("blue")),
        ),
    ];
    title.extend(
        brand_spans
            .into_iter()
            .map(|(text, style)| Span::styled(text, style)),
    );
    if area.width > 96 {
        title.push(Span::styled(
            format!("   {} 终端里的 GitHub 工作台", icons::SPARKLE),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(title)), brand);

    if app.settings_only {
        frame.render_widget(
            Paragraph::new("全局设置喵~  Ctrl+S 保存  Esc 退出喵~")
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), 1),
        );
        frame.render_widget(
            Paragraph::new(rule(area.width as usize)),
            Rect::new(area.x, area.y + 2, area.width, 1),
        );
        return;
    }

    let unread = app.unread_notifications();
    let account = if unread > 0 {
        format!(
            "{} 账号 {}   {} {unread} 条未读   {} {}喵~",
            icons::USER,
            app.auth_label(),
            icons::BELL,
            icons::PALETTE,
            app.theme.display_name()
        )
    } else {
        format!(
            "{} 账号 {}   {} {}喵~",
            icons::USER,
            app.auth_label(),
            icons::PALETTE,
            app.theme.display_name()
        )
    };
    if area.width > 126 {
        let account_width = format::text_width(&account) as u16 + 2;
        let right = Rect::new(
            area.x + area.width.saturating_sub(account_width),
            area.y,
            account_width,
            1,
        );
        frame.render_widget(
            Paragraph::new(account).style(Style::default().fg(theme.color("subtext0"))),
            right,
        );
    }

    let active = app.page.nav_index().or_else(|| app.return_page.nav_index());
    let labels = [
        icons::label(icons::HOME, "首页喵~"),
        icons::label(icons::REPO, "仓库喵~"),
        icons::label(icons::STAR, "收藏喵~"),
        icons::label(icons::SEARCH, "搜索喵~"),
        icons::label(icons::USER, "账号喵~"),
        if unread > 0 {
            format!("{} 通知 {unread}喵~", icons::BELL)
        } else {
            icons::label(icons::BELL, "通知喵~")
        },
        icons::label(icons::FLAME, "热门喵~"),
        icons::label(icons::CODE, "Gist喵~"),
        icons::label(icons::FOLDER_OPEN, "本地喵~"),
    ];
    let pages = [
        Page::Home,
        Page::Repositories,
        Page::Starred,
        Page::Search,
        Page::Account,
        Page::Notifications,
        Page::Trending,
        Page::Gists,
        Page::LocalClones,
    ];
    let width_list: Vec<u16> = labels
        .iter()
        .map(|label| format::text_width(label) as u16 + 4)
        .collect();
    let total_width = width_list.iter().sum::<u16>() + labels.len().saturating_sub(1) as u16;
    let hint = "0 首页   9 后台任务   Ctrl+K 命令   ? 帮助喵~";
    let hint_text_width = format::text_width(hint) as u16;
    let hint_width = if area.width > 124 && total_width + hint_text_width + 8 <= area.width {
        hint_text_width + 3
    } else {
        0
    };
    let strip_left = area.x + 2;
    let strip_right = area.x + area.width.saturating_sub(hint_width + 3);
    let overflow = total_width > strip_right.saturating_sub(strip_left);
    let arrow_width = 3_u16;
    let tabs_left = if overflow {
        strip_left + arrow_width + 2
    } else {
        strip_left
    };
    let tabs_right = if overflow {
        strip_right.saturating_sub(arrow_width + 2)
    } else {
        strip_right
    };
    let tabs_width = tabs_right.saturating_sub(tabs_left);
    let fit_from = |start: usize| -> usize {
        let mut used = 0_u16;
        let mut count = 0;
        for width in width_list.iter().skip(start) {
            let need = if count == 0 { *width } else { *width + 1 };
            if used.saturating_add(need) > tabs_width {
                break;
            }
            used += need;
            count += 1;
        }
        count
    };
    let capacity = fit_from(0).max(1);
    let max_start = labels.len().saturating_sub(capacity);
    let mut start = app.nav_offset.min(max_start);
    if overflow && fit_from(start) == 0 {
        start = start.saturating_sub(1);
    }
    if !overflow {
        start = 0;
    }
    app.nav_offset = start;

    if overflow {
        for (rect, action, enabled, icon) in [
            (
                Rect::new(strip_left, area.y + 1, arrow_width, 1),
                Action::NavLeft,
                start > 0,
                icons::CHEVRON_LEFT,
            ),
            (
                Rect::new(
                    strip_right.saturating_sub(arrow_width),
                    area.y + 1,
                    arrow_width,
                    1,
                ),
                Action::NavRight,
                start < max_start,
                icons::CHEVRON_RIGHT,
            ),
        ] {
            let hovered = app.hover.as_ref() == Some(&action);
            fill(
                frame,
                rect,
                if hovered && enabled {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
            frame.render_widget(
                Paragraph::new(icon)
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(if enabled {
                        theme.color("blue")
                    } else {
                        theme.color("surface2")
                    })),
                rect,
            );
            register(hits, rect, action);
        }
    }

    let mut x = tabs_left;
    let mut selected_rect = None;
    for (index, label) in labels.iter().enumerate().skip(start) {
        let width = width_list[index];
        if x.saturating_add(width) > tabs_right {
            break;
        }
        let rect = Rect::new(x, area.y + 1, width, 1);
        let selected = Some(index) == active;
        if selected {
            selected_rect = Some(rect);
        }
        let action = Action::Navigate(pages[index]);
        let hovered = app.hover.as_ref() == Some(&action);
        let bg = if selected {
            theme.color("surface1")
        } else if hovered {
            theme.color("surface0")
        } else {
            theme.color("mantle")
        };
        fill(frame, rect, bg);
        let style = if selected {
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD)
        } else if hovered {
            Style::default().fg(theme.color("text"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(format!(" {label} "), style)))
                .alignment(Alignment::Center),
            rect,
        );
        register(hits, rect, action);
        x += width + 1;
    }

    if hint_width > 0 {
        let width = format::text_width(hint) as u16;
        let rect = Rect::new(
            area.x + area.width.saturating_sub(width + 3),
            area.y + 1,
            width,
            1,
        );
        frame.render_widget(
            Paragraph::new(hint).style(Style::default().fg(theme.color("overlay0"))),
            rect,
        );
    }
    frame.render_widget(
        Paragraph::new(rule(area.width as usize)),
        Rect::new(area.x, area.y + 2, area.width, 1),
    );
    if let Some(rect) = selected_rect {
        let underline = Line::from(Span::styled(
            "━".repeat(rect.width as usize),
            Style::default().fg(theme.color("blue")),
        ));
        frame.render_widget(
            Paragraph::new(underline),
            Rect::new(rect.x, area.y + 2, rect.width, 1),
        );
    }
}

fn draw_footer(frame: &mut Frame, app: &App, theme: &Theme, area: Rect, _hits: &[HitBox]) {
    fill(frame, area, theme.color("crust"));
    let busy_color = theme.color("peach");
    let status_rect = Rect::new(area.x + 2, area.y, area.width.saturating_sub(26), 1);
    let (text, color) = if app.overlay == Some(Overlay::Help) {
        let section = HELP_SECTIONS
            .get(app.help_category)
            .unwrap_or(&HELP_SECTIONS[0]);
        (
            format!(
                "{} 帮助喵~ · {} · {} 条小抄",
                icons::INFO,
                section.title,
                section.items.len()
            ),
            theme.color("mauve"),
        )
    } else if let Some(download) = app.download_summary() {
        (format!("{}  {}", app.spinner(), download), busy_color)
    } else if let Some(busy) = app.busy_text() {
        (format!("{}  {}", app.spinner(), busy), busy_color)
    } else {
        let (icon, color) = match app.status.kind {
            StatusKind::Info => (icons::INFO, theme.color("subtext0")),
            StatusKind::Ok => (icons::CHECK, theme.color("green")),
            StatusKind::Error => (icons::WARNING, theme.color("red")),
        };
        (format!("{icon}  {}", app.status.text), color)
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&text, status_rect.width as usize))
            .style(Style::default().fg(color)),
        status_rect,
    );
    let elapsed = app.started_at.elapsed().as_secs();
    let session = if elapsed >= 3600 {
        format!("{}h{:02}m", elapsed / 3600, (elapsed % 3600) / 60)
    } else {
        format!("{}m{:02}s", elapsed / 60, elapsed % 60)
    };
    let timer = format!("{} {session}  ", icons::CLOCK);
    let timer_width = format::text_width(&timer) as u16;
    if area.width > 60 {
        frame.render_widget(
            Paragraph::new(timer)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(
                area.x + area.width.saturating_sub(timer_width),
                area.y,
                timer_width,
                1,
            ),
        );
    }

    if area.width > 68 {
        let info = format!(
            "{} 缓存 {} 个文件 · {}   {} {}喵~",
            icons::DATABASE,
            app.cache_stats.files,
            format::format_size(app.cache_stats.bytes),
            icons::GLOBE,
            proxy_label(app)
        );
        let width = area.width.saturating_sub(2);
        let rect = Rect::new(area.x + 2, area.y + 1, width, 1);
        let hint = hints_for(app);
        let info_width = format::text_width(&info) as u16;
        let left_width = width.saturating_sub(info_width + 2);
        frame.render_widget(
            Paragraph::new(format::truncate(hint, left_width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, left_width, 1),
        );
        frame.render_widget(
            Paragraph::new(info)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, width, 1),
        );
    } else {
        let hint = hints_for(app);
        frame.render_widget(
            Paragraph::new(format::truncate(hint, area.width as usize - 4))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), 1),
        );
    }
}

fn hints_for(app: &App) -> &'static str {
    if app.overlay == Some(Overlay::Help) {
        return "j/k 换分类  g/G 首尾  Tab 下一个  Esc/? 关掉喵~";
    }
    if app.overlay == Some(Overlay::Backlog) {
        return "j/k 挑历史  Enter 退出并进入目录  o 外部打开  d 下载目录  y 复制路径  x 清空  r 刷新  9/Esc 关掉喵~";
    }
    if app.releases_fullscreen && app.page == Page::Repo {
        return "j/k 挑发行版  g/G 首尾  Enter 看详情  o GitHub  / 筛选  F/Esc 退出全屏喵~";
    }
    if app.tree_fullscreen && app.page == Page::Repo {
        return "j/k 滚动    g/G 首尾    PgUp/PgDn 翻页    F/Esc 退出全屏喵~";
    }
    if app.readme_fullscreen && app.page == Page::Repo {
        return "j/k 滚动    g/G 首尾    PgUp/PgDn 翻页    F/Esc 退出全屏喵~";
    }
    match app.page {
        Page::Home => {
            "j/k 挑置顶或最近  Enter 打开  P 置顶仓库  E 随机探索  T 主题  Ctrl+K 命令喵~"
        }
        Page::Insights => "r 刷新统计  E 随机探索  T 主题  Ctrl+K 命令  Esc 回仓库喵~",
        Page::Repositories => {
            "j/k 挑    [ ] 翻页    Enter 打开    / 筛选    e 编辑    f 收藏    l 语言喵~"
        }
        Page::Starred => {
            "j/k 挑  ←/→ 换收藏夹  m 收藏夹  [ ] 翻页  Enter 打开  / 筛选  f 收藏  l 语言喵~"
        }
        Page::StarFolders => {
            "j/k 挑  n 新建  a 加仓库  e 改名  d 删除  Space 归类  Enter 只看  y 清单  Y 路径  o 文件喵~"
        }
        Page::Search => {
            "Enter 搜索  u 仓库/用户  / 筛选  j/k 挑  [ ] 翻页  Enter 打开  x 清历史  Esc 回起始页喵~"
        }
        Page::Trending => "j/k 挑  [ ] 翻页  p 换时段  / 筛选  l 语言  Enter 打开  r 刷新喵~",
        Page::Account => "r 刷新  Enter 主页  n 社交圈  点关注/粉丝进列表  Esc 回仓库喵~",
        Page::Profile => {
            "j/k 挑  / 筛选  [ ] 翻页  Enter 打开  f 关注  n 社交圈  点关注/粉丝进列表喵~"
        }
        Page::Notifications => {
            "j/k 挑通知  Enter 打开  m 已读  M 全部已读  u 未读/全部  r 刷新  Esc 返回喵~"
        }
        Page::Settings => {
            "j/k 选    h/l 调    Tab 换分类    Enter 操作    Ctrl+S 保存    Esc 离开喵~"
        }
        Page::Repo => {
            if app.repo_pane == RepoPane::Tree {
                "j/k 滚树  Tab 换面板  F 文件树全屏  b 分支  C 提交  v 标签  w Fork 们  a 工作流  i 议题  u SSH 喵~"
            } else {
                "Esc 返回  Tab 换面板  F 当前面板全屏  b 分支  C 提交  v 标签  w Fork 们  L 总统计  a 工作流  i 议题  u SSH 喵~"
            }
        }
        Page::Actions => {
            "j/k 挑运行  Enter 全屏详情  o 浏览器  R 重跑  X 取消  x 运行工作流  r 刷新喵~"
        }
        Page::ActionRunDetail => {
            "Tab 换面板  j/k 挑任务/产物  Enter 看日志/下载  d 下载产物  O 任务网页  r 刷新  R 重跑  X 取消  Esc 返回喵~"
        }
        Page::ActionJobLog => {
            "j/k 滚日志  PgUp/PgDn 翻页  g/G 首尾  h/l 横移  / 搜日志  n/N 匹配  r 重读  o 网页  Esc 返回喵~"
        }
        Page::Issues => "j/k 挑  / 筛选  Enter 打开  n 新建  v 类型  s 状态  r 刷新  Esc 返回喵~",
        Page::Commits => {
            "j/k 挑提交  PgUp/PgDn 滚说明  / 筛选  y 复制哈希  Enter 详情  o 浏览器  b 切分支  r 刷新  Esc 返回喵~"
        }
        Page::CommitDetail => {
            "j/k 滚说明  Tab 选文件  Enter 看 diff  o GitHub  y 复制哈希  r 刷新  Esc 回提交列表喵~"
        }
        Page::CommitFile => {
            "j/k 滚动 diff  PgUp/PgDn 翻页  [ ] 换文件  g/G 首尾  r 刷新  o GitHub  Esc 返回喵~"
        }
        Page::ReleaseDetail => {
            "j/k 挑文件  Enter 下载  y 复制链接  e 编辑  D 删附件  o GitHub  PgUp/PgDn 说明喵~"
        }
        Page::Tags => {
            "j/k 挑标签  Enter/o 打开  y 复制名  z 下载 zip  Z 下载 tar.gz  u SSH  r 刷新喵~"
        }
        Page::Branches => {
            "j/k 挑分支  / 搜索  Enter 切换  y 复制名  o GitHub 树  r 刷新  Esc 返回喵~"
        }
        Page::Forks => {
            "j/k 挑 Fork  [ ]/滚到底自动加载  Enter 打开仓库  o 浏览器  y 复制地址  r 刷新  Esc 返回喵~"
        }
        Page::UserStars => {
            "j/k 挑星标仓库  s 筛选  Enter 打开  o 浏览器  r 刷新  Esc 回主页喵~"
        }
        Page::Stargazers => {
            "j/k 挑星标者  s 筛选  Enter 看主页  o 浏览器  r 刷新  Esc 回仓库喵~"
        }
        Page::RepoStats => "j/k 滚语言列表  r 刷新  o 主页  Esc 回仓库喵~",
        Page::Cache => {
            "j/k 挑分组  PgUp/PgDn 翻文件  Enter 清空本组  p 清旧缓存  P 清全部旧  y 复制路径  o 目录  r 刷新  Esc 返回喵~"
        }
        Page::IssueDetail => "j/k 滚正文  c 评论  x 开关  M 合并  o 浏览器  r 刷新  Esc 返回喵~",
        Page::Gists => "j/k 挑 Gist  Tab 换文件  n 新建  D 删除  y 复制  o 浏览器  r 刷新喵~",
        Page::Compare => "j/k 挑  Tab 换 base/head  b 选分支  v 提交/文件  n 建 PR  r 对比喵~",
        Page::Files => {
            if app.file_markdown && app.file_path_is_markdown() {
                "j/k 滚动  g/G 首尾  n/N 匹配  / 搜正文  m 源码  y 复制路径  o 浏览器喵~"
            } else {
                "j/k 滚动  h/l 横移  w 换行  m 渲染  y 复制路径  d 下载  o 浏览器  r 重读喵~"
            }
        }
        Page::Network => "j/k 挑  Tab 换页  Enter 主页  f 关注/取关  o 浏览器  r 刷新  Esc 返回喵~",
        Page::LocalClones => {
            "j/k 挑  Enter 进入  p Pull  u 检查  b 分支  y 复制路径  O 浏览器  d 删除  o 目录喵~"
        }
    }
}

fn draw_repositories_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let sidebar_width = if area.width >= 122 {
        24
    } else if area.width >= 96 {
        22
    } else if area.width >= 82 {
        19
    } else {
        0
    };
    let detail_width = if area.width >= 126 {
        44
    } else if area.width >= 104 {
        38
    } else if area.width >= 90 {
        34
    } else {
        0
    };
    let columns = Layout::horizontal([
        Constraint::Length(sidebar_width),
        Constraint::Min(28),
        Constraint::Length(detail_width),
    ])
    .split(area);
    if sidebar_width > 0 {
        draw_sidebar(frame, app, theme, columns[0], hits);
    }
    draw_repositories_main(frame, app, theme, columns[1], hits);
    if detail_width > 0 {
        draw_repository_detail(frame, app, theme, columns[2], hits);
        app.layout.detail = columns[2];
    }
}

fn draw_sidebar(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let width = area.width.saturating_sub(3);
    let mut y = area.y + 1;

    let login = app
        .user
        .as_ref()
        .map(|user| user.login.clone())
        .or_else(|| app.login.clone())
        .unwrap_or_else(|| "未登录喵~".to_string());
    frame.render_widget(
        Paragraph::new(icons::label(icons::USER, "当前账号喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x + 2, y, width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(&login, width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 2, y, width, 1),
    );
    y += 1;
    let auth = if app.client.token_present() {
        "gh 已经连上啦喵~"
    } else {
        "先跑一下 gh auth login 哦喵~"
    };
    frame.render_widget(
        Paragraph::new(format::truncate(auth, width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x + 2, y, width, 1),
    );
    y += 2;

    let lang_header = Rect::new(area.x, y, area.width.saturating_sub(1), 1);
    let lang_hover = app.hover.as_ref() == Some(&Action::OpenLanguages);
    if lang_hover {
        fill(frame, lang_header, theme.color("surface0"));
    }
    frame.render_widget(
        Paragraph::new(icons::label(icons::CODE, "语言筛选喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x + 2, y, width, 1),
    );
    register(hits, lang_header, Action::OpenLanguages);
    y += 1;

    let total = app.repos.len();
    let all_active = app.language_filter.is_none();
    let all_rect = Rect::new(area.x, y, area.width.saturating_sub(1), 1);
    draw_sidebar_item(
        frame,
        theme,
        all_rect,
        "全部喵~",
        total,
        all_active,
        app.hover.as_ref() == Some(&Action::Language(None)),
    );
    register(hits, all_rect, Action::Language(None));
    y += 1;

    let counts = app.language_counts();
    let language_limit = area.y + area.height.saturating_sub(7);
    let mut shown = 0;
    for (language, count) in &counts {
        if y >= language_limit {
            break;
        }
        let active = app
            .language_filter
            .as_deref()
            .map(|value| value.eq_ignore_ascii_case(language))
            .unwrap_or(false);
        let action = Action::Language(Some(language.clone()));
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(area.x, y, area.width.saturating_sub(1), 1);
        let label = language_text(language, app.config.language_icons);
        draw_sidebar_item(frame, theme, rect, &label, *count, active, hovered);
        register(hits, rect, action);
        shown += 1;
        y += 1;
    }
    if shown < counts.len() && y < area.y + area.height.saturating_sub(4) {
        let action = Action::OpenLanguages;
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(area.x, y, area.width.saturating_sub(1), 1);
        if hovered {
            fill(frame, rect, theme.color("surface0"));
        }
        frame.render_widget(
            Paragraph::new(format!("查看全部 {} 种喵~", counts.len()))
                .style(Style::default().fg(theme.color("blue"))),
            Rect::new(area.x + 2, y, width, 1),
        );
        register(hits, rect, action);
    }

    let cache_top = area.y + area.height.saturating_sub(5);
    if cache_top > y {
        frame.render_widget(
            Paragraph::new(icons::label(icons::DATABASE, "本地缓存喵~"))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + 2, cache_top, width, 1),
        );
        let stats = format!(
            "{} 个文件 · {}喵~",
            app.cache_stats.files,
            format::format_size(app.cache_stats.bytes)
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&stats, width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(area.x + 2, cache_top + 1, width, 1),
        );
        frame.render_widget(
            Paragraph::new("到设置页就能管缓存啦喵~")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + 2, cache_top + 2, width, 1),
        );
    }
}

fn draw_sidebar_item(
    frame: &mut Frame,
    theme: &Theme,
    rect: Rect,
    label: &str,
    count: usize,
    active: bool,
    hovered: bool,
) {
    if active || hovered {
        fill(frame, rect, theme.color("surface0"));
    }
    if active {
        fill(
            frame,
            Rect::new(rect.x, rect.y, 1, rect.height),
            theme.color("blue"),
        );
    }
    let style = if active {
        Style::default()
            .fg(theme.color("blue"))
            .add_modifier(Modifier::BOLD)
    } else if hovered {
        Style::default().fg(theme.color("text"))
    } else {
        Style::default().fg(theme.color("subtext0"))
    };
    let count_text = count.to_string();
    let left = Rect::new(rect.x + 2, rect.y, rect.width.saturating_sub(4), 1);
    frame.render_widget(
        Paragraph::new(format::truncate(label, left.width as usize)).style(style),
        left,
    );
    frame.render_widget(
        Paragraph::new(count_text)
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            rect.x + 2,
            rect.y,
            rect.width.saturating_sub(4),
            rect.height,
        ),
    );
}

fn draw_repositories_main(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::REPO, "人家的仓库喵~"),
        "人家把账号下的仓库都整理好啦喵~",
        "刷新一下喵~",
        Action::Refresh,
        hits,
    );

    let (public, private, languages, stars) = app.repo_stats();
    let stats = format!(
        "公开 {}   私有 {}   语言 {}   星标合计 {}喵~",
        public,
        private,
        languages,
        format::human_count(stars)
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    let chips_y = inner.y + 3;
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, chips_y, inner.width, 1),
        &icons::label(icons::CLOCK, "排序喵~"),
        &[
            (
                RepoSort::Updated.label(),
                Action::SetRepoSort(RepoSort::Updated),
                app.repo_sort == RepoSort::Updated,
            ),
            (
                RepoSort::Stars.label(),
                Action::SetRepoSort(RepoSort::Stars),
                app.repo_sort == RepoSort::Stars,
            ),
            (
                RepoSort::Name.label(),
                Action::SetRepoSort(RepoSort::Name),
                app.repo_sort == RepoSort::Name,
            ),
        ],
    );

    draw_list_filter(
        frame,
        app,
        theme,
        Rect::new(inner.x, inner.y + 4, inner.width, 1),
        hits,
    );
    draw_list_pagination(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
    );
    let list = Rect::new(
        inner.x,
        inner.y + 7,
        inner.width,
        inner.height.saturating_sub(7),
    );
    app.layout.list = list;
    draw_cards(frame, app, theme, list, hits, EmptyKind::Repositories);
}

fn draw_starred_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let summary_width = if area.width >= 118 { 25 } else { 0 };
    let detail_width = if area.width >= 112 {
        38
    } else if area.width >= 94 {
        33
    } else {
        0
    };
    let columns = Layout::horizontal([
        Constraint::Length(summary_width),
        Constraint::Min(28),
        Constraint::Length(detail_width),
    ])
    .split(area);
    if summary_width > 0 {
        draw_starred_summary(frame, app, theme, columns[0]);
    }
    draw_starred_main(frame, app, theme, columns[1], hits);
    if detail_width > 0 {
        draw_repository_detail(frame, app, theme, columns[2], hits);
        app.layout.detail = columns[2];
    }
}

fn draw_starred_summary(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::STAR, "星星小账本喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let (count, languages, stars) = app.starred_stats();
    frame.render_widget(
        Paragraph::new(count.to_string()).style(
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("个仓库收着星星呢喵~").style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{} 语言  {}喵~", icons::CODE, languages))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format!(
            "{} 星标  {}喵~",
            icons::STAR,
            format::human_count(stars)
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 6, inner.width, 1),
    );

    let mut y = inner.y + 9;
    frame.render_widget(
        Paragraph::new(icons::label(icons::INFO, "人家的小提示喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    let note = [
        "收藏列表来自 GitHub喵~",
        "按 m 管理收藏夹分类喵~",
        "←/→ 也能切换收藏夹喵~",
        "双击或按 Enter 就进",
        "仓库页喵~",
    ];
    for line in note {
        frame.render_widget(
            Paragraph::new(format::truncate(line, inner.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
}

fn draw_starred_main(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::STAR, "星星收藏喵~"),
        "点过星星的仓库，都收在这里啦喵~",
        "刷新一下喵~",
        Action::Refresh,
        hits,
    );
    let (count, _, _) = app.starred_stats();
    let visible = app.visible_indices().len();
    let count_line = if app.language_filter.is_some() || app.star_folder_filter_active() {
        let folder = app.star_folder_filter_label();
        let unstarred = app.star_folder_filter_unstarred_count();
        if unstarred > 0 {
            format!(
                "人家这里收着 {count} 个仓库 · 「{folder}」里 {visible} 个收藏，另有 {unstarred} 个未收藏喵~"
            )
        } else {
            format!("人家这里收着 {count} 个仓库 · 「{folder}」里 {visible} 个喵~")
        }
    } else {
        format!("人家这里收着 {count} 个仓库呢喵~")
    };
    frame.render_widget(
        Paragraph::new(count_line).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
        &icons::label(icons::CLOCK, "排序喵~"),
        &[
            (
                StarSort::Starred.label(),
                Action::SetStarSort(StarSort::Starred),
                app.star_sort == StarSort::Starred,
            ),
            (
                StarSort::Updated.label(),
                Action::SetStarSort(StarSort::Updated),
                app.star_sort == StarSort::Updated,
            ),
            (
                StarSort::Stars.label(),
                Action::SetStarSort(StarSort::Stars),
                app.star_sort == StarSort::Stars,
            ),
            (
                StarSort::Name.label(),
                Action::SetStarSort(StarSort::Name),
                app.star_sort == StarSort::Name,
            ),
        ],
    );
    draw_star_folder_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 4, inner.width, 1),
    );
    let language = app.language_filter.as_deref().unwrap_or("全部");
    let language = language_text(language, app.config.language_icons);
    let language_label = format!("{} 语言：{language}喵~", icons::CODE);
    let language_width = format::text_width(&language_label) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 5, language_width.min(inner.width), 1),
        &language_label,
        Action::OpenLanguages,
        app.language_filter.is_some(),
    );
    draw_list_filter(
        frame,
        app,
        theme,
        Rect::new(inner.x, inner.y + 6, inner.width, 1),
        hits,
    );
    draw_list_pagination(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 7, inner.width, 1),
    );
    let list = Rect::new(
        inner.x,
        inner.y + 9,
        inner.width,
        inner.height.saturating_sub(9),
    );
    app.layout.list = list;
    draw_cards(frame, app, theme, list, hits, EmptyKind::Starred);
}

/// 收藏页的收藏夹筛选条：全部 / 未分类 / 每个收藏夹喵~
fn draw_star_folder_chips(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    if area.width < 18 {
        return;
    }
    let label = icons::label(icons::FOLDER_OPEN, "收藏夹喵~");
    let label_width = format::text_width(&label) as u16;
    frame.render_widget(
        Paragraph::new(format::truncate(&label, area.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x, area.y, label_width.min(area.width), 1),
    );
    let manage_label = icons::label(icons::COGS, "管理喵~");
    let manage_width = format::text_width(&manage_label) as u16 + 4;
    let manage_rect = Rect::new(
        area.x + area.width.saturating_sub(manage_width),
        area.y,
        manage_width.min(area.width),
        1,
    );
    let limit = if area.width > label_width + manage_width + 6 {
        manage_rect.x.saturating_sub(1)
    } else {
        area.x + area.width
    };
    if area.width > manage_width + 2 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            manage_rect,
            &manage_label,
            Action::OpenStarFolders,
            false,
        );
    }
    let mut x = area.x + label_width + 2;
    let mut chips: Vec<(String, Action, bool)> = vec![
        (
            "全部".to_string(),
            Action::SetStarFolder(StarFolderFilter::All),
            app.star_folder_filter_chip_active(&StarFolderFilter::All),
        ),
        (
            "未分类".to_string(),
            Action::SetStarFolder(StarFolderFilter::Uncategorized),
            app.star_folder_filter_chip_active(&StarFolderFilter::Uncategorized),
        ),
    ];
    for folder in &app.star_folders {
        let filter = StarFolderFilter::Folder(folder.name.clone());
        chips.push((
            folder.name.clone(),
            Action::SetStarFolder(filter.clone()),
            app.star_folder_filter_chip_active(&filter),
        ));
    }
    for (text, action, active) in chips {
        let width = format::text_width(&text) as u16 + 3;
        if x + width > limit {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let hovered = app.hover.as_ref() == Some(&action);
        let bg = if active {
            theme.color("surface1")
        } else if hovered {
            theme.color("surface0")
        } else {
            theme.color("base")
        };
        fill(frame, rect, bg);
        let style = if active {
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        };
        let shown = format::truncate(&text, width.saturating_sub(2) as usize);
        frame.render_widget(
            Paragraph::new(format!(" {shown}")).style(style),
            rect,
        );
        register(hits, rect, action);
        x += width + 1;
    }
}

/// 收藏夹管理页：整屏看收藏夹列表和右侧速览，像提交页一样舒舒服服喵~
fn draw_star_folders_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下收藏夹页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 收藏夹喵~", icons::FOLDER_OPEN),
            title_width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：统计、输入框和小抄都住这里喵~ ─────────
    let accent = theme.color("mauve");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let selected = app
        .star_folders_selected
        .min(app.star_folders_len().saturating_sub(1));
    let folder_count = app.star_folders.len();
    let pill_text = format!("{} {folder_count} 个收藏夹", icons::FOLDER_OPEN);
    let pill_width = format::text_width(&pill_text) + 2;
    let selected_name = format::clean_text(&app.star_folder_name(selected));
    let target_extra = app
        .star_folder_target
        .as_deref()
        .map(|target| format::text_width(&format!("{} {}", icons::REPO, target)) + 4)
        .unwrap_or(0);
    let name_budget = (hero_width as usize)
        .saturating_sub(pill_width + 3 + target_extra)
        .max(6);
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format::truncate(&selected_name, name_budget),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if let Some(target) = app.star_folder_target.as_deref() {
        heading.push(Span::raw("  "));
        heading.push(Span::styled(
            format!(
                " {} {} ",
                icons::REPO,
                format::truncate(&format::clean_text(target), 22)
            ),
            Style::default()
                .fg(theme.color("blue"))
                .bg(theme.color("surface1")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let (total, languages, stars) = app.starred_stats();
    let uncategorized = app.star_folder_membership_count(1);
    let unstarred_total = app.star_folder_unstarred_total();
    let mut stats = format!(
        "共 {total} 个收藏  ·  未分类 {uncategorized} 个  ·  {languages} 种语言  ·  {} 星标",
        format::human_count(stars)
    );
    if unstarred_total > 0 {
        stats.push_str(&format!("  ·  收藏夹里还有 {unstarred_total} 个未收藏项目"));
    }
    if app.star_folder_filter_active() {
        stats.push_str(&format!(
            "  ·  收藏页筛选：{}",
            format::clean_text(&app.star_folder_filter_label())
        ));
    }
    if app.starred_loading {
        stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    let input_y = hero.y + 3;
    if let Some(edit) = app.star_folder_editing.clone() {
        let label = match &edit {
            StarFolderEdit::New => "新建收藏夹喵~".to_string(),
            StarFolderEdit::Rename(_) => "新的名字喵~".to_string(),
            StarFolderEdit::AddRepo(folder) => format!(
                "往「{}」加仓库喵~",
                format::truncate(&format::clean_text(folder), 18)
            ),
        };
        let label_width = format::text_width(&label) as u16;
        frame.render_widget(
            Paragraph::new(format::truncate(&label, hero_width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(hero_x, input_y, hero_width, 1),
        );
        let field_x = hero_x + label_width.saturating_add(2);
        let field_width = hero_width.saturating_sub(label_width.saturating_add(2));
        if field_width > 0 {
            let field_rect = Rect::new(field_x, input_y, field_width, 1);
            fill(frame, field_rect, theme.color("surface1"));
            let empty = app.star_folder_input.is_empty();
            let (shown, cursor_offset) =
                visible_input(&app.star_folder_input, true, field_width);
            let shown = if empty {
                match &edit {
                    StarFolderEdit::AddRepo(_) => "owner/name 或 GitHub 地址喵~".to_string(),
                    _ => "收藏夹名字喵~".to_string(),
                }
            } else {
                shown
            };
            frame.render_widget(
                Paragraph::new(shown).style(if empty {
                    Style::default().fg(theme.color("overlay0"))
                } else {
                    Style::default().fg(theme.color("text"))
                }),
                field_rect,
            );
            let cursor_x = if empty {
                field_x
            } else {
                field_x
                    + cursor_offset.min(field_width.saturating_sub(1))
            };
            frame.set_cursor_position(Position::new(cursor_x, input_y));
        }
    } else if let Some(target) = app.star_folder_target.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!(
                    "{} 当前仓库：{}喵~",
                    icons::REPO,
                    format::clean_text(target)
                ),
                hero_width as usize,
            ))
            .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(hero_x, input_y, hero_width, 1),
        );
    } else {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "在仓库页按 Ctrl+K 打开收藏夹管理，或在这里按 a 手动加仓库喵~",
                hero_width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(hero_x, input_y, hero_width, 1),
        );
    }

    let hint_y = hero.y + 4;
    if let Some(error) = app.star_folder_error.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, hero_width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(hero_x, hint_y, hero_width, 1),
        );
    } else if let Some(edit) = app.star_folder_editing.as_ref() {
        let editing_hint = match edit {
            StarFolderEdit::AddRepo(_) => {
                "Enter 保存  ·  Esc 取消  ·  支持 owner/name、GitHub 地址和 .git 结尾喵~"
            }
            _ => "Enter 保存  ·  Esc 取消  ·  最多 32 个字喵~",
        };
        frame.render_widget(
            Paragraph::new(format::truncate(editing_hint, hero_width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(hero_x, hint_y, hero_width, 1),
        );
    } else {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "j/k 挑  n 新建  a 加仓库  e 改名  d 删除  Space 归类  Enter 只看  y 清单  Y 路径  o 文件喵~",
                hero_width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(hero_x, hint_y, hero_width, 1),
        );
    }

    // ── 左右圆角面板：收藏夹列表 + 速览喵~ ───────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 5 {
        return;
    }
    let left_width = if content.width >= 96 {
        (content.width * 2 / 5).max(34)
    } else if content.width >= 64 {
        content.width / 2
    } else {
        content.width
    };
    let right_width = if left_width < content.width {
        content.width.saturating_sub(left_width + 2)
    } else {
        0
    };
    let left = Rect::new(content.x, content.y, left_width, content.height);
    app.layout.list = left;
    draw_star_folder_list(frame, app, theme, left, hits);
    if right_width >= 24 {
        let right = Rect::new(
            content.x + left_width + 2,
            content.y,
            right_width,
            content.height,
        );
        app.layout.detail = right;
        draw_star_folder_preview(frame, app, theme, right, hits);
    }
}

/// 左边一列收藏夹：每项两行，和提交列表同款节奏喵~
fn draw_star_folder_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let len = app.star_folders_len();
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::FOLDER_OPEN),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "收藏夹列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {len} 项 "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    if inner.height < 2 || inner.width < 8 || len == 0 {
        return;
    }
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let footer_height = if body.height >= 5 { 1 } else { 0 };
    let list_height = body.height.saturating_sub(footer_height);
    let rows = (list_height / 2).max(1) as usize;
    let selected = app.star_folders_selected.min(len - 1);
    let start = selected
        .saturating_sub(rows.saturating_sub(1))
        .min(len.saturating_sub(rows));
    let end = (start + rows).min(len);
    let hovered = app.hover.clone();
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= body.y + list_height {
            break;
        }
        let rect = Rect::new(body.x, y, body.width, 2);
        let action = Action::SelectStarFolder(index);
        let active_filter = app.star_folder_is_active_filter(index);
        let is_selected = index == selected;
        if is_selected {
            fill(frame, rect, theme.color("surface0"));
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color("mauve"),
            );
        } else if hovered.as_ref() == Some(&action) {
            fill(frame, rect, theme.color("surface1"));
        }
        let icon = if index == 0 {
            icons::STAR
        } else {
            icons::FOLDER_OPEN
        };
        let icon_color = match index {
            0 => theme.color("blue"),
            1 => theme.color("overlay0"),
            _ => theme.color("mauve"),
        };
        let mut spans = vec![Span::styled(
            format!("{icon} "),
            Style::default().fg(icon_color),
        )];
        if index >= 2 && app.star_folder_target.is_some() {
            let checked = app.star_folder_target_in(index);
            spans.push(Span::styled(
                format!(
                    "{} ",
                    if checked {
                        icons::CHECK_SQUARE
                    } else {
                        icons::SQUARE
                    }
                ),
                Style::default().fg(if checked {
                    theme.color("green")
                } else {
                    theme.color("overlay0")
                }),
            ));
        } else {
            spans.push(Span::raw("  "));
        }
        let name = format::clean_text(&app.star_folder_name(index));
        let marker = if active_filter { "  · 当前" } else { "" };
        let name_style = if active_filter || is_selected {
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        };
        spans.push(Span::styled(
            format::truncate(
                &format!("{name}{marker}"),
                rect.width.saturating_sub(6) as usize,
            ),
            name_style,
        ));
        frame.render_widget(
            Paragraph::new(Line::from(spans)),
            Rect::new(rect.x + 2, y, rect.width.saturating_sub(2), 1),
        );

        let count = app.star_folder_membership_count(index);
        let unstarred = app.star_folder_unstarred_count(index);
        let mut meta = match index {
            0 => format!("全部收藏 · {count} 个仓库"),
            1 => format!("未分类 · {count} 个仓库"),
            _ => {
                let mut meta = format!("包含 {count} 个仓库");
                if unstarred > 0 {
                    meta.push_str(&format!("  ·  {unstarred} 个未收藏"));
                }
                meta
            }
        };
        if index >= 2 && app.star_folder_target.is_some() {
            if app.star_folder_target_in(index) {
                meta.push_str(&format!("  ·  {} 已归类", icons::CHECK_CIRCLE));
            } else {
                meta.push_str(&format!("  ·  {} 未归类", icons::SQUARE));
            }
        } else if active_filter {
            meta.push_str("  ·  当前筛选");
        }
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!("   {meta}"),
                rect.width.saturating_sub(2) as usize,
            ))
            .style(Style::default().fg(if active_filter {
                theme.color("blue")
            } else {
                theme.color("overlay0")
            })),
            Rect::new(rect.x + 2, y + 1, rect.width.saturating_sub(2), 1),
        );
        register(hits, rect, action);
    }

    if footer_height > 0 {
        let footer = if let Some(target) = app.star_folder_target.as_deref() {
            format!(
                "当前仓库：{}喵~",
                format::clean_text(target)
            )
        } else {
            format!(
                "共 {} 个收藏夹 · star_folders.toml · y 复制仓库清单喵~",
                app.star_folders.len()
            )
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &footer,
                body.width.saturating_sub(2) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x, body.y + body.height - 1, body.width, 1),
        );
    }
}

/// 右边速览：选中收藏夹的说明、成员仓库和快捷按钮喵~
fn draw_star_folder_preview(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 18 || area.height < 4 {
        return;
    }
    let index = app
        .star_folders_selected
        .min(app.star_folders_len().saturating_sub(1));
    let name = app.star_folder_name(index);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::FOLDER_OPEN),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                format::truncate(
                    &format!("{} 喵~", format::clean_text(&name)),
                    area.width.saturating_sub(10) as usize,
                ),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " 速览 ",
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    if inner.height < 4 || inner.width < 10 {
        return;
    }
    let x = inner.x + 1;
    let width = inner.width.saturating_sub(2);
    let bottom = inner.y + inner.height;
    let reserved = if inner.height >= 8 {
        2
    } else if inner.height >= 5 {
        1
    } else {
        0
    };
    let list_bottom = bottom.saturating_sub(reserved);
    let mut y = inner.y;

    let active_filter = app.star_folder_is_active_filter(index);
    let icon = if index == 0 {
        icons::STAR
    } else {
        icons::FOLDER_OPEN
    };
    let icon_color = match index {
        0 => theme.color("blue"),
        1 => theme.color("overlay0"),
        _ => theme.color("mauve"),
    };
    let mut heading = vec![
        Span::styled(format!("{icon} "), Style::default().fg(icon_color)),
        Span::styled(
            format::truncate(
                &format::clean_text(&name),
                width.saturating_sub(12) as usize,
            ),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if active_filter {
        heading.push(Span::raw(" "));
        heading.push(Span::styled(
            " 当前筛选 ",
            Style::default()
                .bg(theme.color("blue"))
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if y < list_bottom {
        frame.render_widget(
            Paragraph::new(Line::from(heading)),
            Rect::new(x, y, width, 1),
        );
        y += 1;
    }

    let description = match index {
        0 => "全部收藏的仓库都乖乖排在这里喵~",
        1 => "还没有放进任何收藏夹的仓库喵~",
        _ => "收藏和未收藏的项目都会显示，方便分享和迁移喵~",
    };
    if y < list_bottom {
        frame.render_widget(
            Paragraph::new(format::truncate(description, width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(x, y, width, 1),
        );
        y += 1;
    }

    let count = app.star_folder_membership_count(index);
    let unstarred = app.star_folder_unstarred_count(index);
    let mut stat = if unstarred > 0 {
        format!("{count} 个仓库 · {unstarred} 个未收藏")
    } else {
        format!("{count} 个收藏仓库")
    };
    if let Some(target) = app.star_folder_target.as_deref() {
        let target_short = format::truncate(&format::clean_text(target), 24);
        if index >= 2 {
            let inside = app.star_folder_target_in(index);
            stat.push_str(&format!(
                "  ·  当前仓库{}：{target_short}",
                if inside { "已包含" } else { "未包含" }
            ));
        } else {
            stat.push_str(&format!("  ·  当前仓库：{target_short}"));
        }
    }
    if y < list_bottom {
        frame.render_widget(
            Paragraph::new(format::truncate(&stat, width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(x, y, width, 1),
        );
        y += 1;
    }

    let list_top = (y + 1).min(list_bottom);
    let list_height = list_bottom.saturating_sub(list_top);
    if list_height > 0 {
        let repos = app.star_folder_repos(index);
        let target = app.star_folder_target.clone();
        let starred_status_known = app.starred_status_known();
        if repos.is_empty() {
            let (title, detail) = match index {
                0 => (
                    "还没有收藏的仓库喵~",
                    "去逛逛仓库，按 f 点颗星星吧喵~",
                ),
                1 => (
                    "未分类里空空的喵~",
                    "每一颗收藏都乖乖住进收藏夹啦喵~",
                ),
                _ => (
                    "这个收藏夹还空空的喵~",
                    "按 a 手动加 owner/name，没收藏也能放进来喵~",
                ),
            };
            draw_center_message(
                frame,
                theme,
                Rect::new(x, list_top, width, list_height),
                title,
                detail,
            );
        } else {
            let show_more = repos.len() > list_height as usize && list_height > 1;
            let max_rows = if show_more {
                list_height as usize - 1
            } else {
                list_height as usize
            };
            let shown = repos.len().min(max_rows);
            for (offset, (full_name, repo)) in repos.iter().take(shown).enumerate() {
                let row_y = list_top + offset as u16;
                let row = Rect::new(x, row_y, width, 1);
                let full_name = full_name.as_str();
                let is_target = target
                    .as_deref()
                    .is_some_and(|value| value.eq_ignore_ascii_case(full_name));
                let starred = repo.is_some();
                if is_target {
                    fill(frame, row, theme.color("surface0"));
                } else if !starred {
                    fill(frame, row, theme.color("mantle"));
                }
                let target_width = if is_target {
                    format::text_width(&format!("{} 目标 ", icons::CHECK_CIRCLE)) as u16
                } else {
                    0
                };
                let meta = if let Some(repo) = repo {
                    format!(
                        "{} · {} {}",
                        repo.language_label(),
                        icons::STAR,
                        format::human_count(repo.stargazers_count)
                    )
                } else if starred_status_known {
                    format!("{} 未收藏", icons::STAR_EMPTY)
                } else {
                    format!("{} 收藏状态读取中", icons::CLOCK)
                };
                let meta_width = format::text_width(&meta) as u16;
                let prefix_width = 2 + target_width;
                let show_meta = width >= prefix_width + meta_width + 4;
                let name_budget = width
                    .saturating_sub(
                        prefix_width + if show_meta { meta_width + 2 } else { 0 },
                    )
                    .max(4) as usize;
                let name_style = if is_target {
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.color("text"))
                };
                let mut spans = vec![Span::styled(
                    format!("{} ", icons::REPO),
                    Style::default().fg(if is_target {
                        theme.color("mauve")
                    } else if starred {
                        theme.color("overlay0")
                    } else {
                        theme.color("yellow")
                    }),
                )];
                if is_target {
                    spans.push(Span::styled(
                        format!("{} 目标 ", icons::CHECK_CIRCLE),
                        Style::default()
                            .fg(theme.color("green"))
                            .add_modifier(Modifier::BOLD),
                    ));
                }
                spans.push(Span::styled(
                    format::truncate(&format::clean_text(full_name), name_budget),
                    name_style,
                ));
                frame.render_widget(Paragraph::new(Line::from(spans)), row);
                if show_meta {
                    frame.render_widget(
                        Paragraph::new(format::truncate(&meta, width as usize))
                            .alignment(Alignment::Right)
                            .style(Style::default().fg(if starred {
                                theme.color("overlay0")
                            } else if starred_status_known {
                                theme.color("yellow")
                            } else {
                                theme.color("overlay0")
                            })),
                        row,
                    );
                }
            }
            if show_more {
                let remaining = repos.len().saturating_sub(shown);
                frame.render_widget(
                    Paragraph::new(format::truncate(
                        &format!("... 还有 {remaining} 个喵~"),
                        width as usize,
                    ))
                    .style(Style::default().fg(theme.color("overlay0"))),
                    Rect::new(x, list_top + max_rows as u16, width, 1),
                );
            }
        }
    }

    if reserved >= 1 && inner.height >= 5 {
        let buttons_y = bottom - 1;
        let mut bx = x;
        for (label, action, primary) in [
            ("新建", Action::StartNewStarFolder, false),
            ("加仓库", Action::StartAddStarFolderRepo, false),
            ("归类", Action::ToggleStarFolderTarget, false),
            ("只看", Action::ApplyStarFolder, true),
            ("改名", Action::StartRenameStarFolder, false),
            ("删除", Action::DeleteStarFolder, false),
        ] {
            let button_width = format::text_width(label) as u16 + 4;
            if bx.saturating_add(button_width) > x + width {
                break;
            }
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(bx, buttons_y, button_width, 1),
                label,
                action,
                primary,
            );
            bx += button_width + 1;
        }
        if reserved >= 2 {
            let hint_y = buttons_y.saturating_sub(1);
            frame.render_widget(
                Paragraph::new(format::truncate(
                    "Space 归类 · a 加仓库 · y 复制清单 · Y 文件路径 · o 打开文件喵~",
                    width as usize,
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(x, hint_y, width, 1),
            );
        }
    }
}

fn draw_search_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    let scope = app.search_scope;
    let (title, subtitle) = match scope {
        SearchScope::Repositories => (
            icons::label(icons::SEARCH, "找仓库喵~"),
            "Fork 也一起搜出来喵~ 按 u 切到用户搜索喵~",
        ),
        SearchScope::Users => (
            icons::label(icons::USER, "找用户喵~"),
            "搜 GitHub 用户名、昵称或简介，回车进主页喵~",
        ),
    };
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &title,
        subtitle,
        "刷新一下喵~",
        Action::Refresh,
        hits,
    );

    let search_rect = Rect::new(inner.x, inner.y + 3, inner.width, 3);
    draw_search_field(frame, app, theme, search_rect, hits);
    app.layout.search = search_rect;

    let scope_y = search_rect.y + 4;
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, scope_y, inner.width, 1),
        &icons::label(icons::SEARCH, "搜什么喵~"),
        &[
            (
                SearchScope::Repositories.label(),
                Action::SetSearchScope(SearchScope::Repositories),
                scope == SearchScope::Repositories,
            ),
            (
                SearchScope::Users.label(),
                Action::SetSearchScope(SearchScope::Users),
                scope == SearchScope::Users,
            ),
        ],
    );

    let sort_y = scope_y + 1;
    if scope == SearchScope::Repositories {
        let language = app.language_filter.as_deref().unwrap_or("全部");
        let language = language_text(language, app.config.language_icons);
        let language_label = format!("{} 语言：{language}喵~", icons::CODE);
        let language_width = format::text_width(&language_label) as u16 + 4;
        let show_language = inner.width > language_width + 36;
        let chips_width = if show_language {
            inner.width.saturating_sub(language_width + 1)
        } else {
            inner.width
        };
        draw_sort_chips(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, sort_y, chips_width, 1),
            &icons::label(icons::CLOCK, "排序喵~"),
            &[
                (
                    SearchSort::BestMatch.label(),
                    Action::SetSearchSort(SearchSort::BestMatch),
                    app.search_sort == SearchSort::BestMatch,
                ),
                (
                    SearchSort::Stars.label(),
                    Action::SetSearchSort(SearchSort::Stars),
                    app.search_sort == SearchSort::Stars,
                ),
                (
                    SearchSort::Updated.label(),
                    Action::SetSearchSort(SearchSort::Updated),
                    app.search_sort == SearchSort::Updated,
                ),
            ],
        );
        if show_language {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(
                    inner.x + inner.width.saturating_sub(language_width),
                    sort_y,
                    language_width,
                    1,
                ),
                &language_label,
                Action::OpenLanguages,
                app.language_filter.is_some(),
            );
        }
    } else {
        draw_sort_chips(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, sort_y, inner.width, 1),
            &icons::label(icons::USER, "排序喵~"),
            &[
                (
                    UserSort::BestMatch.label(),
                    Action::SetSearchUserSort(UserSort::BestMatch),
                    app.search_user_sort == UserSort::BestMatch,
                ),
                (
                    UserSort::Followers.label(),
                    Action::SetSearchUserSort(UserSort::Followers),
                    app.search_user_sort == UserSort::Followers,
                ),
                (
                    UserSort::Repositories.label(),
                    Action::SetSearchUserSort(UserSort::Repositories),
                    app.search_user_sort == UserSort::Repositories,
                ),
                (
                    UserSort::Joined.label(),
                    Action::SetSearchUserSort(UserSort::Joined),
                    app.search_user_sort == UserSort::Joined,
                ),
            ],
        );
    }

    let query = app
        .search_submitted
        .clone()
        .filter(|query| !query.trim().is_empty())
        .or_else(|| {
            let input = app.search_input.value.trim();
            (!input.is_empty()).then(|| input.to_string())
        });
    let depth_y = sort_y + 1;
    let gh_label = icons::label(icons::EXTERNAL, "GitHub 搜喵~");
    let gh_width = format::text_width(&gh_label) as u16 + 4;
    let reset_label = icons::label(icons::BACK, "回到起始页喵~");
    let reset_width = format::text_width(&reset_label) as u16 + 4;
    let show_reset = app.search_submitted.is_some() && inner.width > reset_width + 24;
    let show_gh = query.is_some()
        && inner.width > gh_width + 28 + if show_reset { reset_width + 1 } else { 0 };
    let mut depth = app.search_depth_label();
    if app.list_filter_active() {
        let filtered = match scope {
            SearchScope::Repositories => app.visible_indices().len(),
            SearchScope::Users => app.search_user_indices().len(),
        };
        depth.push_str(&format!(" · 筛出 {filtered} 个"));
    }
    let reserve =
        if show_gh { gh_width + 1 } else { 0 } + if show_reset { reset_width + 1 } else { 0 };
    let depth_width = inner.width.saturating_sub(reserve).max(8);
    frame.render_widget(
        Paragraph::new(format::truncate(&depth, depth_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, depth_y, depth_width, 1),
    );
    let mut right_x = inner.x + inner.width;
    if let Some(mut query) = query
        && show_gh
    {
        let search_type = match scope {
            SearchScope::Repositories => {
                if let Some(language) = app.language_filter.as_deref() {
                    query.push_str(&format!(" language:{language}"));
                }
                "repositories"
            }
            SearchScope::Users => "users",
        };
        let mut url = format!(
            "https://github.com/search?q={}&type={search_type}",
            crate::api::percent_encode(&query)
        );
        if scope == SearchScope::Repositories {
            match app.search_sort {
                SearchSort::Stars => url.push_str("&s=stars&o=desc"),
                SearchSort::Updated => url.push_str("&s=updated&o=desc"),
                SearchSort::BestMatch => {}
            }
        }
        right_x -= gh_width;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right_x, depth_y, gh_width, 1),
            &gh_label,
            Action::OpenExternal(url),
            false,
        );
        right_x = right_x.saturating_sub(1);
    }
    if show_reset {
        right_x -= reset_width;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right_x, depth_y, reset_width, 1),
            &reset_label,
            Action::ResetSearch,
            false,
        );
    }

    draw_list_filter(
        frame,
        app,
        theme,
        Rect::new(inner.x, sort_y + 2, inner.width, 1),
        hits,
    );

    if scope == SearchScope::Users {
        let count = app.search_user_total.unwrap_or(0);
        let visible = app.search_user_indices().len();
        let current = if visible == 0 {
            0
        } else {
            app.search_user_selected.saturating_add(1)
        };
        let label = if app.search_submitted.is_some() {
            format!(
                "{} {} 个用户 · 当前 {current}/{visible} · j/k 挑 · [ ] 翻 · Enter 主页喵~",
                icons::USER,
                format::human_count(count)
            )
        } else {
            format!("{} 还没开始找用户喵~", icons::SEARCH)
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&label, inner.width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, sort_y + 3, inner.width, 1),
        );
    } else {
        draw_list_pagination(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, sort_y + 3, inner.width, 1),
        );
    }
    let content = Rect::new(
        inner.x,
        sort_y + 4,
        inner.width,
        inner.height.saturating_sub(sort_y - inner.y + 4),
    );
    if scope == SearchScope::Users {
        app.layout.list = content;
        draw_search_users(frame, app, theme, content, hits);
        return;
    }
    let detail_width = if area.width >= 116 {
        42
    } else if area.width >= 96 {
        35
    } else {
        0
    };
    let columns =
        Layout::horizontal([Constraint::Min(30), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    draw_cards(frame, app, theme, columns[0], hits, EmptyKind::Search);
    if detail_width > 0 {
        draw_repository_detail(frame, app, theme, columns[1], hits);
        app.layout.detail = columns[1];
    }
}

fn draw_search_users(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if app.search_submitted.is_none() {
        draw_search_history(frame, app, theme, area, hits);
        return;
    }
    if app.search_user_loading {
        draw_center_message(
            frame,
            theme,
            area,
            &format!("{} 人家正在找用户喵~...", app.spinner()),
            "GitHub 一有消息人家就摆上来喵~",
        );
        return;
    }
    let indices = app.search_user_indices();
    if indices.is_empty() {
        let (title, detail) = if app.list_filter_active() {
            (
                "没有匹配的用户喵~",
                "换个关键词，或者按 / 改一下筛选条件喵~",
            )
        } else {
            ("没有找到用户喵~", "换个名字再试试，或者按 u 回去搜仓库喵~")
        };
        draw_center_message(
            frame,
            theme,
            area,
            &format!("{}  {title}", icons::USER),
            detail,
        );
        return;
    }
    let rows = (area.height / 2).max(1) as usize;
    let selected = app.search_user_selected.min(indices.len() - 1);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(indices.len());
    for (offset, position) in (start..end).enumerate() {
        let y = area.y + offset as u16 * 2;
        if y + 1 >= area.y + area.height {
            break;
        }
        let rect = Rect::new(area.x, y, area.width.saturating_sub(1), 2);
        if position == selected {
            fill(frame, rect, theme.color("surface0"));
        }
        let user = &app.search_users[indices[position]];
        let marker = if position == selected {
            icons::CHEVRON_RIGHT
        } else {
            " "
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{marker} {} ", icons::USER),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format!("@{}", user.login),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {}", user.display_name()),
                    Style::default().fg(theme.color("subtext0")),
                ),
            ])),
            Rect::new(area.x + 1, y, rect.width.saturating_sub(1), 1),
        );
        let hydrated = app.search_user_details.contains(&user.login);
        let meta = if hydrated {
            let bio = user
                .bio
                .as_deref()
                .map(format::clean_text)
                .filter(|bio| !bio.trim().is_empty())
                .map(|bio| format!(" · {}", format::truncate(&bio, 44)))
                .unwrap_or_default();
            let location = user
                .location
                .as_deref()
                .map(format::clean_text)
                .filter(|location| !location.trim().is_empty())
                .map(|location| format!(" · {}", format::truncate(&location, 24)))
                .unwrap_or_default();
            format!(
                "   {} 粉丝 · {} 关注 · {} 仓库{}{}",
                format::human_count(user.followers),
                format::human_count(user.following),
                user.public_repos,
                location,
                bio
            )
        } else if app.client.token_present() {
            "   GitHub 用户 · 资料加载中喵~".to_string()
        } else {
            "   GitHub 用户 · 登录后可看粉丝数据喵~".to_string()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &meta,
                rect.width.saturating_sub(1) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + 1, y + 1, rect.width.saturating_sub(1), 1),
        );
        register(hits, rect, Action::SelectSearchUser(position));
    }
}

fn draw_trending_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    let period = app.trending_period;
    let total = app
        .trending_total
        .map(format::human_count)
        .unwrap_or_else(|| "?".to_string());
    let language = app
        .language_filter
        .as_deref()
        .map(|language| {
            format!(
                " · 只看 {}",
                language_text(language, app.config.language_icons)
            )
        })
        .unwrap_or_default();
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::FLAME, "热门仓库喵~"),
        &format!(
            "GitHub 最近{}涨星最快的仓库，一共 {total} 个{language}喵~按 p 换时段哦喵~",
            period.short_label()
        ),
        "刷新一下喵~",
        Action::Refresh,
        hits,
    );

    let chips_y = inner.y + 3;
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, chips_y, inner.width, 1),
        &icons::label(icons::CLOCK, "时段喵~"),
        &[
            (
                TrendingPeriod::Daily.label(),
                Action::SetTrendingPeriod(TrendingPeriod::Daily),
                period == TrendingPeriod::Daily,
            ),
            (
                TrendingPeriod::Weekly.label(),
                Action::SetTrendingPeriod(TrendingPeriod::Weekly),
                period == TrendingPeriod::Weekly,
            ),
            (
                TrendingPeriod::Monthly.label(),
                Action::SetTrendingPeriod(TrendingPeriod::Monthly),
                period == TrendingPeriod::Monthly,
            ),
        ],
    );
    draw_list_filter(
        frame,
        app,
        theme,
        Rect::new(inner.x, chips_y + 1, inner.width, 1),
        hits,
    );
    draw_list_pagination(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, chips_y + 2, inner.width, 1),
    );
    let content = Rect::new(
        inner.x,
        chips_y + 3,
        inner.width,
        inner.height.saturating_sub(chips_y - inner.y + 3),
    );
    let detail_width = if area.width >= 116 {
        42
    } else if area.width >= 96 {
        35
    } else {
        0
    };
    let columns =
        Layout::horizontal([Constraint::Min(30), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    draw_cards(frame, app, theme, columns[0], hits, EmptyKind::Trending);
    if detail_width > 0 {
        draw_repository_detail(frame, app, theme, columns[1], hits);
        app.layout.detail = columns[1];
    }
}

fn draw_account_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let width = area.width.saturating_sub(8).min(112);
    let left = area.x + (area.width.saturating_sub(width)) / 2;
    let inner = Rect::new(left, area.y + 1, width, area.height.saturating_sub(2));
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::USER, "账号喵~"),
        "小档案、额度，还有你的社交圈都在这里喵~",
        "刷新喵~",
        Action::Refresh,
        hits,
    );

    let (public, private, languages, stars) = app.repo_stats();
    let (starred, starred_languages, starred_stars) = app.starred_stats();
    let summary = format!(
        "{} 公开 {} · 私有 {} · 语言 {} 种 · 星标 {}    {} 收藏 {} · 语言 {} 种 · 星标 {} · n 看社交圈喵~",
        icons::REPO,
        public,
        private,
        languages,
        format::human_count(stars),
        icons::STAR,
        starred,
        starred_languages,
        format::human_count(starred_stars)
    );
    fill(
        frame,
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
        theme.color("surface0"),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &summary,
            inner.width.saturating_sub(1) as usize,
        ))
        .style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(inner.x + 1, inner.y + 2, inner.width.saturating_sub(1), 1),
    );

    let content = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(3),
    );
    if content.height < 8 {
        return;
    }
    let left_width = content.width.saturating_mul(11) / 20;
    let gap = 2;
    let profile_rect = Rect::new(content.x, content.y, left_width, content.height);
    let quota_rect = Rect::new(
        content.x + left_width + gap,
        content.y,
        content.width.saturating_sub(left_width + gap),
        content.height,
    );
    draw_account_profile(frame, app, theme, profile_rect, hits);
    draw_account_quota(frame, app, theme, quota_rect, hits);
}

fn draw_home_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let width = area.width.saturating_sub(6).min(128);
    let left = area.x + (area.width.saturating_sub(width)) / 2;
    let inner = Rect::new(left, area.y + 1, width, area.height.saturating_sub(2));
    if inner.width < 44 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下首页喵~",
        );
        return;
    }

    let login = app
        .user
        .as_ref()
        .map(|user| user.login.clone())
        .or_else(|| app.login.clone())
        .unwrap_or_else(|| app.auth_label());
    let greeting = format!("欢迎回来，@{login}喵~");
    let title_width = inner.width.saturating_sub(22);
    frame.render_widget(
        Paragraph::new(format::truncate(&greeting, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, title_width, 1),
    );
    if inner.width > 82 {
        let palette = icons::label(icons::COMMAND, "Ctrl+K 命令喵~");
        let palette_width = format::text_width(&palette) as u16 + 4;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(
                inner.x + inner.width.saturating_sub(palette_width),
                inner.y,
                palette_width,
                1,
            ),
            &palette,
            Action::OpenPalette,
            false,
        );
    }
    let summary = format!(
        "{} 个仓库 · {} 个收藏 · {} 条未读通知 · 置顶 {} 个喵~",
        app.repos.len(),
        app.starred.len(),
        app.unread_notifications(),
        app.pinned_list().len()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&summary, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let content = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(3),
    );
    if content.height < 6 {
        return;
    }
    let stats_height = 4.min(content.height);
    draw_home_stats(
        frame,
        app,
        theme,
        hits,
        Rect::new(content.x, content.y, content.width, stats_height),
    );
    let below_y = content.y + stats_height + 1;
    let below_height = content.height.saturating_sub(stats_height + 1);
    if below_height < 2 {
        return;
    }
    let wide = content.width >= 104;
    let left_width = if wide {
        content.width.saturating_mul(58) / 100
    } else {
        content.width
    };
    let recent = app.recent_list();
    let has_pins = !app.pinned_list().is_empty();
    let recent_height = if recent.is_empty() {
        0
    } else if has_pins {
        below_height / 2
    } else {
        below_height
    };
    let pins_height = below_height.saturating_sub(recent_height);
    if pins_height > 0 {
        draw_home_pins(
            frame,
            app,
            theme,
            hits,
            Rect::new(content.x, below_y, left_width, pins_height),
        );
    }
    if recent_height > 0 {
        draw_home_recent(
            frame,
            app,
            theme,
            hits,
            Rect::new(content.x, below_y + pins_height, left_width, recent_height),
            app.pinned_list().len(),
        );
    }
    if wide {
        let gap = 2;
        let right_col = Rect::new(
            content.x + left_width + gap,
            below_y,
            content.width.saturating_sub(left_width + gap),
            below_height,
        );
        draw_home_quick(frame, app, theme, hits, right_col);
    }
}

fn draw_home_stats(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    let (public, private, _, _) = app.repo_stats();
    let (starred, _, stars) = app.starred_stats();
    let tiles = [
        (
            icons::REPO,
            "仓库喵~",
            app.repos.len().to_string(),
            format!("公开 {public} · 私有 {private}"),
            theme.color("blue"),
        ),
        (
            icons::STAR,
            "收藏喵~",
            starred.to_string(),
            format!("星标合计 {}", format::human_count(stars)),
            theme.color("mauve"),
        ),
        (
            icons::BELL,
            "未读喵~",
            app.unread_notifications().to_string(),
            format!("共 {} 条通知", app.notifications.len()),
            theme.color("peach"),
        ),
        (
            icons::DATABASE,
            "缓存喵~",
            format::format_size(app.cache_stats.bytes),
            format!("{} 个文件", app.cache_stats.files),
            theme.color("green"),
        ),
    ];
    let count = tiles.len() as u16;
    let gap = 1;
    let tile_width = area.width.saturating_sub(gap * count.saturating_sub(1)) / count.max(1);
    for (index, (icon, label, value, detail, accent)) in tiles.iter().enumerate() {
        let rect = Rect::new(
            area.x + index as u16 * (tile_width + gap),
            area.y,
            tile_width,
            area.height,
        );
        if rect.width < 8 {
            continue;
        }
        fill(frame, rect, theme.color("mantle"));
        frame.render_widget(
            Block::new()
                .borders(Borders::ALL)
                .border_type(ratatui::widgets::BorderType::Rounded)
                .border_style(Style::default().fg(theme.color("surface1"))),
            rect,
        );
        fill(
            frame,
            Rect::new(rect.x + 1, rect.y, 1, rect.height.saturating_sub(2)),
            *accent,
        );
        let text_width = rect.width.saturating_sub(4);
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!("{icon} {label}"),
                text_width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay1"))),
            Rect::new(rect.x + 3, rect.y + 1, text_width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    value.clone(),
                    Style::default().fg(*accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {detail}"),
                    Style::default().fg(theme.color("overlay0")),
                ),
            ])),
            Rect::new(rect.x + 3, rect.y + 2, text_width, 1),
        );
        register(hits, rect, Action::Refresh);
    }
}

fn list_window_offset(selected: usize, len: usize, capacity: usize) -> usize {
    if len == 0 {
        return 0;
    }
    selected
        .min(len - 1)
        .saturating_sub(capacity.max(1).saturating_sub(1))
}

fn draw_home_pins(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, area.y, area.width, 1),
        icons::PIN,
        "置顶仓库喵~",
        "按 P 钉住当前仓库",
    );
    let list = Rect::new(
        area.x,
        area.y + 2,
        area.width,
        area.height.saturating_sub(2),
    );
    if list.height == 0 {
        return;
    }
    let pins = app.pinned_list();
    if pins.is_empty() {
        draw_center_message(
            frame,
            theme,
            list,
            "还没有置顶仓库喵~",
            "去仓库列表挑一个，按 P 就能钉在首页啦喵~",
        );
        return;
    }
    app.home_selected = app
        .home_selected
        .min(app.home_items_len().saturating_sub(1));
    let row_height = 2;
    let capacity = (list.height / row_height).max(1) as usize;
    // 选中最近访问时，置顶列表不要再跟着往下滚喵~
    let offset = list_window_offset(app.home_selected, pins.len(), capacity);
    for (slot, (index, repo)) in pins
        .iter()
        .enumerate()
        .skip(offset)
        .take(capacity)
        .enumerate()
    {
        let rect = Rect::new(
            list.x,
            list.y + slot as u16 * row_height,
            list.width,
            row_height.min(list.height.saturating_sub(slot as u16 * row_height)),
        );
        if rect.height == 0 {
            break;
        }
        let action = Action::OpenPin(index);
        let selected = index == app.home_selected;
        let hovered = app.hover.as_ref() == Some(&action);
        if selected || hovered {
            fill(frame, rect, theme.color("surface0"));
        }
        if selected {
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color("mauve"),
            );
        }
        let inner = Rect::new(rect.x + 2, rect.y, rect.width.saturating_sub(4), 1);
        let right = if repo.id == 0 {
            format!("{} 待取回", icons::CLOCK)
        } else {
            format!(
                "{} {}   {}",
                icons::STAR,
                format::human_count(repo.stargazers_count),
                language_with_icon(repo.language_label(), app.config.language_icons)
            )
        };
        let right_width = format::text_width(&right) as u16 + 1;
        let title = if repo.id == 0 {
            repo.display_full_name()
        } else {
            format!("{} / {}", repo.owner_name(), repo.name)
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::PIN),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format::truncate(&title, inner.width.saturating_sub(right_width) as usize),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(inner.x, inner.y, inner.width.saturating_sub(right_width), 1),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );
        if rect.height > 1 {
            let detail = if repo.description_text().is_empty() {
                "这个仓库还没有简介喵~".to_string()
            } else {
                format::clean_text(repo.description_text())
            };
            frame.render_widget(
                Paragraph::new(format::truncate(&detail, inner.width as usize))
                    .style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, inner.y + 1, inner.width, 1),
            );
        }
        register(hits, rect, action);
    }
}

fn draw_home_recent(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
    offset: usize,
) {
    if area.height < 2 {
        return;
    }
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, area.y, area.width, 1),
        icons::CLOCK,
        "最近访问喵~",
        "Enter 回到仓库",
    );
    let list = Rect::new(
        area.x,
        area.y + 2,
        area.width,
        area.height.saturating_sub(2),
    );
    if list.height == 0 {
        return;
    }
    let recents = app.recent_list();
    let row_height = 2;
    let capacity = (list.height / row_height).max(1) as usize;
    let local_selected = app.home_selected.saturating_sub(offset);
    let skip = local_selected.saturating_sub(capacity.saturating_sub(1));
    for (slot, repo) in recents.iter().skip(skip).take(capacity).enumerate() {
        let index = offset + skip + slot;
        let rect = Rect::new(
            list.x,
            list.y + slot as u16 * row_height,
            list.width,
            row_height.min(list.height.saturating_sub(slot as u16 * row_height)),
        );
        if rect.height == 0 {
            break;
        }
        let action = Action::OpenPin(index);
        let selected = index == app.home_selected;
        let hovered = app.hover.as_ref() == Some(&action);
        if selected || hovered {
            fill(frame, rect, theme.color("surface0"));
        }
        if selected {
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color("mauve"),
            );
        }
        let inner = Rect::new(rect.x + 2, rect.y, rect.width.saturating_sub(4), 1);
        let right = if repo.id == 0 {
            format!("{} 待取回", icons::CLOCK)
        } else {
            format!(
                "{} {}   {}",
                icons::STAR,
                format::human_count(repo.stargazers_count),
                language_with_icon(repo.language_label(), app.config.language_icons)
            )
        };
        let right_width = format::text_width(&right) as u16 + 1;
        let title = if repo.id == 0 {
            repo.display_full_name()
        } else {
            format!("{} / {}", repo.owner_name(), repo.name)
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::CLOCK),
                    Style::default().fg(theme.color("overlay0")),
                ),
                Span::styled(
                    format::truncate(&title, inner.width.saturating_sub(right_width) as usize),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(inner.x, inner.y, inner.width.saturating_sub(right_width), 1),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );
        if rect.height > 1 {
            let detail = if repo.description_text().is_empty() {
                "这个仓库还没有简介喵~".to_string()
            } else {
                format::clean_text(repo.description_text())
            };
            frame.render_widget(
                Paragraph::new(format::truncate(&detail, inner.width as usize))
                    .style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, inner.y + 1, inner.width, 1),
            );
        }
        register(hits, rect, action);
    }
}

fn draw_home_quick(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, area.y, area.width, 1),
        icons::SPARKLE,
        "快捷入口喵~",
        "点一下就到",
    );
    let grid_height = 7.min(area.height.saturating_sub(2));
    let grid = Rect::new(area.x, area.y + 2, area.width, grid_height);
    let items = [
        (
            icons::label(icons::REPO, "仓库喵~"),
            Action::Navigate(Page::Repositories),
        ),
        (
            icons::label(icons::SEARCH, "搜索喵~"),
            Action::Navigate(Page::Search),
        ),
        (
            icons::label(icons::FLAME, "热门喵~"),
            Action::Navigate(Page::Trending),
        ),
        (
            icons::label(icons::BELL, "通知喵~"),
            Action::Navigate(Page::Notifications),
        ),
        (
            icons::label(icons::CHART, "洞察喵~"),
            Action::Navigate(Page::Insights),
        ),
        (
            icons::label(icons::SETTINGS, "设置喵~"),
            Action::Navigate(Page::Settings),
        ),
        (icons::label(icons::THEME, "主题喵~"), Action::OpenThemes),
        (icons::label(icons::RANDOM, "随机喵~"), Action::RandomRepo),
    ];
    let row_gap = 1;
    let column_width = grid.width.saturating_sub(1) / 2;
    for (index, (label, action)) in items.iter().enumerate() {
        let column = index % 2;
        let row = index / 2;
        let rect = Rect::new(
            grid.x + column as u16 * (column_width + 1),
            grid.y + row as u16 * (1 + row_gap),
            column_width,
            1,
        );
        if rect.y >= grid.y + grid.height || rect.width < 8 {
            break;
        }
        draw_button(frame, app, theme, hits, rect, label, action.clone(), false);
    }

    let languages_y = area.y + 2 + grid_height + 1;
    if languages_y + 2 >= area.y + area.height {
        return;
    }
    let languages = app.language_overview();
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, languages_y, area.width, 1),
        icons::CODE,
        "语言分布喵~",
        "仓库 + 收藏",
    );
    let bars = Rect::new(
        area.x,
        languages_y + 2,
        area.width,
        area.height.saturating_sub(languages_y - area.y + 2),
    );
    draw_language_bars(frame, theme, bars, &languages, app.config.language_icons);
}

fn draw_insights_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let width = area.width.saturating_sub(8).min(118);
    let left = area.x + (area.width.saturating_sub(width)) / 2;
    let inner = Rect::new(left, area.y + 1, width, area.height.saturating_sub(2));
    if inner.width < 44 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下洞察页喵~",
        );
        return;
    }
    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::CHART, "数据洞察喵~"),
        "从仓库、收藏、通知和缓存里算出来的小报告喵~",
        "刷新喵~",
        Action::Refresh,
        hits,
    );

    // 一排圆滚滚的小卡片，数字一眼就能看到喵~
    let cards = Rect::new(inner.x, inner.y + 2, inner.width, 3);
    draw_insights_cards(frame, app, theme, cards);

    let content = Rect::new(
        inner.x,
        inner.y + 6,
        inner.width,
        inner.height.saturating_sub(6),
    );
    if content.height < 4 {
        return;
    }
    if content.width >= 92 {
        let left_width = content.width.saturating_mul(56) / 100;
        let gap = 2;
        let left_col = Rect::new(content.x, content.y, left_width, content.height);
        let right_col = Rect::new(
            content.x + left_width + gap,
            content.y,
            content.width.saturating_sub(left_width + gap),
            content.height,
        );
        draw_insights_language_panel(frame, app, theme, left_col);
        draw_insights_quota_panel(frame, app, theme, right_col);
    } else {
        draw_insights_language_panel(frame, app, theme, content);
    }
}

fn draw_insights_cards(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    if area.height < 3 || area.width < 48 {
        return;
    }
    let (public, private, _, stars) = app.repo_stats();
    let (starred, starred_languages, _) = app.starred_stats();
    let languages = app.language_overview().len();
    let cards = [
        (
            icons::REPO,
            theme.color("blue"),
            "仓库",
            app.repos.len().to_string(),
            format!("公开 {public} · 私有 {private}"),
        ),
        (
            icons::STAR,
            theme.color("yellow"),
            "星标总数",
            format::human_count(stars),
            format!("收藏 {starred} 个仓库"),
        ),
        (
            icons::CODE,
            theme.color("mauve"),
            "语言",
            languages.to_string(),
            format!("收藏里 {starred_languages} 种"),
        ),
        (
            icons::BELL,
            theme.color("peach"),
            "未读通知",
            app.unread_notifications().to_string(),
            format!("一共 {} 条", app.notifications.len()),
        ),
    ];
    let gap: u16 = 1;
    let card_width = area.width.saturating_sub(gap * 3) / 4;
    if card_width < 11 {
        return;
    }
    for (index, (icon, color, label, value, note)) in cards.iter().enumerate() {
        let x = area.x + index as u16 * (card_width + gap);
        let rect = Rect::new(x, area.y, card_width, 3);
        fill(frame, rect, theme.color("surface0"));
        // 左边一条彩色小脊背，卡片就活起来啦~
        fill(frame, Rect::new(rect.x, rect.y, 1, 3), *color);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{icon} "), Style::default().fg(*color)),
                Span::styled(label.to_string(), Style::default().fg(theme.color("subtext0"))),
            ])),
            Rect::new(rect.x + 2, rect.y, card_width.saturating_sub(2), 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(value, card_width.saturating_sub(2) as usize)).style(
                Style::default()
                    .fg(*color)
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(rect.x + 2, rect.y + 1, card_width.saturating_sub(2), 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(note, card_width.saturating_sub(2) as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x + 2, rect.y + 2, card_width.saturating_sub(2), 1),
        );
    }
}

fn draw_insights_language_panel(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, area.y, area.width, 1),
        icons::CODE,
        "语言分布喵~",
        "仓库 + 收藏",
    );
    let languages = app.language_overview();
    if languages.is_empty() {
        frame.render_widget(
            Paragraph::new("还没有语言数据喵~按 r 刷新看看")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x, area.y + 2, area.width, 1),
        );
        return;
    }
    let total: usize = languages.iter().map(|(_, count)| count).sum::<usize>().max(1);
    let max = languages
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    let palette = [
        theme.color("mauve"),
        theme.color("blue"),
        theme.color("teal"),
        theme.color("green"),
        theme.color("peach"),
        theme.color("yellow"),
        theme.color("pink"),
        theme.color("sky"),
    ];
    // 语言最多占左半边的六成高，留点地方给星标排行喵~
    let language_rows = (area.height.saturating_sub(2) * 6 / 10).clamp(3, 10) as usize;
    let label_width = 13_u16.min(area.width / 3).max(6);
    for (index, (language, count)) in languages.iter().take(language_rows).enumerate() {
        let y = area.y + 2 + index as u16;
        if y >= area.y + area.height {
            break;
        }
        let color = palette[index % palette.len()];
        let label = language_text(language, app.config.language_icons);
        let icon = if app.config.language_icons && icons::language(language).is_some() {
            "".to_string()
        } else {
            format!("{} ", icons::CODE)
        };
        let percent = (*count * 100).div_ceil(total).min(100);
        let tail = format!(" {percent:>3}%  {count}");
        let tail_width = format::text_width(&tail) as u16;
        let bar_width = area
            .width
            .saturating_sub(label_width + tail_width + 1)
            .max(2);
        let filled = ((bar_width as usize) * count / max).max(1).min(bar_width as usize);
        frame.render_widget(
            Paragraph::new(format!(
                "{icon}{}",
                format::truncate(&label, label_width.saturating_sub(icon_width(&icon)) as usize)
            ))
            .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(area.x, y, label_width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("▰".repeat(filled), Style::default().fg(color)),
                Span::styled(
                    "▱".repeat((bar_width as usize).saturating_sub(filled)),
                    Style::default().fg(theme.color("surface1")),
                ),
            ])),
            Rect::new(area.x + label_width, y, bar_width, 1),
        );
        frame.render_widget(
            Paragraph::new(tail)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + area.width.saturating_sub(tail_width), y, tail_width, 1),
        );
    }

    let top_y = area.y + 2 + language_rows as u16 + 1;
    if top_y + 2 >= area.y + area.height {
        return;
    }
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, top_y, area.width, 1),
        icons::STAR,
        "星标排行喵~",
        "按 star 数",
    );
    let top = app.top_repos_by_stars(6);
    if top.is_empty() {
        frame.render_widget(
            Paragraph::new("还没有仓库数据喵~").style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x, top_y + 2, area.width, 1),
        );
        return;
    }
    let medal = [
        theme.color("yellow"),
        theme.color("subtext0"),
        theme.color("peach"),
    ];
    for (index, repo) in top.iter().enumerate() {
        let y = top_y + 2 + index as u16;
        if y >= area.y + area.height {
            break;
        }
        let color = medal.get(index).copied().unwrap_or(theme.color("overlay0"));
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{:>2}. ", index + 1), Style::default().fg(color)),
                Span::styled(
                    format::truncate(
                        &repo.display_full_name(),
                        area.width.saturating_sub(22) as usize,
                    ),
                    Style::default().fg(theme.color("text")),
                ),
                Span::styled(
                    format!(
                        "  {} {}",
                        icons::STAR,
                        format::human_count(repo.stargazers_count)
                    ),
                    Style::default().fg(color),
                ),
            ])),
            Rect::new(area.x, y, area.width, 1),
        );
    }
}

fn draw_insights_quota_panel(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, area.y, area.width, 1),
        icons::GLOBE,
        "API 额度喵~",
        "GitHub 限量",
    );
    let mut y = area.y + 2;
    match app.rate_limit.as_ref() {
        Some(rate) if !rate.items().is_empty() => {
            for (label, info) in rate.items() {
                if y + 1 >= area.y + area.height {
                    break;
                }
                let ratio = if info.limit == 0 {
                    0.0
                } else {
                    info.remaining as f32 / info.limit as f32
                };
                let color = if ratio > 0.5 {
                    theme.color("green")
                } else if ratio > 0.2 {
                    theme.color("yellow")
                } else {
                    theme.color("red")
                };
                draw_metric_bar(
                    frame,
                    theme,
                    Rect::new(area.x, y, area.width, 1),
                    label,
                    ratio,
                    &format!("{}/{}", info.remaining, info.limit),
                    color,
                    icons::NETWORK,
                );
                y += 2;
            }
        }
        Some(_) => {
            frame.render_widget(
                Paragraph::new("额度信息空空的喵~按 r 刷新看看")
                    .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(area.x, y, area.width, 1),
            );
            y += 1;
        }
        None => {
            frame.render_widget(
                Paragraph::new("还没取到额度信息喵~按 r 刷新看看")
                    .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(area.x, y, area.width, 1),
            );
            y += 1;
        }
    }

    y += 1;
    if y + 1 >= area.y + area.height {
        return;
    }
    draw_section_header(
        frame,
        theme,
        Rect::new(area.x, y, area.width, 1),
        icons::DATABASE,
        "缓存与本地喵~",
        "本地小账本",
    );
    y += 2;
    let clone_count = app
        .download_history
        .iter()
        .filter(|item| item.is_clone())
        .count();
    let file_count = app.download_history.len().saturating_sub(clone_count);
    let rows = [
        (
            icons::DATABASE,
            "缓存",
            format!(
                "{} 个文件 · {}",
                app.cache_stats.files,
                format::format_size(app.cache_stats.bytes)
            ),
            theme.color("green"),
        ),
        (
            icons::FOLDER_OPEN,
            "本地克隆",
            format!("{} 个", app.local_clones.len()),
            theme.color("blue"),
        ),
        (
            icons::DOWNLOAD,
            "下载历史",
            format!("{file_count} 个文件 · {clone_count} 个克隆"),
            theme.color("mauve"),
        ),
        (
            icons::TERMINAL,
            "后台任务",
            format!("{} 个在跑", app.download_jobs.len()),
            theme.color("peach"),
        ),
    ];
    for (icon, label, value, color) in rows {
        if y >= area.y + area.height {
            return;
        }
        frame.render_widget(
            Paragraph::new(format!("{icon} {label}"))
                .style(Style::default().fg(color)),
            Rect::new(area.x, y, area.width, 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &value,
                area.width.saturating_sub(14) as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("text"))),
            Rect::new(area.x + 12, y, area.width.saturating_sub(12), 1),
        );
        y += 1;
    }
}

/// 图标宽度小工具：有些语言图标比一个窄字符宽喵~
fn icon_width(icon: &str) -> u16 {
    format::text_width(icon) as u16
}

fn draw_metric_bar(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    label: &str,
    ratio: f32,
    value: &str,
    color: Color,
    icon: &str,
) {
    if area.width < 12 || area.height == 0 {
        return;
    }
    let label_width = 12_u16.min(area.width / 3).max(6);
    let value_width = (format::text_width(value) as u16)
        .min(area.width / 2)
        .max(3);
    let bar_width = area.width.saturating_sub(label_width + value_width + 1);
    let inner_bar = bar_width.saturating_sub(2).max(1) as usize;
    let filled = (inner_bar as f32 * ratio.clamp(0.0, 1.0)).round() as usize;
    frame.render_widget(
        Paragraph::new(format::truncate(label, label_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(area.x, area.y, label_width, 1),
    );
    let mut spans = vec![Span::styled(format!("{icon} "), Style::default().fg(color))];
    spans.push(Span::styled("▰".repeat(filled), Style::default().fg(color)));
    spans.push(Span::styled(
        "▱".repeat(inner_bar.saturating_sub(filled)),
        Style::default().fg(theme.color("surface1")),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(area.x + label_width, area.y, bar_width, 1),
    );
    frame.render_widget(
        Paragraph::new(value.to_string())
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            area.x + area.width.saturating_sub(value_width),
            area.y,
            value_width,
            1,
        ),
    );
}

fn draw_language_bars(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    languages: &[(String, usize)],
    language_icons: bool,
) {
    if languages.is_empty() || area.height == 0 {
        frame.render_widget(
            Paragraph::new("还没有语言数据喵~").style(Style::default().fg(theme.color("overlay0"))),
            area,
        );
        return;
    }
    let max = languages
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    let palette = [
        theme.color("blue"),
        theme.color("mauve"),
        theme.color("green"),
        theme.color("peach"),
        theme.color("sky"),
        theme.color("pink"),
        theme.color("yellow"),
        theme.color("teal"),
    ];
    for (index, (language, count)) in languages.iter().take(area.height as usize).enumerate() {
        let y = area.y + index as u16;
        let color = palette[index % palette.len()];
        let label = language_text(language, language_icons);
        let icon = if language_icons && icons::language(language).is_some() {
            ""
        } else {
            icons::CODE
        };
        draw_metric_bar(
            frame,
            theme,
            Rect::new(area.x, y, area.width, 1),
            &label,
            *count as f32 / max as f32,
            &count.to_string(),
            color,
            icon,
        );
    }
}

fn draw_section_header(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    icon: &str,
    title: &str,
    note: &str,
) {
    if area.width == 0 {
        return;
    }
    let mut spans = vec![Span::styled(
        format!("{icon} "),
        Style::default().fg(theme.color("blue")),
    )];
    spans.push(Span::styled(
        title.to_string(),
        Style::default()
            .fg(theme.color("text"))
            .add_modifier(Modifier::BOLD),
    ));
    spans.push(Span::styled("  ", Style::default()));
    let used = format::text_width(&format!("{icon} {title}  "));
    let note = if area.width as usize > used + format::text_width(note) + 6 {
        note.to_string()
    } else {
        String::new()
    };
    let note_width = format::text_width(&note);
    let rule_width = (area.width as usize)
        .saturating_sub(used + note_width + 2)
        .max(1);
    spans.push(Span::styled(
        "─".repeat(rule_width),
        Style::default().fg(theme.color("surface1")),
    ));
    if !note.is_empty() {
        spans.push(Span::styled(
            format!("  {note}"),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_profile_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let width = area.width.saturating_sub(8).min(118);
    let left = area.x + (area.width.saturating_sub(width)) / 2;
    let inner = Rect::new(left, area.y + 1, width, area.height.saturating_sub(2));
    if inner.height < 10 || inner.width < 40 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下主页喵~",
        );
        return;
    }

    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y, back_width, 1),
        &back,
        Action::Back,
        false,
    );
    let login = app.profile_login.clone().unwrap_or_default();
    let title = if login.is_empty() {
        "用户主页喵~".to_string()
    } else {
        format!("@{} 的主页喵~", format::clean_text(&login))
    };
    let title_x = inner.x + back_width + 2;
    let refresh = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    let stars = icons::label(icons::STAR, "星标仓库喵~");
    let stars_width = format::text_width(&stars) as u16 + 4;
    let show_stars = refresh_x > title_x + stars_width + 12;
    let title_width = inner
        .width
        .saturating_sub(back_width + refresh_width + stars_width + 6);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(title_x, inner.y, title_width, 1),
    );
    if show_stars {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(refresh_x.saturating_sub(stars_width + 1), inner.y, stars_width, 1),
            &stars,
            Action::OpenUserStars,
            false,
        );
    }
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::Refresh,
        false,
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            "小档案和全部公开仓库都在这喵~ 点关注/粉丝数字进社交圈，/ 筛选仓库喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("─".repeat(inner.width as usize))
            .style(Style::default().fg(theme.color("surface1"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    let content = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(3),
    );
    if content.height < 6 {
        return;
    }
    if content.width >= 96 {
        let profile_width = content.width.saturating_mul(2) / 5;
        let gap = 2;
        let profile_rect = Rect::new(content.x, content.y, profile_width, content.height);
        let list_rect = Rect::new(
            content.x + profile_width + gap,
            content.y,
            content.width.saturating_sub(profile_width + gap),
            content.height,
        );
        draw_profile_card(frame, app, theme, profile_rect, hits);
        draw_profile_repos(frame, app, theme, list_rect, hits);
    } else {
        let profile_height = (content.height.saturating_mul(2) / 5)
            .clamp(6, 12)
            .min(content.height.saturating_sub(4));
        let profile_rect = Rect::new(content.x, content.y, content.width, profile_height);
        let list_rect = Rect::new(
            content.x,
            content.y + profile_height + 1,
            content.width,
            content.height.saturating_sub(profile_height + 1),
        );
        draw_profile_card(frame, app, theme, profile_rect, hits);
        draw_profile_repos(frame, app, theme, list_rect, hits);
    }
}

fn draw_profile_card(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let accent = if app.profile_user.is_some() {
        theme.color("mauve")
    } else {
        theme.color("surface0")
    };
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 6 || inner.width < 12 {
        if let Some(user) = app.profile_user.as_ref() {
            frame.render_widget(
                Paragraph::new(format::truncate(
                    &format!("@{} · {}", user.login, format::human_count(user.followers)),
                    inner.width as usize,
                ))
                .style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, inner.y, inner.width, 1),
            );
        }
        return;
    }
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::USER),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "用户小档案喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let Some(user) = app.profile_user.as_ref() else {
        let detail = if app.profile_user_loading {
            format!("{} 人家正在问 GitHub 喵~...", app.spinner())
        } else {
            app.profile_error
                .as_deref()
                .unwrap_or("按 r 刷新一下，人家再去取喵~")
                .to_string()
        };
        draw_center_message(frame, theme, area, "资料还没拿来喵~", &detail);
        return;
    };
    frame.render_widget(
        Paragraph::new(format::truncate(user.display_name(), inner.width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("@{}", user.login),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("blue"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    let mut y = inner.y + 4;
    let compact = inner.height < 12;
    if !compact {
        let bio = user
            .bio
            .as_deref()
            .map(format::clean_text)
            .filter(|bio| !bio.trim().is_empty())
            .unwrap_or_else(|| "还没有写简介喵~".to_string());
        for line in format::wrap_text(&bio, inner.width as usize, 3) {
            if y >= inner.y + inner.height - 5 {
                break;
            }
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
        y += 1;
        let facts = [
            (icons::COGS, "公司喵~", user.company.clone()),
            (icons::GLOBE, "位置喵~", user.location.clone()),
            (icons::NETWORK, "博客喵~", user.blog.clone()),
            (icons::CLOCK, "加入喵~", Some(user.joined_label())),
        ];
        for (icon, label, value) in facts {
            if y >= inner.y + inner.height - 5 {
                break;
            }
            let Some(value) = value
                .map(|value| format::clean_text(&value))
                .filter(|value| !value.trim().is_empty())
            else {
                continue;
            };
            frame.render_widget(
                Paragraph::new(format::truncate(
                    &format!("{icon} {label}  {value}"),
                    inner.width as usize,
                ))
                .style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }

    let stars = app
        .profile_repos
        .iter()
        .map(|repo| repo.stargazers_count)
        .sum::<u64>();
    let stats_y = (inner.y + inner.height).saturating_sub(3);
    let stats = format!(
        "{} 仓库 {}   {} 星标 {}   {} Gist {}喵~",
        icons::REPO,
        user.public_repos,
        icons::STAR,
        format::human_count(stars),
        icons::CODE,
        user.public_gists
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, inner.width as usize))
            .style(Style::default().fg(theme.color("text"))),
        Rect::new(inner.x, stats_y, inner.width, 1),
    );
    let following_label = format!("{} 关注", icons::USER);
    let followers_label = format!("{} 粉丝", icons::EYE);
    let following_width = format::text_width(&format!(
        " {following_label} {} ",
        format::human_count(user.following)
    )) as u16;
    let followers_width = format::text_width(&format!(
        " {followers_label} {} ",
        format::human_count(user.followers)
    )) as u16;
    if stats_y + 1 < inner.y + inner.height {
        draw_stat_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, stats_y + 1, following_width, 1),
            icons::USER,
            "关注",
            user.following,
            NetworkTab::Following,
        );
        let followers_x = inner.x + following_width + 1;
        if followers_x + followers_width <= inner.x + inner.width {
            draw_stat_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(followers_x, stats_y + 1, followers_width, 1),
                icons::EYE,
                "粉丝",
                user.followers,
                NetworkTab::Followers,
            );
        }
    }
    let open = icons::label(icons::EXTERNAL, "打开 GitHub 主页喵~");
    let open_width = format::text_width(&open) as u16 + 4;
    if stats_y + 2 < inner.y + inner.height && open_width < inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, stats_y + 2, open_width, 1),
            &open,
            Action::OpenExternal(user.html_url.clone()),
            true,
        );
    }
}

fn draw_profile_repos(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.height < 4 || area.width < 20 {
        return;
    }
    let count = app.profile_repos.len();
    let visible = app.visible_indices().len();
    let loading = app.profile_repos_loading;
    let title = if loading && count == 0 {
        format!("{} 人家正在搬仓库喵~...", app.spinner())
    } else if loading {
        format!(
            "{} 公开仓库 {} 个 · {} 刷新中喵~",
            icons::REPO,
            count,
            app.spinner()
        )
    } else if app.list_filter_active() {
        format!(
            "{} 公开仓库 {} 个 · 筛出 {visible} 个喵~",
            icons::REPO,
            count
        )
    } else {
        format!("{} 公开仓库 {} 个喵~", icons::REPO, count)
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&title, area.width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x, area.y, area.width, 1),
    );
    draw_list_filter(
        frame,
        app,
        theme,
        Rect::new(area.x, area.y + 1, area.width, 1),
        hits,
    );
    draw_list_pagination(
        frame,
        app,
        theme,
        hits,
        Rect::new(area.x, area.y + 2, area.width, 1),
    );
    let list = Rect::new(
        area.x,
        area.y + 4,
        area.width,
        area.height.saturating_sub(4),
    );
    app.layout.list = list;
    draw_cards(frame, app, theme, list, hits, EmptyKind::Profile);
}

fn draw_account_profile(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let accent = if app.user.is_some() {
        theme.color("mauve")
    } else {
        theme.color("surface0")
    };
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 6 || inner.width < 12 {
        return;
    }
    let Some(user) = app.user.as_ref() else {
        draw_center_message(
            frame,
            theme,
            area,
            "还没有登录喵~",
            "先在终端跑一下 gh auth login，再来看看嘛喵~",
        );
        return;
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::USER),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "人家的小档案喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(user.display_name(), inner.width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format!("@{}", user.login)).style(Style::default().fg(theme.color("blue"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    let mut y = inner.y + 4;
    let bio = user
        .bio
        .as_deref()
        .map(format::clean_text)
        .filter(|bio| !bio.trim().is_empty())
        .unwrap_or_else(|| "还没有写简介喵~".to_string());
    for line in format::wrap_text(&bio, inner.width as usize, 3) {
        frame.render_widget(
            Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }

    let facts = [
        (icons::COGS, "公司喵~", user.company.clone()),
        (icons::GLOBE, "位置喵~", user.location.clone()),
        (icons::NETWORK, "博客喵~", user.blog.clone()),
        (icons::INFO, "邮箱喵~", user.email.clone()),
        (
            icons::COMMENT,
            "推特喵~",
            user.twitter_username
                .as_deref()
                .map(|name| format!("@{name}")),
        ),
        (
            icons::CODE,
            "公开 Gist喵~",
            Some(user.public_gists.to_string()),
        ),
        (icons::CLOCK, "加入喵~", Some(user.joined_label())),
        (
            icons::STAR,
            "计划喵~",
            user.plan
                .as_ref()
                .map(|plan| format!("{} · {} 个私有仓库喵~", plan.name, plan.private_repos)),
        ),
    ];
    y += 1;
    for (icon, label, value) in facts {
        if y >= inner.y + inner.height - 7 {
            break;
        }
        let value = value
            .map(|value| format::clean_text(&value))
            .filter(|value| !value.trim().is_empty());
        let Some(value) = value else {
            continue;
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!("{icon} {label}  {value}"),
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }

    let stats_y = inner.y + inner.height.saturating_sub(6);
    let (public, private, languages, stars) = app.repo_stats();
    let (starred, starred_languages, starred_stars) = app.starred_stats();
    let stats = format!(
        "{} 公开 {}   私有 {}   语言 {} 种   {} 星标 {}喵~",
        icons::REPO,
        public,
        private,
        languages,
        icons::STAR,
        format::human_count(stars)
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, inner.width as usize))
            .style(Style::default().fg(theme.color("text"))),
        Rect::new(inner.x, stats_y, inner.width, 1),
    );
    let follow_label = format!("{} 关注", icons::USER);
    let followers_label = format!("{} 粉丝", icons::EYE);
    let following_width = format::text_width(&format!(
        " {follow_label} {} ",
        format::human_count(user.following)
    )) as u16;
    let followers_width = format::text_width(&format!(
        " {followers_label} {} ",
        format::human_count(user.followers)
    )) as u16;
    if stats_y + 1 < inner.y + inner.height {
        draw_stat_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, stats_y + 1, following_width, 1),
            icons::USER,
            "关注",
            user.following,
            NetworkTab::Following,
        );
        let followers_x = inner.x + following_width + 1;
        if followers_x + followers_width <= inner.x + inner.width {
            draw_stat_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(followers_x, stats_y + 1, followers_width, 1),
                icons::EYE,
                "粉丝",
                user.followers,
                NetworkTab::Followers,
            );
        }
    }
    let extra = format!(
        "{} 收藏 {}   {} 星标 {}   {} 语言 {} 种   公开 Gist {}喵~",
        icons::STAR,
        starred,
        icons::STAR,
        format::human_count(starred_stars),
        icons::CODE,
        starred_languages,
        user.public_gists
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&extra, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, stats_y + 2, inner.width, 1),
    );

    let open = icons::label(icons::EXTERNAL, "打开主页喵~");
    let open_width = format::text_width(&open) as u16 + 4;
    if stats_y + 4 < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, stats_y + 4, open_width, 1),
            &open,
            Action::OpenExternal(user.html_url.clone()),
            true,
        );
    }
}

fn draw_account_quota(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 6 || inner.width < 12 {
        return;
    }
    frame.render_widget(
        Paragraph::new(icons::label(icons::NETWORK, "GitHub API 额度喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let source = if app.client.token_present() {
        "凭据来自 gh auth token，额度按当前账号算喵~"
    } else {
        "还没登录，看到的是匿名额度喵~"
    };
    frame.render_widget(
        Paragraph::new(format::truncate(source, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let Some(rate) = app.rate_limit.as_ref() else {
        let detail = if app.rate_loading {
            format!("{} 人家正在问 GitHub 喵~...", app.spinner())
        } else {
            "点一下刷新，人家才去问 GitHub 喵~".to_string()
        };
        draw_center_message(frame, theme, area, "额度还没拿来喵~", &detail);
        return;
    };

    let now = crate::cache::now_epoch();
    let mut y = inner.y + 3;
    for (label, info) in rate.items() {
        if y + 2 >= inner.y + inner.height {
            break;
        }
        let percent = if info.limit == 0 {
            0
        } else {
            (info.remaining as f64 / info.limit as f64 * 100.0).round() as u32
        };
        let color = if percent >= 50 {
            theme.color("green")
        } else if percent >= 20 {
            theme.color("yellow")
        } else {
            theme.color("red")
        };
        draw_metric_bar(
            frame,
            theme,
            Rect::new(inner.x, y, inner.width, 1),
            label,
            percent as f32 / 100.0,
            &format!("{} / {} · {}%", info.remaining, info.limit, percent),
            color,
            icons::NETWORK,
        );
        frame.render_widget(
            Paragraph::new(format!(
                "已用 {} · {}喵~",
                info.used,
                format::reset_label(info.reset, now)
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y + 1, inner.width, 1),
        );
        y += 3;
    }

    let note = format!("{} 额度接口不消耗额度，刷新随便点喵~", icons::INFO);
    if y < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(format::truncate(&note, inner.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1),
        );
    }
    let refresh = icons::label(icons::REFRESH, "刷新额度喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    if inner.y + inner.height >= 2 {
        let rect = Rect::new(
            inner.x + inner.width.saturating_sub(refresh_width),
            inner.y,
            refresh_width,
            1,
        );
        draw_button(
            frame,
            app,
            theme,
            hits,
            rect,
            &refresh,
            Action::RefreshRateLimit,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_filter_line(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    input: &TextInput,
    focused: bool,
    hovered: bool,
    action: Action,
    placeholder: &str,
) {
    if area.width < 10 || area.height == 0 {
        return;
    }
    let background = if focused || hovered {
        theme.color("surface1")
    } else {
        theme.color("surface0")
    };
    fill(frame, area, background);
    if focused {
        fill(frame, Rect::new(area.x, area.y, 1, 1), theme.color("blue"));
    }
    let icon = format!("{} ", icons::SEARCH);
    let icon_width = format::text_width(&icon) as u16;
    frame.render_widget(
        Paragraph::new(icon).style(Style::default().fg(if focused || hovered {
            theme.color("blue")
        } else {
            theme.color("subtext0")
        })),
        Rect::new(area.x + 2, area.y, icon_width, 1),
    );
    let input_width = area.width.saturating_sub(icon_width + 4);
    let (visible, cursor_column) = if input.is_empty() {
        (format::truncate(placeholder, input_width as usize), 0)
    } else {
        visible_input(input, focused, input_width)
    };
    let style = if input.is_empty() {
        Style::default().fg(theme.color("overlay0"))
    } else {
        Style::default().fg(theme.color("text"))
    };
    frame.render_widget(
        Paragraph::new(visible).style(style),
        Rect::new(area.x + 2 + icon_width, area.y, input_width, 1),
    );
    register(hits, area, action);
    if focused {
        let x = area
            .x
            .saturating_add(2 + icon_width + cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, area.y));
    }
}

fn draw_list_filter(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    draw_filter_line(
        frame,
        theme,
        area,
        hits,
        app.current_filter(),
        app.list_filter_focus,
        app.hover.as_ref() == Some(&Action::ListFilterFocus),
        Action::ListFilterFocus,
        "按 / 输入关键词筛选，Enter 离开喵~",
    );
}

fn draw_search_field(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let border_color = if app.search_focus {
        theme.color("blue")
    } else {
        theme.color("surface1")
    };
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(border_color)),
        area,
    );
    let button_label = match app.search_scope {
        SearchScope::Repositories => icons::label(icons::SEARCH, "找找喵~"),
        SearchScope::Users => icons::label(icons::USER, "找人喵~"),
    };
    let button_width =
        (format::text_width(&button_label) as u16 + 4).min(area.width.saturating_sub(4));
    let button_rect = Rect::new(
        area.x + area.width.saturating_sub(button_width + 1),
        area.y + 1,
        button_width,
        1,
    );
    let (icon, placeholder) = match app.search_scope {
        SearchScope::Repositories => (format!("{} ", icons::SEARCH), "搜仓库喵~，回车出发"),
        SearchScope::Users => (format!("{} ", icons::USER), "搜用户名喵~，回车出发"),
    };
    let icon_width = format::text_width(&icon) as u16;
    let icon_x = area.x + 2;
    let input_x = icon_x + icon_width;
    let input_width = button_rect.x.saturating_sub(input_x + 1).max(1);
    frame.render_widget(
        Paragraph::new(icon).style(Style::default().fg(if app.search_focus {
            theme.color("blue")
        } else {
            theme.color("overlay1")
        })),
        Rect::new(icon_x, area.y + 1, icon_width, 1),
    );
    let input_rect = Rect::new(input_x, area.y + 1, input_width, 1);
    let (visible, cursor_column) = if app.search_input.is_empty() {
        (format::truncate(placeholder, input_width as usize), 0_u16)
    } else {
        visible_input(&app.search_input, app.search_focus, input_width)
    };
    let text_style = if app.search_input.is_empty() {
        Style::default().fg(theme.color("overlay0"))
    } else {
        Style::default().fg(theme.color("text"))
    };
    frame.render_widget(Paragraph::new(visible).style(text_style), input_rect);
    let field_hit = Rect::new(area.x, area.y, area.width, area.height);
    register(hits, field_hit, Action::SearchFocus);
    draw_button(
        frame,
        app,
        theme,
        hits,
        button_rect,
        &button_label,
        Action::SubmitSearch,
        true,
    );
    if app.search_focus {
        let x = input_rect
            .x
            .saturating_add(cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, input_rect.y));
    }
}

fn draw_list_pagination(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    if area.height == 0 || area.width < 26 {
        return;
    }
    let prev = icons::label(icons::BACK, "上一页喵~");
    let next = icons::label(icons::EXTERNAL, "下一页喵~");
    let prev_width = format::text_width(&prev) as u16 + 4;
    let next_width = format::text_width(&next) as u16 + 4;
    let buttons_width = prev_width + next_width + 2;
    let label_width = area.width.saturating_sub(buttons_width + 1);
    frame.render_widget(
        Paragraph::new(format::truncate(&app.page_label(), label_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(area.x, area.y, label_width, 1),
    );
    let prev_rect = Rect::new(area.x + area.width - buttons_width, area.y, prev_width, 1);
    draw_button(
        frame,
        app,
        theme,
        hits,
        prev_rect,
        &prev,
        Action::PrevListPage,
        false,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(prev_rect.x + prev_width + 2, area.y, next_width, 1),
        &next,
        Action::NextListPage,
        true,
    );
}

fn draw_cards(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    empty: EmptyKind,
) {
    if area.height < CARD_HEIGHT {
        return;
    }
    let indices = app.visible_indices();
    let viewport = (area.height / CARD_STEP).max(1) as usize;
    app.viewport_cards = viewport;
    let selected = app.selected_index();

    if indices.is_empty() {
        app.list_offset = 0;
        draw_empty_state(frame, app, theme, area, hits, empty);
        return;
    }

    let page = (selected / viewport).min((indices.len() - 1) / viewport);
    app.list_offset = page * viewport;

    let hovered = app.hover.clone();
    for (row, (slot, index)) in indices
        .iter()
        .enumerate()
        .skip(app.list_offset)
        .take(viewport)
        .enumerate()
    {
        let card = Rect::new(
            area.x,
            area.y + row as u16 * CARD_STEP,
            area.width.saturating_sub(1),
            CARD_HEIGHT,
        );
        let action = Action::SelectVisible(slot);
        let is_selected = slot == selected;
        let is_hovered = hovered.as_ref() == Some(&action);
        let repo = app.raw_repo(*index);
        let owner_action = Action::OpenProfile(repo.owner_name().to_string());
        let owner_hovered = hovered.as_ref() == Some(&owner_action);
        register(hits, card, action);
        draw_repo_card(
            frame,
            theme,
            card,
            &repo,
            is_selected,
            is_hovered,
            owner_hovered,
            app.is_pinned(&repo),
            app.config.language_icons,
            hits,
        );
    }

    if indices.len() > viewport {
        let scroll_rect = Rect::new(
            area.x + area.width.saturating_sub(1),
            area.y,
            1,
            area.height,
        );
        let track = Style::default().fg(theme.color("surface0"));
        for y in 0..scroll_rect.height {
            frame.render_widget(
                Paragraph::new("|").style(track),
                Rect::new(scroll_rect.x, scroll_rect.y + y, 1, 1),
            );
        }
        let ratio = viewport as f32 / indices.len() as f32;
        let thumb_height = (area.height as f32 * ratio).max(1.0) as u16;
        let max_offset = indices.len().saturating_sub(viewport).max(1);
        let offset = (app.list_offset as f32 / max_offset as f32
            * (area.height.saturating_sub(thumb_height)) as f32) as u16;
        for y in 0..thumb_height {
            frame.render_widget(
                Paragraph::new("|").style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(scroll_rect.x, scroll_rect.y + offset + y, 1, 1),
            );
        }
    }
}

#[derive(Clone, Copy)]
enum EmptyKind {
    Repositories,
    Starred,
    Search,
    Trending,
    Profile,
}

fn draw_empty_state(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    kind: EmptyKind,
) {
    if matches!(kind, EmptyKind::Search) && app.search_submitted.is_none() {
        draw_search_history(frame, app, theme, area, hits);
        return;
    }
    let loading = match kind {
        EmptyKind::Repositories => app.repos_loading,
        EmptyKind::Starred => app.starred_loading,
        EmptyKind::Search => app.search_loading,
        EmptyKind::Trending => app.trending_loading,
        EmptyKind::Profile => app.profile_repos_loading,
    };
    let (title, detail) = if loading {
        ("人家正在搬数据喵~...", "第一次同步会慢一点点，等一等哦喵~")
    } else if !app.client.token_present()
        && !matches!(kind, EmptyKind::Trending | EmptyKind::Profile)
    {
        (
            "还没有登录 GitHub喵~",
            "在终端跑一下 gh auth login，再重新打开人家嘛喵~",
        )
    } else if matches!(kind, EmptyKind::Profile) && app.profile_error.is_some() {
        (
            "这个人的资料没取到喵~",
            app.profile_error.as_deref().unwrap_or("按 r 再试一次嘛喵~"),
        )
    } else if matches!(kind, EmptyKind::Starred)
        && app.star_folder_filter_active()
        && app.star_filter.value.trim().is_empty()
    {
        if app.star_folder_filter_unstarred_count() > 0 {
            (
                "这个收藏夹里只有未收藏的项目喵~",
                "按 m 打开收藏夹页看完整清单，点星星收藏后就会出现在这里喵~",
            )
        } else {
            (
                "这个收藏夹还空着喵~",
                "按 m 打开收藏夹，把喜欢的仓库放进来嘛喵~",
            )
        }
    } else if app.list_filter_active() {
        (
            "没有匹配的仓库喵~",
            "换个关键词，或者按 / 回到筛选框改一改喵~",
        )
    } else {
        match kind {
            EmptyKind::Repositories => (
                "这里还没有仓库呢喵~",
                "先去 GitHub 建一个，或者按 r 刷新看看嘛喵~",
            ),
            EmptyKind::Starred => (
                "还没有收藏任何仓库喵~",
                "去 GitHub 点一颗星星，这里就会热闹起来啦喵~",
            ),
            EmptyKind::Search => ("没有搜到仓库喵~", "换个关键词再试试嘛喵~"),
            EmptyKind::Trending => ("热门仓库还没到喵~", "按 r 刷新，或者稍等一下再看看嘛喵~"),
            EmptyKind::Profile => (
                "这个人还没有公开仓库喵~",
                "按 r 刷新，或者去 GitHub 上看看嘛喵~",
            ),
        }
    };
    let icon = match kind {
        EmptyKind::Repositories => icons::REPO,
        EmptyKind::Starred => icons::STAR,
        EmptyKind::Search => icons::SEARCH,
        EmptyKind::Trending => icons::FLAME,
        EmptyKind::Profile => icons::USER,
    };
    draw_center_message(frame, theme, area, &format!("{icon}  {title}"), detail);
}

fn draw_search_history(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if app.search_submitted.is_none() {
        let users = app.search_scope == SearchScope::Users;
        let loading = if users {
            app.search_user_loading
        } else {
            app.search_loading
        };
        let noun = if users { "用户" } else { "仓库" };
        let title = if loading {
            format!("{}  人家正在找{noun}喵~...", app.spinner())
        } else if users {
            format!("{}  还没有开始找用户呢喵~", icons::USER)
        } else {
            format!("{}  还没有开始搜索呢喵~", icons::SEARCH)
        };
        let detail = if loading {
            "搜索结果一会儿就回来啦喵~"
        } else if users {
            "输入用户名、昵称或简介，按回车人家就去找人啦喵~"
        } else {
            "在上面输入关键词，按回车人家就去找啦喵~"
        };
        let mut y = area.y + 1;
        frame.render_widget(
            Paragraph::new(format::truncate(
                &title,
                area.width.saturating_sub(2) as usize,
            ))
            .style(
                Style::default()
                    .fg(theme.color("subtext1"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(area.x + 1, y, area.width.saturating_sub(2), 1),
        );
        y += 1;
        frame.render_widget(
            Paragraph::new(format::truncate(
                detail,
                area.width.saturating_sub(2) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x + 1, y, area.width.saturating_sub(2), 1),
        );
        y += 2;
        if !app.config.search_history.is_empty() {
            let clear_label = icons::label(icons::TRASH, "清空历史喵~");
            let clear_width = format::text_width(&clear_label) as u16 + 4;
            let show_clear = area.width > clear_width + 22;
            let header_width = if show_clear {
                area.width.saturating_sub(clear_width + 3)
            } else {
                area.width.saturating_sub(2)
            };
            frame.render_widget(
                Paragraph::new(icons::label(icons::CLOCK, "最近找过喵~")).style(
                    Style::default()
                        .fg(theme.color("subtext0"))
                        .add_modifier(Modifier::BOLD),
                ),
                Rect::new(area.x + 1, y, header_width, 1),
            );
            if show_clear {
                draw_button(
                    frame,
                    app,
                    theme,
                    hits,
                    Rect::new(
                        area.x + area.width.saturating_sub(clear_width + 1),
                        y,
                        clear_width,
                        1,
                    ),
                    &clear_label,
                    Action::ClearSearchHistory,
                    false,
                );
            }
            y += 1;
            let history = app.config.search_history.clone();
            for query in history {
                if y >= area.y + area.height.saturating_sub(1) {
                    break;
                }
                let action = Action::SearchHistory(query.clone());
                let hovered = app.hover.as_ref() == Some(&action);
                let pill_width =
                    (format::text_width(&query) as u16 + 10).min(area.width.saturating_sub(2));
                let rect = Rect::new(area.x + 1, y, pill_width, 1);
                fill(
                    frame,
                    rect,
                    if hovered {
                        theme.color("surface1")
                    } else {
                        theme.color("surface0")
                    },
                );
                frame.render_widget(
                    Paragraph::new(format!("  {} {query}", icons::CLOCK)).style(
                        Style::default().fg(if hovered {
                            theme.color("text")
                        } else {
                            theme.color("subtext0")
                        }),
                    ),
                    rect,
                );
                register(hits, rect, action);
                y += 1;
            }
        }
        let tip_y = area.y + area.height.saturating_sub(1);
        if tip_y > y + 1 {
            let tip = if users {
                "Enter 搜索 · u 换范围 · / 结果内筛选 · Ctrl+U 清空输入 · x 清空历史喵~"
            } else {
                "Enter 搜索 · u 换范围 · / 结果内筛选 · l 换语言 · Ctrl+U 清空输入 · x 清空历史喵~"
            };
            frame.render_widget(
                Paragraph::new(format::truncate(tip, area.width.saturating_sub(2) as usize))
                    .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(area.x + 1, tip_y, area.width.saturating_sub(2), 1),
            );
        }
        return;
    }
    let (noun, icon) = if app.search_scope == SearchScope::Users {
        ("用户", icons::USER)
    } else {
        ("仓库", icons::SEARCH)
    };
    if app.search_loading || app.search_user_loading {
        draw_center_message(
            frame,
            theme,
            area,
            &format!("{} 人家正在找{noun}喵~...", app.spinner()),
            "搜索结果一会儿就回来啦喵~",
        );
        return;
    }
    if app.search_results.is_empty() && app.search_scope == SearchScope::Repositories {
        draw_center_message(
            frame,
            theme,
            area,
            &format!("{icon}  没有搜到{noun}喵~"),
            "换个关键词，或者去掉一些限定条件试试嘛喵~",
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_repo_card(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    repo: &Repo,
    selected: bool,
    hovered: bool,
    owner_hovered: bool,
    pinned: bool,
    language_icons: bool,
    hits: &mut Vec<HitBox>,
) {
    let bg = if selected || hovered {
        theme.color("surface0")
    } else {
        theme.color("mantle")
    };
    fill(frame, area, bg);
    if selected {
        fill(
            frame,
            Rect::new(area.x, area.y, 1, area.height),
            theme.color("blue"),
        );
    }
    if hovered && !selected {
        fill(
            frame,
            Rect::new(area.x, area.y, 1, area.height),
            theme.color("surface2"),
        );
    }
    let left = area.x + 2;
    let width = area.width.saturating_sub(4);
    let owner = repo.owner_name();
    let owner_style = if owner_hovered {
        Style::default()
            .fg(theme.color("blue"))
            .add_modifier(Modifier::UNDERLINED)
    } else {
        Style::default().fg(theme.color("overlay1"))
    };
    let mut title = vec![
        Span::styled(
            format!("{} ", icons::REPO),
            Style::default().fg(theme.color("blue")),
        ),
        Span::styled(owner.to_string(), owner_style),
        Span::styled("/", Style::default().fg(theme.color("overlay0"))),
        Span::styled(
            repo.name.clone(),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if repo.archived {
        title.push(Span::styled(
            format!("  {} 归档", icons::ARCHIVE),
            Style::default().fg(theme.color("peach")),
        ));
    }
    if pinned {
        title.push(Span::styled(
            format!("  {} 置顶", icons::PIN),
            Style::default().fg(theme.color("mauve")),
        ));
    }
    let (visibility_icon, visibility_text) = if repo.private {
        (icons::LOCK, "私有喵~")
    } else {
        (icons::GLOBE, "公开喵~")
    };
    let right = format!(
        "{} {}   {} {}",
        visibility_icon,
        visibility_text,
        icons::CLOCK,
        format::relative_time(repo.updated_at())
    );
    let right_width = format::text_width(&right) as u16 + 1;
    frame.render_widget(
        Paragraph::new(Line::from(title)),
        Rect::new(left, area.y, width.saturating_sub(right_width), 1),
    );
    let title_width = width.saturating_sub(right_width);
    register_owner_hit(hits, left, area.y, title_width, owner);
    frame.render_widget(
        Paragraph::new(format::truncate(&right, width as usize))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(left, area.y, width, 1),
    );

    let description =
        format::truncate(&format::clean_text(repo.description_text()), width as usize);
    frame.render_widget(
        Paragraph::new(description).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(left, area.y + 1, width, 1),
    );

    let mut meta = vec![
        Span::styled(
            language_text(repo.language_label(), language_icons),
            Style::default().fg(language_color(theme, repo.language_label())),
        ),
        Span::styled(
            format!("   {} ", icons::STAR),
            Style::default().fg(theme.color("overlay0")),
        ),
        Span::styled(
            format::human_count(repo.stargazers_count),
            Style::default().fg(theme.color("subtext1")),
        ),
        Span::styled(
            format!("   {} ", icons::FORK),
            Style::default().fg(theme.color("overlay0")),
        ),
        Span::styled(
            format::human_count(repo.forks_count),
            Style::default().fg(theme.color("subtext1")),
        ),
        Span::styled(
            format!("   {} ", icons::ISSUE),
            Style::default().fg(theme.color("overlay0")),
        ),
        Span::styled(
            format::human_count(repo.open_issues_count),
            Style::default().fg(theme.color("subtext1")),
        ),
    ];
    if repo.private {
        meta.push(Span::styled(
            format!("   {} 私有", icons::LOCK),
            Style::default().fg(theme.color("mauve")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(meta)),
        Rect::new(left, area.y + 2, width, 1),
    );

    if !repo.topics.is_empty() {
        let topics = repo
            .topics
            .iter()
            .take(5)
            .map(|topic| format!("#{}", format::clean_text(topic)))
            .collect::<Vec<_>>()
            .join("  ");
        frame.render_widget(
            Paragraph::new(format::truncate(&topics, width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(left, area.y + 3, width, 1),
        );
    }
}

fn repo_pill(theme: &Theme, text: String, color: Color) -> Span<'static> {
    Span::styled(
        format!(" {text} "),
        Style::default()
            .fg(color)
            .bg(theme.color("surface0"))
            .add_modifier(Modifier::BOLD),
    )
}

fn push_repo_pill(
    spans: &mut Vec<Span<'static>>,
    used: &mut u16,
    max: u16,
    span: Span<'static>,
    text_width: u16,
) {
    let width = text_width.saturating_add(2);
    let gap = if spans.is_empty() { 0 } else { 1 };
    if used.saturating_add(gap + width) > max {
        return;
    }
    if gap > 0 {
        spans.push(Span::raw(" "));
    }
    spans.push(span);
    *used = used.saturating_add(gap + width);
}

fn repo_title_line(
    theme: &Theme,
    repo: &Repo,
    owner_hovered: bool,
    max_width: u16,
) -> Line<'static> {
    let icon = format!("{} ", icons::REPO);
    let owner = repo.owner_name();
    let name = repo.name.as_str();
    let icon_width = format::text_width(&icon);
    let max_width = max_width as usize;
    let name_style = Style::default()
        .fg(theme.color("text"))
        .add_modifier(Modifier::BOLD);
    if max_width <= icon_width {
        return Line::from(Span::styled(
            format::truncate(&format!("{icon}{owner}/{name}"), max_width),
            name_style,
        ));
    }
    let owner_style = if owner_hovered {
        Style::default()
            .fg(theme.color("blue"))
            .add_modifier(Modifier::UNDERLINED)
    } else {
        Style::default().fg(theme.color("overlay1"))
    };
    let owner_display = format::truncate(owner, max_width - icon_width);
    let owner_width = format::text_width(&owner_display);
    let mut spans = vec![
        Span::styled(icon, name_style),
        Span::styled(owner_display, owner_style),
    ];
    let used = icon_width + owner_width;
    if used < max_width {
        spans.push(Span::styled(
            "/",
            Style::default().fg(theme.color("overlay0")),
        ));
        if used + 1 < max_width {
            spans.push(Span::styled(
                format::truncate(name, max_width - used - 1),
                name_style,
            ));
        }
    }
    Line::from(spans)
}

fn draw_repository_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let Some(selected) = app.selected_repo() else {
        draw_center_message(
            frame,
            theme,
            area,
            "挑一个仓库看看喵~",
            "点左边卡片，人家就把详情摆在这里喵~",
        );
        return;
    };
    let repo = app
        .detail
        .clone()
        .filter(|detail| detail.display_full_name() == selected.display_full_name())
        .unwrap_or(selected);
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 8 {
        return;
    }
    frame.render_widget(
        Paragraph::new(icons::label(icons::REPO, "仓库小档案喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let owner_hovered = app
        .hover
        .as_ref()
        .is_some_and(|action| action == &Action::OpenProfile(repo.owner_name().to_string()));
    frame.render_widget(
        Paragraph::new(repo_title_line(theme, &repo, owner_hovered, inner.width)),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    register_owner_hit(hits, inner.x, inner.y + 1, inner.width, repo.owner_name());
    let mut y = inner.y + 2;
    let description = format::wrap_text(
        &format::clean_text(repo.description_text()),
        inner.width as usize,
        3,
    );
    for line in description {
        frame.render_widget(
            Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    if y > inner.y + 5 {
        y = inner.y + 5;
    }

    let visibility_icon = if repo.private {
        icons::LOCK
    } else {
        icons::GLOBE
    };
    let badges = format!(
        "{visibility_icon} {}   {}   {} {}",
        repo.visibility(),
        language_with_icon(repo.language_label(), app.config.language_icons),
        icons::LICENSE,
        repo.license_label()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&badges, inner.width as usize))
            .style(Style::default().fg(theme.color("sapphire"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 2;
    if y + 3 < inner.y + inner.height {
        let stats = [
            (
                format!("{} 星标喵~", icons::STAR),
                format::human_count(repo.stargazers_count),
                format!("{} 复刻喵~", icons::FORK),
                format::human_count(repo.forks_count),
            ),
            (
                format!("{} 议题喵~", icons::ISSUE),
                format::human_count(repo.open_issues_count),
                format!("{} 关注喵~", icons::EYE),
                format::human_count(repo.watchers_count),
            ),
            (
                format!("{} 更新喵~", icons::CLOCK),
                format::relative_time(repo.updated_at()),
                format!("{} 分支喵~", icons::BRANCH),
                repo.default_branch.clone(),
            ),
        ];
        for (left_label, left_value, right_label, right_value) in stats {
            let line = Line::from(vec![
                Span::styled(
                    format!("{left_label} "),
                    Style::default().fg(theme.color("overlay0")),
                ),
                Span::styled(
                    format::truncate(&left_value, 10),
                    Style::default().fg(theme.color("text")),
                ),
                Span::styled(
                    format!("   {right_label} "),
                    Style::default().fg(theme.color("overlay0")),
                ),
                Span::styled(
                    format::truncate(&right_value, 12),
                    Style::default().fg(theme.color("text")),
                ),
            ]);
            frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
            y += 1;
        }
    }

    let buttons_y = y + 1;
    if buttons_y < inner.y + inner.height {
        let mut x = inner.x;
        let mut buttons = vec![
            (
                icons::label(icons::EXTERNAL, "去主页喵~"),
                Action::OpenCurrent,
                false,
            ),
            (
                icons::label(icons::COPY, "复制喵~"),
                Action::CopyClone,
                false,
            ),
            (icons::label(icons::TAG, "打开喵~"), Action::OpenPage, true),
        ];
        if app.is_own_repo(&repo) {
            buttons.push((
                icons::label(icons::COGS, "编辑喵~"),
                Action::OpenRepoEdit,
                false,
            ));
            buttons.push((
                icons::label(icons::TAG, "发布喵~"),
                Action::OpenPublishRelease,
                false,
            ));
        }
        for (label, action, primary) in buttons {
            let width = format::text_width(&label) as u16 + 4;
            if x + width > inner.x + inner.width {
                break;
            }
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(x, buttons_y, width, 1),
                &label,
                action,
                primary,
            );
            x += width + 1;
        }
    }

    let releases_y = buttons_y + 2;
    if releases_y >= inner.y + inner.height {
        return;
    }
    fill(
        frame,
        Rect::new(inner.x, releases_y, inner.width, 1),
        theme.color("surface0"),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::TAG, "发行版喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, releases_y + 1, inner.width, 1),
    );
    let loading_note = app
        .releases_loading
        .as_ref()
        .is_some_and(|name| name == &repo.display_full_name());
    if loading_note {
        frame.render_widget(
            Paragraph::new(format!("{} 人家正在取喵~...", app.spinner()))
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(inner.x, releases_y + 2, inner.width, 1),
        );
        return;
    }
    if app.releases.is_empty() {
        frame.render_widget(
            Paragraph::new("这个仓库还没有发行版呢喵~")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, releases_y + 2, inner.width, 1),
        );
        return;
    }
    let release_area = Rect::new(
        inner.x,
        releases_y + 2,
        inner.width,
        (inner.y + inner.height).saturating_sub(releases_y + 2),
    );
    let mut lines: Vec<Line> = Vec::new();
    for release in &app.releases {
        lines.push(Line::from(vec![
            Span::styled(
                release.tag_name.clone(),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  {}", format::relative_time(release.date())),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            format::truncate(
                &format::clean_text(release.title()),
                release_area.width as usize,
            ),
            Style::default().fg(theme.color("subtext0")),
        )));
        lines.push(Line::from(Span::styled(
            format!("资产 {} 个喵~", release.assets.len()),
            Style::default().fg(theme.color("overlay0")),
        )));
        lines.push(Line::default());
    }
    app.detail_scroll_max = lines.len().saturating_sub(release_area.height as usize) as u16;
    app.detail_scroll = app.detail_scroll.min(app.detail_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.detail_scroll, 0)),
        release_area,
    );
    if app.client.proxy().contains("v4.gh-proxy.org") {
        frame.render_widget(
            Paragraph::new("发行版资产走 v4 加速通道喵~")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(
                inner.x,
                inner.y + inner.height.saturating_sub(1),
                inner.width,
                1,
            ),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_page_title(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    inner: Rect,
    title: &str,
    subtitle: &str,
    refresh_label: &str,
    refresh_action: Action,
    hits: &mut Vec<HitBox>,
) {
    let title_area = Rect::new(inner.x, inner.y, inner.width.saturating_sub(12), 1);
    frame.render_widget(
        Paragraph::new(title).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        title_area,
    );
    frame.render_widget(
        Paragraph::new(format::truncate(subtitle, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let width = format::text_width(refresh_label) as u16 + 4;
    if inner.width > width + 4 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x + inner.width - width, inner.y, width, 1),
            refresh_label,
            refresh_action,
            false,
        );
    }
}

fn draw_sort_chips(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
    label: &str,
    chips: &[(&str, Action, bool)],
) {
    let label_width = format::text_width(label) as u16;
    frame.render_widget(
        Paragraph::new(label).style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x, area.y, label_width + 1, 1),
    );
    let mut x = area.x + label_width + 2;
    for (text, action, active) in chips {
        let width = format::text_width(text) as u16 + 3;
        if x + width > area.x + area.width {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let hovered = app.hover.as_ref() == Some(action);
        let bg = if *active {
            theme.color("surface1")
        } else if hovered {
            theme.color("surface0")
        } else {
            theme.color("base")
        };
        fill(frame, rect, bg);
        let style = if *active {
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        };
        frame.render_widget(
            Paragraph::new(format!(" {text}")).style(style),
            Rect::new(rect.x, rect.y, rect.width, 1),
        );
        register(hits, rect, action.clone());
        x += width + 1;
    }
}

#[allow(clippy::too_many_arguments)]
/// 仓库页的小卡片：圆角边框，标题压在边线上喵~
fn repo_panel(
    theme: &Theme,
    area: Rect,
    focused: bool,
    icon: &str,
    title: &str,
    note: &str,
) -> Block<'static> {
    let border = if focused {
        theme.color("blue")
    } else {
        theme.color("surface1")
    };
    let left = format!(" {icon} {title} ");
    let note_max = (area.width as usize).saturating_sub(format::text_width(&left) + 4);
    let note = format::truncate(note, note_max);
    let note_line = if note.is_empty() {
        Line::default()
    } else {
        Line::from(Span::styled(
            format!(" {note} "),
            Style::default().fg(theme.color("overlay0")),
        ))
        .right_aligned()
    };
    Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .title(Line::from(vec![
            Span::styled(
                format!(" {icon} "),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                title.to_string(),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
        ]))
        .title_top(note_line)
}

fn draw_repo_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let Some(base_repo) = app.page_repo.clone() else {
        draw_center_message(
            frame,
            theme,
            area,
            "仓库不见啦喵~",
            "按 Esc 回列表再选一次嘛喵~",
        );
        return;
    };
    let repo = app
        .detail
        .clone()
        .filter(|detail| detail.display_full_name() == base_repo.display_full_name())
        .unwrap_or(base_repo);
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 13 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下仓库页喵~",
        );
        return;
    }
    app.layout.page_tree = Rect::default();
    app.layout.page_releases = Rect::default();
    app.layout.page_readme = Rect::default();

    if app.releases_fullscreen {
        app.layout.page_releases = inner;
        draw_releases_fullscreen(frame, app, theme, &repo, inner, hits);
        return;
    }

    if app.tree_fullscreen {
        app.layout.page_tree = inner;
        draw_file_tree_panel(frame, app, theme, &repo, inner, hits);
        return;
    }

    if app.readme_fullscreen {
        app.layout.page_readme = inner;
        draw_readme_panel(frame, app, theme, inner, hits);
        return;
    }

    // 路牌行：返回、当前位置和操作入口喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let crumb = format!(
        "{} / {} / {}",
        app.return_page.title(),
        repo.owner_name(),
        repo.name
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &crumb,
            inner.width.saturating_sub(back_width + 14) as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x + back_width + 2,
            inner.y,
            inner.width.saturating_sub(back_width + 14),
            1,
        ),
    );
    let refresh_label = icons::label(icons::REFRESH, "刷新一下喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    if app.is_own_repo(&repo) {
        let edit_label = icons::label(icons::COGS, "编辑仓库喵~");
        let edit_width = format::text_width(&edit_label) as u16 + 4;
        let edit_x = refresh_x.saturating_sub(edit_width + 1);
        if edit_x > inner.x + back_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(edit_x, inner.y, edit_width, 1),
                &edit_label,
                Action::OpenRepoEdit,
                true,
            );
        }
    }

    // 仓库名片：圆角卡片，标题行铺一条深浅带分隔层级喵~
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 7);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        hero,
    );
    let hx = hero.x + 3;
    let hw = hero.width.saturating_sub(5);
    let hy = hero.y + 1;

    let starred = app.is_current_starred();
    let star_label = if app.star_loading.is_some() {
        format!("{} 处理中喵~", icons::STAR)
    } else if starred {
        format!("{} 已收藏喵~", icons::STAR)
    } else {
        format!("{} 收藏喵~", icons::STAR_EMPTY)
    };
    let star_width = format::text_width(&star_label) as u16 + 4;
    let star_x = hero.x + hero.width.saturating_sub(star_width + 2);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(star_x, hy, star_width, 1),
        &star_label,
        Action::ToggleStar,
        !starred,
    );
    let copy_label = icons::label(icons::COPY, "链接喵~");
    let copy_width = format::text_width(&copy_label) as u16 + 4;
    let copy_x = star_x.saturating_sub(copy_width + 1);
    if copy_x > hx + 12 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(copy_x, hy, copy_width, 1),
            &copy_label,
            Action::CopyRepoUrl,
            false,
        );
    }
    let title_width = copy_x.saturating_sub(hx + 1).max(8);
    let owner_hovered = app
        .hover
        .as_ref()
        .is_some_and(|action| action == &Action::OpenProfile(repo.owner_name().to_string()));
    let title = repo_title_line(theme, &repo, owner_hovered, title_width);
    let title_used = title.width() as u16;
    frame.render_widget(Paragraph::new(title), Rect::new(hx, hy, title_width, 1));
    register_owner_hit(hits, hx, hy, title_used, repo.owner_name());
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format::clean_text(repo.description_text()),
            hw as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hx, hy + 1, hw, 1),
    );

    let visibility_icon = if repo.private {
        icons::LOCK
    } else {
        icons::GLOBE
    };
    let mut facts: Vec<Span<'static>> = Vec::new();
    let mut facts_used = 0u16;
    let topics_button = if repo.topics.is_empty() {
        None
    } else {
        let label = icons::label(
            icons::SPARKLE,
            &format!("全部话题 {}喵~", repo.topics.len()),
        );
        let width = format::text_width(&label) as u16 + 4;
        Some((label, width))
    };
    let facts_max = topics_button
        .as_ref()
        .map(|(_, width)| hw.saturating_sub(width + 1))
        .unwrap_or(hw);
    let add_pill = |spans: &mut Vec<Span<'static>>, used: &mut u16, text: String, color: Color| {
        let text_width = format::text_width(&text) as u16;
        push_repo_pill(
            spans,
            used,
            facts_max,
            repo_pill(theme, text, color),
            text_width,
        );
    };
    add_pill(
        &mut facts,
        &mut facts_used,
        icons::label(visibility_icon, repo.visibility()),
        if repo.private {
            theme.color("peach")
        } else {
            theme.color("sapphire")
        },
    );
    let branch = app.branch_for(&repo);
    add_pill(
        &mut facts,
        &mut facts_used,
        icons::label(icons::BRANCH, &format::truncate(&branch, 18)),
        theme.color("blue"),
    );
    add_pill(
        &mut facts,
        &mut facts_used,
        language_with_icon(repo.language_label(), app.config.language_icons),
        language_color(theme, repo.language_label()),
    );
    add_pill(
        &mut facts,
        &mut facts_used,
        icons::label(icons::LICENSE, &repo.license_label()),
        theme.color("overlay1"),
    );
    add_pill(
        &mut facts,
        &mut facts_used,
        icons::label(
            icons::DATABASE,
            &format::format_size(repo.size.saturating_mul(1024)),
        ),
        theme.color("overlay1"),
    );
    if repo.archived {
        add_pill(
            &mut facts,
            &mut facts_used,
            icons::label(icons::ARCHIVE, "归档"),
            theme.color("peach"),
        );
    }
    if repo.fork {
        add_pill(
            &mut facts,
            &mut facts_used,
            icons::label(icons::FORK, "Fork"),
            theme.color("mauve"),
        );
    }
    if repo.is_template {
        add_pill(
            &mut facts,
            &mut facts_used,
            icons::label(icons::REPO, "模板"),
            theme.color("teal"),
        );
    }
    for topic in repo.topics.iter().take(3) {
        let label = format!("#{}", format::clean_text(topic));
        add_pill(
            &mut facts,
            &mut facts_used,
            label.clone(),
            language_color(theme, &label),
        );
    }
    frame.render_widget(
        Paragraph::new(Line::from(facts)),
        Rect::new(hx, hy + 2, hw, 1),
    );
    if let Some((label, width)) = topics_button
        && hw > width + 8
    {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(
                hero.x + hero.width.saturating_sub(width + 2),
                hy + 2,
                width,
                1,
            ),
            &label,
            Action::OpenTopics,
            false,
        );
    }

    let mut stat_spans: Vec<Span<'static>> = Vec::new();
    let stats = [
        (
            icons::STAR,
            format::human_count(repo.stargazers_count),
            theme.color("yellow"),
        ),
        (
            icons::FORK,
            format::human_count(repo.forks_count),
            theme.color("mauve"),
        ),
        (
            icons::EYE,
            format::human_count(repo.watchers_count),
            theme.color("sapphire"),
        ),
        (
            icons::ISSUE,
            format::human_count(repo.open_issues_count),
            theme.color("peach"),
        ),
        (
            icons::CLOCK,
            format::relative_time(repo.updated_at()),
            theme.color("blue"),
        ),
    ];
    for (index, (icon, value, color)) in stats.into_iter().enumerate() {
        if index > 0 {
            stat_spans.push(Span::styled(
                "   ",
                Style::default().fg(theme.color("surface2")),
            ));
        }
        stat_spans.push(Span::styled(
            format!("{icon} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
        stat_spans.push(Span::styled(
            value,
            Style::default().fg(theme.color("text")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(stat_spans)),
        Rect::new(hx, hy + 3, hw, 1),
    );

    // 最底下一行放时间线，颜色收一点，别抢数字的视线喵~
    let pushed = repo
        .pushed_at
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(format::relative_time)
        .unwrap_or_else(|| "未知".to_string());
    let created = if repo.created_at.trim().is_empty() {
        "未知".to_string()
    } else {
        format::relative_time(&repo.created_at)
    };
    let mut meta_spans: Vec<Span<'static>> = vec![
        Span::styled(
            format!("{} 推送 ", icons::COMMIT),
            Style::default().fg(theme.color("overlay0")),
        ),
        Span::styled(pushed, Style::default().fg(theme.color("subtext0"))),
        Span::styled("  ·  ", Style::default().fg(theme.color("surface2"))),
        Span::styled(
            format!("{} 创建 ", icons::CLOCK),
            Style::default().fg(theme.color("overlay0")),
        ),
        Span::styled(created, Style::default().fg(theme.color("subtext0"))),
    ];
    if let Some(homepage) = repo
        .homepage
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        meta_spans.push(Span::styled(
            "  ·  ",
            Style::default().fg(theme.color("surface2")),
        ));
        meta_spans.push(Span::styled(
            format!("{} ", icons::HOME),
            Style::default().fg(theme.color("overlay0")),
        ));
        meta_spans.push(Span::styled(
            format::truncate(homepage, 40),
            Style::default().fg(theme.color("overlay1")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(meta_spans)),
        Rect::new(hx, hy + 4, hw, 1),
    );

    // 操作条：放不下就左右翻页喵~
    let actions_y = inner.y + 8;
    let action_row = Rect::new(inner.x, actions_y, inner.width, 1);
    frame.render_widget(Clear, action_row);
    fill(frame, action_row, theme.color("base"));
    let mut buttons = vec![
        (
            icons::label(icons::TERMINAL, "克隆喵~"),
            Action::CloneRepo,
            true,
        ),
        (
            icons::label(icons::COPY, "复制克隆喵~"),
            Action::CopyClone,
            false,
        ),
        (
            icons::label(icons::BRANCH, "分支喵~"),
            Action::OpenBranches,
            false,
        ),
        (
            icons::label(icons::COMMIT, "提交喵~"),
            Action::OpenCommits,
            false,
        ),
        (
            icons::label(icons::ISSUE, "议题喵~"),
            Action::OpenIssues,
            false,
        ),
        (
            icons::label(icons::PULL, "合并请求喵~"),
            Action::OpenPullRequests,
            false,
        ),
        (icons::label(icons::TAG, "标签喵~"), Action::OpenTags, false),
        (
            icons::label(icons::FORK, "Fork 们喵~"),
            Action::OpenForks,
            false,
        ),
        (
            icons::label(icons::CODE, "总统计喵~"),
            Action::OpenRepoStats,
            false,
        ),
        (
            icons::label(icons::COGS, "工作流喵~"),
            Action::OpenActions,
            false,
        ),
        (
            icons::label(icons::EXTERNAL, "去主页喵~"),
            Action::OpenCurrent,
            false,
        ),
        (
            icons::label(icons::DOWNLOAD, "下载源码喵~"),
            Action::DownloadSource,
            false,
        ),
        (
            icons::label(icons::FOLDER_OPEN, "本地克隆喵~"),
            Action::CloneLocalRepo,
            false,
        ),
    ];
    let own_repo = app.is_own_repo(&repo);
    // 星标者名单只对自己的仓库显示喵~
    if own_repo {
        buttons.insert(
            8,
            (
                icons::label(icons::STAR, "星标者喵~"),
                Action::OpenStargazers,
                false,
            ),
        );
    }
    if !own_repo {
        buttons.push((
            icons::label(icons::FORK, "Fork 喵~"),
            Action::ForkRepo,
            false,
        ));
    } else {
        buttons.push((
            icons::label(icons::TRASH, "删除喵~"),
            Action::DeleteRepo,
            false,
        ));
    }
    let widths: Vec<u16> = buttons
        .iter()
        .map(|(label, ..)| format::text_width(label) as u16 + 4)
        .collect();
    let total = widths
        .iter()
        .fold(0u16, |sum, width| sum.saturating_add(*width))
        .saturating_add((buttons.len() as u16).saturating_sub(1));
    let overflow = total > inner.width;
    let offset = if overflow {
        app.repo_actions_offset.min(buttons.len().saturating_sub(1))
    } else {
        0
    };
    app.repo_actions_offset = offset;
    let arrow_width = 3u16;
    let left_arrow = overflow && offset > 0;
    let right = inner.x + inner.width;
    let start = inner.x + if left_arrow { arrow_width + 1 } else { 0 };
    let mut end = right;
    let mut fit = 0usize;
    let mut used = 0u16;
    for width in widths.iter().skip(offset) {
        let gap = if fit == 0 { 0 } else { 1 };
        if start + used + gap + width > end {
            break;
        }
        used += gap + width;
        fit += 1;
    }
    let right_arrow = fit < widths.len() - offset;
    if right_arrow {
        end = right.saturating_sub(arrow_width + 1);
        fit = 0;
        used = 0;
        for width in widths.iter().skip(offset) {
            let gap = if fit == 0 { 0 } else { 1 };
            if start + used + gap + width > end {
                break;
            }
            used += gap + width;
            fit += 1;
        }
    }
    let fit = fit.max(1).min(widths.len() - offset);
    if left_arrow {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, actions_y, arrow_width, 1),
            "<",
            Action::RepoActionsLeft,
            false,
        );
    }
    if right_arrow {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(end + 1, actions_y, arrow_width, 1),
            ">",
            Action::RepoActionsRight,
            false,
        );
    }
    let mut action_x = start;
    // 按钮不够填满一行时，把空隙均摄到按钮之间，末尾就不会莫名其妙空一截喵~
    let slack = if right_arrow {
        0
    } else {
        let raw = end.saturating_sub(start).saturating_sub(used);
        raw.min(fit.saturating_sub(1) as u16 * 3)
    };
    let slots = fit.saturating_sub(1) as u16;
    for slot in 0..fit {
        if slot > 0 {
            let extra = slack.checked_div(slots).unwrap_or(0);
            let rem = slack.checked_rem(slots).unwrap_or(0);
            action_x += 1 + extra + u16::from((slot as u16 - 1) < rem);
        }
        let (label, action, primary) = &buttons[offset + slot];
        let rect = Rect::new(action_x, actions_y, widths[offset + slot], 1);
        draw_button(
            frame,
            app,
            theme,
            hits,
            rect,
            label,
            action.clone(),
            *primary,
        );
        action_x += widths[offset + slot];
    }

    // 内容区：两张圆角小卡片，需要时再加一张 README 喵~
    let content = Rect::new(
        inner.x,
        inner.y + 9,
        inner.width,
        inner.height.saturating_sub(9),
    );
    if content.height < 4 {
        return;
    }
    let show_readme = app.config.show_readme && content.height >= 10;
    let (main_area, readme_area) = if show_readme {
        let available = content.height - 1;
        let main_height = (available * 58 / 100)
            .max(4)
            .min(available.saturating_sub(4));
        (
            Rect::new(content.x, content.y, content.width, main_height),
            Rect::new(
                content.x,
                content.y + main_height + 1,
                content.width,
                available.saturating_sub(main_height),
            ),
        )
    } else {
        (content, Rect::default())
    };
    let gap = 1u16;
    let left_width = if main_area.width > 20 {
        main_area.width.saturating_sub(gap) * 55 / 100
    } else {
        main_area.width
    };
    let tree_rect = Rect::new(main_area.x, main_area.y, left_width, main_area.height);
    let releases_rect = Rect::new(
        main_area.x + left_width + gap,
        main_area.y,
        main_area.width.saturating_sub(left_width + gap),
        main_area.height,
    );
    app.layout.page_tree = tree_rect;
    app.layout.page_releases = releases_rect;
    app.layout.page_readme = readme_area;
    draw_file_tree_panel(frame, app, theme, &repo, tree_rect, hits);
    draw_releases_panel(frame, app, theme, &repo, releases_rect, hits);
    if show_readme {
        draw_readme_panel(frame, app, theme, readme_area, hits);
    } else {
        app.readme_scroll = 0;
        app.readme_scroll_max = 0;
    }
}

fn workflow_status_icon(status: &str, conclusion: Option<&str>) -> (&'static str, &'static str) {
    match conclusion {
        Some("success") => (icons::CHECK, "green"),
        Some("failure" | "timed_out" | "cancelled" | "startup_failure" | "action_required") => {
            (icons::WARNING, "red")
        }
        Some("skipped" | "neutral" | "stale") => (icons::INFO, "overlay0"),
        _ => match status {
            "in_progress" => (icons::CLOCK, "peach"),
            "queued" | "waiting" | "requested" | "pending" => (icons::CLOCK, "overlay0"),
            _ => (icons::INFO, "blue"),
        },
    }
}

fn release_tag_pill(theme: &Theme, tag: &str, accent: Color) -> Span<'static> {
    Span::styled(
        format!(" {tag} "),
        Style::default()
            .bg(accent)
            .fg(theme.on_accent())
            .add_modifier(Modifier::BOLD),
    )
}

fn release_badge(icon: &str, text: &str, color: Color) -> Span<'static> {
    Span::styled(
        format!("  {icon} {text}"),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )
}

fn release_asset_kind(asset: &ReleaseAsset) -> String {
    let name = asset.name.to_ascii_lowercase();
    for (suffix, label) in [
        (".tar.gz", "TAR.GZ"),
        (".tgz", "TGZ"),
        (".tar.xz", "TAR.XZ"),
        (".zip", "ZIP"),
        (".7z", "7Z"),
        (".deb", "DEB"),
        (".rpm", "RPM"),
        (".dmg", "DMG"),
        (".msi", "MSI"),
        (".exe", "EXE"),
        (".apk", "APK"),
    ] {
        if name.ends_with(suffix) {
            return label.to_string();
        }
    }
    let kind = asset.content_type.trim_start_matches("application/");
    if kind.trim().is_empty() {
        "文件".to_string()
    } else {
        kind.to_string()
    }
}

fn draw_tags_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下标签页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和发行版详情同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title = format!("{} 标签喵~  {}", icons::TAG, app.tag_repo_label());
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：标签数、选中标签、统计和小抄喵~ ───────
    let accent = theme.color("peach");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 5);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let total = app.tags.len();
    let pill_text = format!("{} {total} 个标签", icons::TAG);
    let pill_width = format::text_width(&pill_text) + 2;
    let badge_budget = (hero_width as usize).saturating_sub(pill_width + 8).max(6);
    let mut heading = vec![Span::styled(
        format!(" {pill_text} "),
        Style::default()
            .bg(accent)
            .fg(theme.on_accent())
            .add_modifier(Modifier::BOLD),
    )];
    if let Some(tag) = app.selected_tag() {
        heading.push(Span::raw("  "));
        heading.push(release_badge(
            icons::TAG,
            &format::truncate(&format::clean_text(&tag.name), badge_budget),
            theme.color("peach"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let mut stats = format!("{total} 个标签");
    stats.push_str("  ·  轻量 tag 直接指向提交  ·  源码包可下载");
    if let Some(fetched) = app.tags_fetched_at {
        stats.push_str(&format!(
            "  ·  同步于 {}",
            format::relative_epoch(fetched, crate::cache::now_epoch())
        ));
    }
    if app.tags_loading.is_some() {
        stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑标签  ·  Enter 打开树  ·  y 复制名  ·  z zip  ·  Z tar.gz 喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
    );

    // ── 左右圆角面板：标签列表 + 标签详情喵~ ─────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let detail_width = if content.width >= 94 {
        (content.width * 2 / 5).max(34)
    } else {
        0
    };
    let gap = if detail_width > 0 { 2 } else { 0 };
    let list_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(detail_width + gap),
        content.height,
    );
    app.layout.list = list_rect;
    draw_tag_list(frame, app, theme, list_rect, hits);
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_rect.width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_tag_detail(frame, app, theme, detail_rect, hits);
    }
}

fn draw_tag_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::TAG),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                "标签列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 个喵~ ", app.tags.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if app.tags.is_empty() {
        let (title, detail) = if app.tags_loading.is_some() {
            ("人家正在翻标签喵~...", "第一次同步要等一小会儿哦喵~")
        } else {
            (
                "这个仓库还没有标签喵~",
                "按 r 刷新看看，或者去 GitHub 建一个嘛喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }
    let rows = body.height.max(1) as usize;
    let selected = app.tag_selected.min(app.tags.len() - 1);
    let start = selected.saturating_sub(rows.saturating_sub(1));
    let end = (start + rows).min(app.tags.len());
    for (offset, index) in (start..end).enumerate() {
        let tag = &app.tags[index];
        let y = body.y + offset as u16;
        let item = Rect::new(body.x, y, body.width, 1);
        let hovered = app.hover.as_ref() == Some(&Action::SelectTag(index));
        let is_selected = index == selected;
        if is_selected || hovered {
            fill(
                frame,
                item,
                if is_selected || hovered {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
            fill(
                frame,
                Rect::new(item.x, item.y, 1, 1),
                theme.color("peach"),
            );
        }
        let sha = tag.short_sha();
        let right = format!("{sha} ");
        let right_width = format::text_width(&right) as u16;
        let shown = format::truncate(
            &format::clean_text(&tag.name),
            item.width.saturating_sub(right_width + 5) as usize,
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::TAG),
                    Style::default().fg(theme.color("peach")),
                ),
                Span::styled(
                    shown,
                    if is_selected {
                        Style::default()
                            .fg(theme.color("text"))
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme.color("subtext1"))
                    },
                ),
            ])),
            Rect::new(
                item.x + 2,
                y,
                item.width.saturating_sub(right_width + 3),
                1,
            ),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(item.x, y, item.width.saturating_sub(1), 1),
        );
        register(hits, item, Action::SelectTag(index));
    }
}

fn draw_tag_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "标签详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let Some(tag) = app.selected_tag() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一个标签看看喵~",
            "点左边列表，人家就把标签信息摆在这里喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::TAG),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                format::truncate(&format::clean_text(&tag.name), inner.width as usize - 2),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} commit {}  ·  源码包可直接下载喵~",
                icons::COMMIT,
                tag.short_sha()
            ),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let mut button_x = inner.x;
    let mut y = inner.y + 3;
    let buttons = [
        (
            icons::label(icons::EXTERNAL, "打开树喵~"),
            Action::OpenTagPage,
            true,
        ),
        (
            icons::label(icons::COPY, "复制名喵~"),
            Action::CopyTagName,
            false,
        ),
        (
            icons::label(icons::DOWNLOAD, "zip 喵~"),
            Action::DownloadTagZip,
            false,
        ),
        (
            icons::label(icons::DOWNLOAD, "tar.gz 喵~"),
            Action::DownloadTagTarball,
            false,
        ),
    ];
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if button_x + width > inner.x + inner.width {
            button_x = inner.x;
            y += 1;
            if y >= inner.y + inner.height {
                break;
            }
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, y, width, 1),
            &label,
            action,
            primary,
        );
        button_x += width + 1;
    }
    if y + 2 < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "Enter/o 打开 · y 复制标签名 · z zip · Z tar.gz · u 复制 SSH喵~",
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y + 2, inner.width, 1),
        );
    }
}

fn draw_cancel_overlay(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let Some(run) = app.cancel_run.as_ref() else {
        return;
    };
    let width = area.width.saturating_sub(12).min(64);
    let height = 9.min(area.height.saturating_sub(4));
    if width < 40 || height < 7 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("red"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::WARNING, "取消这次运行喵~")).style(
            Style::default()
                .fg(theme.color("red"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format!(
            "#{} · {}",
            run.run_number,
            format::clean_text(run.title())
        ))
        .style(Style::default().fg(theme.color("text"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("正在跑的任务会被停下，这个操作不能撤销喵~")
            .style(Style::default().fg(theme.color("peach"))),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let confirm = if app.cancel_loading {
        format!("{} 取消中喵~", icons::REFRESH)
    } else {
        icons::label(icons::X_CIRCLE, "确认取消喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 6;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(confirm_width),
            buttons_y,
            confirm_width,
            1,
        ),
        &confirm,
        Action::ConfirmCancelRun,
        true,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, 12, 1),
        &icons::label(icons::BACK, "返回喵~"),
        Action::CloseOverlay,
        false,
    );
}

fn draw_release_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let Some(base_repo) = app.page_repo.clone() else {
        draw_center_message(
            frame,
            theme,
            area,
            "仓库不见啦喵~",
            "按 Esc 回列表再选一次嘛喵~",
        );
        return;
    };
    let Some(release) = app.selected_release() else {
        draw_center_message(
            frame,
            theme,
            area,
            "发行版不见啦喵~",
            "按 Esc 回仓库页刷新一下嘛喵~",
        );
        return;
    };
    let repo = app
        .detail
        .clone()
        .filter(|detail| detail.display_full_name() == base_repo.display_full_name())
        .unwrap_or(base_repo);
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下发行版页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和别的小页面保持一致喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title = format!("{} 发行版喵~  {}", icons::TAG, repo.display_full_name());
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    let own = app.is_own_repo(&repo);
    let accent = if release.prerelease {
        theme.color("mauve")
    } else if release.draft {
        theme.color("red")
    } else {
        theme.color("blue")
    };
    let total_downloads: u64 = release
        .assets
        .iter()
        .map(|asset| asset.download_count)
        .sum();

    // 发行版名片：圆角卡片 + 左侧亮色小竖条，标签和标题排排坐喵~
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let tag_max = (hero_width / 4).max(6) as usize;
    let tag_text = format::truncate(&release.tag_name, tag_max);
    let tag_width = format::text_width(&tag_text) as u16 + 3;
    let mut heading = vec![
        release_tag_pill(theme, &tag_text, accent),
        Span::styled("  ", Style::default()),
        Span::styled(
            format::truncate(
                &format::clean_text(release.title()),
                hero_width.saturating_sub(tag_width + 22) as usize,
            ),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];
    if app.release_selected == 0 {
        heading.push(release_badge(icons::SPARKLE, "最新", theme.color("green")));
    }
    if release.prerelease {
        heading.push(release_badge(icons::CLOCK, "预发布", theme.color("peach")));
    }
    if release.draft {
        heading.push(release_badge(icons::WARNING, "草稿", theme.color("red")));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let stats = format!(
        "{} {}  ·  {} {} 个附件  ·  {} {} 次下载",
        icons::CLOCK,
        format::relative_time(release.date()),
        icons::ARCHIVE,
        release.assets.len(),
        icons::DOWNLOAD,
        format::human_count(total_downloads)
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    let mut button_x = hero_x;
    let open_label = icons::label(icons::EXTERNAL, "去 GitHub喵~");
    let open_width = format::text_width(&open_label) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(button_x, hero.y + 3, open_width, 1),
        &open_label,
        Action::OpenReleasePage(app.release_selected),
        false,
    );
    button_x += open_width + 1;
    let source_label = icons::label(icons::DOWNLOAD, "下载源码喵~");
    let source_width = format::text_width(&source_label) as u16 + 4;
    if button_x + source_width <= hero_x + hero_width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, hero.y + 3, source_width, 1),
            &source_label,
            Action::DownloadSource,
            false,
        );
        button_x += source_width + 1;
    }
    if own {
        let edit_label = icons::label(icons::SAVE, "编辑发行版喵~");
        let edit_width = format::text_width(&edit_label) as u16 + 4;
        if button_x + edit_width <= hero_x + hero_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_x, hero.y + 3, edit_width, 1),
                &edit_label,
                Action::EditRelease,
                true,
            );
        }
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} Enter 下载选中附件  ·  / 搜附件  ·  y 复制链接{}",
                icons::INFO,
                if own {
                    "  ·  e 编辑  ·  D 删附件"
                } else {
                    ""
                }
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let left_width = if content.width >= 90 {
        content.width * 3 / 5
    } else {
        content.width * 11 / 20
    };
    let left = Rect::new(content.x, content.y, left_width, content.height);
    let right = Rect::new(
        content.x + left_width + 2,
        content.y,
        content.width.saturating_sub(left_width + 2),
        content.height,
    );

    // 发行说明：圆角面板，底部留一行小抄喵~
    app.layout.detail = left;
    let notes_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::BOOK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "发行说明喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(notes_block.clone(), left);
    let notes_inner = notes_block.inner(left);
    let body_rect = Rect::new(
        notes_inner.x + 1,
        notes_inner.y,
        notes_inner.width.saturating_sub(2),
        notes_inner.height.saturating_sub(1),
    );
    let body_text = release
        .body
        .as_deref()
        .map(str::trim)
        .filter(|body| !body.is_empty())
        .unwrap_or("这个发行版没有写说明喵~");
    let lines = markdown_lines(body_text, body_rect.width as usize, theme);
    app.release_scroll_max = lines.len().saturating_sub(body_rect.height as usize) as u16;
    app.release_scroll = app.release_scroll.min(app.release_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.release_scroll, 0)),
        body_rect,
    );
    if notes_inner.height > 0 {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "j/k 滚动说明  ·  PgUp/PgDn 翻页喵~",
                notes_inner.width as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(
                notes_inner.x,
                notes_inner.y + notes_inner.height.saturating_sub(1),
                notes_inner.width,
                1,
            ),
        );
    }

    if right.width < 12 {
        return;
    }
    let asset_indices = app.release_asset_indices();
    let has_asset = !asset_indices.is_empty();
    let assets_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::DOWNLOAD),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                "附带文件喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    " {} 个 · {} 次下载 ",
                    release.assets.len(),
                    format::human_count(total_downloads)
                ),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(assets_block.clone(), right);
    let asset_inner = assets_block.inner(right);
    let filter_rect = Rect::new(
        asset_inner.x + 1,
        asset_inner.y,
        asset_inner.width.saturating_sub(2),
        1,
    );
    draw_filter_line(
        frame,
        theme,
        filter_rect,
        hits,
        &app.release_asset_filter,
        app.release_asset_filter_focus,
        app.hover.as_ref() == Some(&Action::ReleaseAssetFilterFocus),
        Action::ReleaseAssetFilterFocus,
        "搜附件名喵~",
    );
    let mut button_right = filter_rect.x + filter_rect.width;
    if asset_inner.height >= 3 {
        if own && has_asset {
            let delete_label = icons::label(icons::TRASH, "删附件 D");
            let delete_width = format::text_width(&delete_label) as u16 + 4;
            if button_right >= filter_rect.x + delete_width + 2 {
                button_right -= delete_width;
                draw_button(
                    frame,
                    app,
                    theme,
                    hits,
                    Rect::new(button_right, filter_rect.y + 1, delete_width, 1),
                    &delete_label,
                    Action::DeleteReleaseAsset,
                    false,
                );
                button_right = button_right.saturating_sub(3);
            }
        }
        let copy_label = icons::label(icons::COPY, "复制链接 y");
        let copy_width = format::text_width(&copy_label) as u16 + 4;
        if has_asset && button_right >= filter_rect.x + copy_width {
            button_right -= copy_width;
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_right, filter_rect.y + 1, copy_width, 1),
                &copy_label,
                Action::CopyAssetUrl {
                    asset: app.release_asset_selected,
                },
                false,
            );
        }
    }
    let assets_top = filter_rect.y + 2;
    let assets_rect = Rect::new(
        filter_rect.x,
        assets_top,
        filter_rect.width,
        asset_inner
            .y
            .saturating_add(asset_inner.height)
            .saturating_sub(assets_top)
            .saturating_sub(1),
    );
    app.layout.page_releases = assets_rect;
    if release.assets.is_empty() {
        draw_center_message(
            frame,
            theme,
            assets_rect,
            "没有附带文件喵~",
            if own {
                "按 e 编辑发行版，可以追加本地附件喵~"
            } else {
                "这个发行版只有源码包喵~"
            },
        );
        return;
    }
    if asset_indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            assets_rect,
            "没有匹配的附件喵~",
            "按 / 改改关键词，Ctrl+U 清空筛选喵~",
        );
        return;
    }
    if assets_rect.height < 2 {
        return;
    }
    let rows = (assets_rect.height as usize / 2).max(1);
    let selected_pos = asset_indices
        .iter()
        .position(|index| *index == app.release_asset_selected)
        .unwrap_or(0);
    let start = selected_pos
        .saturating_sub(rows.saturating_sub(1))
        .min(asset_indices.len().saturating_sub(rows));
    let end = (start + rows).min(asset_indices.len());
    for (offset, index) in asset_indices[start..end].iter().copied().enumerate() {
        let asset = &release.assets[index];
        let y = assets_rect.y + offset as u16 * 2;
        let rect = Rect::new(assets_rect.x, y, assets_rect.width, 2);
        let action = Action::DownloadAsset {
            release: app.release_selected,
            asset: index,
        };
        let selected = index == app.release_asset_selected;
        let hovered = app.hover.as_ref() == Some(&action);
        fill(
            frame,
            rect,
            if selected || hovered {
                theme.color("surface1")
            } else {
                theme.color("surface0")
            },
        );
        fill(
            frame,
            Rect::new(rect.x, rect.y, 1, 2),
            if selected {
                theme.color("blue")
            } else {
                theme.color("surface2")
            },
        );
        let name_width = rect.width.saturating_sub(18) as usize;
        let clean_name = format::clean_text(&asset.name);
        let name = if selected {
            format::marquee(&clean_name, name_width, app.release_asset_scroll)
        } else {
            format::truncate(&clean_name, name_width)
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::DOWNLOAD),
                    Style::default().fg(theme.color("blue")),
                ),
                Span::styled(name, Style::default().fg(theme.color("text"))),
            ])),
            Rect::new(rect.x + 2, y, rect.width.saturating_sub(3), 1),
        );
        frame.render_widget(
            Paragraph::new(format!("{} 次", asset.download_count))
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, y, rect.width.saturating_sub(2), 1),
        );
        let kind = release_asset_kind(asset);
        frame.render_widget(
            Paragraph::new(format!(
                "{} {}  ·  {}",
                icons::ARCHIVE,
                kind,
                format::format_size(asset.size)
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x + 2, y + 1, rect.width.saturating_sub(3), 1),
        );
        register(hits, rect, action);
    }
    let mut footer = if app.release_asset_filter.value.trim().is_empty() {
        String::from("Enter 或点文件下载")
    } else {
        format!(
            "筛选后 {} / {} 个 · Enter 下载 · / 改搜索",
            asset_indices.len(),
            release.assets.len()
        )
    };
    if own && app.release_asset_filter.value.trim().is_empty() {
        footer.push_str(" · e 编辑 · D 删附件");
    }
    footer.push_str("喵~");
    frame.render_widget(
        Paragraph::new(format::truncate(&footer, asset_inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            asset_inner.x,
            asset_inner.y + asset_inner.height.saturating_sub(1),
            asset_inner.width,
            1,
        ),
    );
}

fn draw_notifications_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 8 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下通知页喵~",
        );
        return;
    }

    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::BELL, "通知喵~"),
        "Enter 看详情，o 去 GitHub 喵~",
        "刷新喵~",
        Action::Refresh,
        hits,
    );

    let unread = app.notifications.iter().filter(|item| item.unread).count();
    let summary = format!(
        "当前 {} 条 · 未读 {} 条 · {}喵~",
        app.notifications.len(),
        unread,
        if app.notifications_all {
            "看全部"
        } else {
            "只看未读"
        }
    );
    let clear_label = icons::label(icons::CHECK_CIRCLE, "全部已读喵~");
    let clear_width = format::text_width(&clear_label) as u16 + 4;
    let summary_width = inner.width.saturating_sub(clear_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&summary, summary_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, summary_width, 1),
    );
    if inner.width > clear_width + 8 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(
                inner.x + inner.width.saturating_sub(clear_width),
                inner.y + 2,
                clear_width,
                1,
            ),
            &clear_label,
            Action::MarkAllNotificationsRead,
            false,
        );
    }

    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
        &icons::label(icons::BELL, "筛选喵~"),
        &[
            (
                "只看未读喵~",
                Action::SetNotificationFilter(false),
                !app.notifications_all,
            ),
            (
                "全部通知喵~",
                Action::SetNotificationFilter(true),
                app.notifications_all,
            ),
        ],
    );

    let content = Rect::new(
        inner.x,
        inner.y + 5,
        inner.width,
        inner.height.saturating_sub(5),
    );
    if content.height < 4 {
        return;
    }
    let detail_width = if content.width >= 96 {
        (content.width * 2 / 5).max(32)
    } else {
        0
    };
    let columns =
        Layout::horizontal([Constraint::Min(32), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    draw_notification_list(frame, app, theme, columns[0], hits);
    if detail_width > 0 {
        app.layout.detail = columns[1];
        draw_notification_detail(frame, app, theme, columns[1], hits);
    }
}

fn draw_notification_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Paragraph::new(icons::label(icons::BELL, "通知列表喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{} 条喵~", app.notifications.len()))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1),
    );
    fill(
        frame,
        Rect::new(area.x, area.y + 1, area.width, 1),
        theme.color("surface0"),
    );
    let body = Rect::new(
        area.x + 1,
        area.y + 2,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    if app.notifications.is_empty() {
        let (title, detail) = if app.notifications_loading.is_some() {
            ("人家正在收通知喵~...", "第一次同步要等一小会儿哦喵~")
        } else if !app.client.token_present() {
            (
                "还没有登录 GitHub喵~",
                "通知要登录才看得到，先跑 gh auth login 嘛喵~",
            )
        } else if app.notifications_all {
            ("这里还没有通知喵~", "GitHub 那边很安静喵~")
        } else {
            (
                "没有未读通知啦喵~",
                "按 u 看全部通知，或者去 GitHub 逛逛喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }

    let rows = (body.height / 2).max(1) as usize;
    let selected = app.notification_selected.min(app.notifications.len() - 1);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(app.notifications.len());
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= body.y + body.height {
            break;
        }
        let rect = Rect::new(body.x, y, body.width, 2);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
        }
        let item = &app.notifications[index];
        let (icon, color) = if item.unread {
            (icons::BELL, "blue")
        } else {
            (icons::CHECK, "overlay0")
        };
        let title_width = body.width.saturating_sub(4) as usize;
        let title = format!(
            "{} {}",
            item.subject_type_label(),
            format::clean_text(&item.subject.title)
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{icon} "), Style::default().fg(theme.color(color))),
                Span::styled(
                    format::truncate(&title, title_width),
                    Style::default().fg(theme.color("text")),
                ),
            ])),
            Rect::new(body.x + 1, y, body.width.saturating_sub(1), 1),
        );
        let meta = format!(
            "   {} · {} · {}",
            item.repo_label(),
            item.reason_label(),
            format::relative_time(&item.updated_at)
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&meta, body.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x + 1, y + 1, body.width.saturating_sub(1), 1),
        );
        register(hits, rect, Action::SelectNotification(index));
    }
}

fn draw_notification_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 10 || inner.height < 5 {
        return;
    }
    let Some(item) = app.selected_notification() else {
        draw_center_message(
            frame,
            theme,
            area,
            "挑一条通知看看喵~",
            "点左边列表，人家就把通知摊开给你看喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(icons::label(icons::BELL, "通知小档案喵~")).style(
            Style::default()
                .fg(theme.color("overlay0"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let title = format::clean_text(&item.subject.title);
    let mut y = inner.y + 2;
    for line in format::wrap_text(&title, inner.width as usize, 3) {
        frame.render_widget(
            Paragraph::new(line).style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    y += 1;
    let facts = [
        ("类型喵~", item.subject_type_label().to_string()),
        ("原因喵~", item.reason_label().to_string()),
        ("仓库喵~", item.repo_label()),
        ("更新喵~", format::relative_time(&item.updated_at)),
        (
            "状态喵~",
            if item.unread {
                "未读喵~".to_string()
            } else {
                "已读喵~".to_string()
            },
        ),
    ];
    for (label, value) in facts {
        if y + 2 >= inner.y + inner.height {
            break;
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{label}  "),
                    Style::default().fg(theme.color("overlay0")),
                ),
                Span::styled(
                    format::truncate(&value, inner.width.saturating_sub(8) as usize),
                    Style::default().fg(theme.color("subtext0")),
                ),
            ])),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    let mark = icons::label(icons::CHECK, "标成已读喵~");
    let mark_width = format::text_width(&mark) as u16 + 4;
    if y + 3 < inner.y + inner.height && item.unread {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y + 1, mark_width, 1),
            &mark,
            Action::MarkNotificationRead,
            true,
        );
    }
    let hint = "Enter 看详情 · o 去 GitHub喵~";
    frame.render_widget(
        Paragraph::new(hint).style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(2),
            inner.width,
            1,
        ),
    );
}

fn draw_notification_detail_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        78,
        20,
        &icons::label(icons::BELL, "通知详情喵~"),
    );
    app.layout.overlay = rect;
    let Some(item) = app.selected_notification() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选通知喵~",
            "先挑一条通知再按 Enter 嘛喵~",
        );
        return;
    };
    let mut y = inner.y + 2;
    let title = format::clean_text(&item.subject.title);
    for line in format::wrap_text(&title, inner.width as usize, 3) {
        frame.render_widget(
            Paragraph::new(line).style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    y += 1;
    let facts = [
        ("类型喵~", item.subject_type_label().to_string()),
        ("原因喵~", item.reason_label().to_string()),
        ("仓库喵~", item.repo_label()),
        ("更新喵~", format::relative_time(&item.updated_at)),
        (
            "状态喵~",
            if item.unread {
                "未读喵~".to_string()
            } else {
                "已读喵~".to_string()
            },
        ),
    ];
    for (label, value) in facts {
        if y + 1 >= inner.y + inner.height {
            break;
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{label}  "),
                    Style::default().fg(theme.color("overlay0")),
                ),
                Span::styled(
                    format::truncate(&value, inner.width.saturating_sub(8) as usize),
                    Style::default().fg(theme.color("subtext0")),
                ),
            ])),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    let bottom = inner.y + inner.height.saturating_sub(1);
    if y + 1 < bottom {
        let hint = if item.is_thread_subject() {
            "Enter 看 TUI 详情 · o 去 GitHub喵~"
        } else {
            "这类通知还没有 TUI 正文，o 去 GitHub 看完整内容喵~"
        };
        frame.render_widget(
            Paragraph::new(hint).style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, bottom.saturating_sub(1), inner.width, 1),
        );
    }
    let mut x = inner.x;
    if item.unread {
        let mark = icons::label(icons::CHECK, "标成已读喵~");
        let mark_width = format::text_width(&mark) as u16 + 4;
        if x + mark_width <= inner.x + inner.width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(x, bottom, mark_width, 1),
                &mark,
                Action::MarkNotificationRead,
                true,
            );
            x += mark_width + 1;
        }
    }
    let browser = icons::label(icons::EXTERNAL, "去 GitHub喵~");
    let browser_width = format::text_width(&browser) as u16 + 4;
    if x + browser_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, browser_width, 1),
            &browser,
            Action::OpenExternal(item.html_url()),
            false,
        );
    }
}

fn draw_issues_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 13 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下议题页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、新建、刷新喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let new_label = icons::label(icons::COMMENT, "新建议题喵~");
    let new_width = format::text_width(&new_label) as u16 + 4;
    let new_x = refresh_x.saturating_sub(new_width + 1);
    if new_x > inner.x + back_width + 8 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(new_x, inner.y, new_width, 1),
            &new_label,
            Action::StartNewIssue,
            true,
        );
    }
    let title = format!(
        "{} 议题与合并请求喵~  {}",
        icons::ISSUE,
        app.issue_repo_label()
    );
    let title_width = new_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：类型 / 状态 / 筛选都在这里喵~ ──────────
    let accent = theme.color(if app.issue_kind == IssueKind::PullRequests {
        "mauve"
    } else {
        "green"
    });
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 7);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let indices = app.issue_indices();
    let total = app.issues.len();
    let open_count = app
        .issues
        .iter()
        .filter(|issue| issue.state == "open")
        .count();
    let merged_count = app.issues.iter().filter(|issue| issue.is_merged()).count();
    let pill_text = format!("{} {}", icons::ISSUE, app.issue_kind.label());
    let pill_width = format::text_width(&pill_text) + 2;
    let detail_budget = (hero_width as usize)
        .saturating_sub(pill_width + 24)
        .max(6);
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!(
                "{} 条记录",
                format::truncate(&format!("{}", indices.len()), 6)
            ),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if detail_budget > 12 {
        heading.push(Span::styled(
            format!(
                "  ·  共 {total} 条 · 打开 {open_count} · 已合并 {merged_count}"
            ),
            Style::default().fg(theme.color("subtext0")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
        &icons::label(icons::ISSUE, "类型喵~"),
        &[
            (
                IssueKind::All.label(),
                Action::SetIssueKind(IssueKind::All),
                app.issue_kind == IssueKind::All,
            ),
            (
                IssueKind::Issues.label(),
                Action::SetIssueKind(IssueKind::Issues),
                app.issue_kind == IssueKind::Issues,
            ),
            (
                IssueKind::PullRequests.label(),
                Action::SetIssueKind(IssueKind::PullRequests),
                app.issue_kind == IssueKind::PullRequests,
            ),
        ],
    );
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
        &icons::label(icons::CHECK_CIRCLE, "状态喵~"),
        &[
            (
                IssueState::Open.label(),
                Action::SetIssueState(IssueState::Open),
                app.issue_state == IssueState::Open,
            ),
            (
                IssueState::Closed.label(),
                Action::SetIssueState(IssueState::Closed),
                app.issue_state == IssueState::Closed,
            ),
            (
                IssueState::All.label(),
                Action::SetIssueState(IssueState::All),
                app.issue_state == IssueState::All,
            ),
        ],
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
        hits,
        &app.issue_filter,
        app.issue_filter_focus,
        app.hover.as_ref() == Some(&Action::FocusIssueFilter),
        Action::FocusIssueFilter,
        "按 / 搜标题、作者或标签喵~",
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑记录  ·  Enter 打开详情  ·  v 换类型  ·  s 换状态  ·  n 新建喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 5, hero_width, 1),
    );

    // ── 左右圆角面板：列表 + 详情预览喵~ ───────────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 5 {
        return;
    }
    let detail_width = if content.width >= 94 {
        (content.width * 2 / 5).max(32)
    } else {
        0
    };
    let gap = if detail_width > 0 { 2 } else { 0 };
    let list_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(detail_width + gap),
        content.height,
    );
    app.layout.list = list_rect;
    draw_issue_list(frame, app, theme, list_rect, hits);
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_rect.width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_issue_detail(frame, app, theme, detail_rect, hits);
    }
}

fn draw_issue_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let indices = app.issue_indices();
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::ISSUE),
                Style::default().fg(theme.color("green")),
            ),
            Span::styled(
                "列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 条喵~ ", indices.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let body = block.inner(area);
    let body = Rect::new(
        body.x + 1,
        body.y,
        body.width.saturating_sub(2),
        body.height,
    );
    if body.height < 2 {
        return;
    }
    if indices.is_empty() {
        let (title, detail) = if app.issues_loading.is_some() {
            ("人家正在翻议题喵~...", "第一次同步要等一小会儿哦喵~")
        } else if app.issues.is_empty() {
            ("这个筛选下没有记录喵~", "按 s 换状态，或按 v 换类型看看喵~")
        } else {
            ("这个筛选下没有记录喵~", "换个筛选再找找嘛喵~")
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }

    let rows = (body.height / 2).max(1) as usize;
    let selected = app.issue_selected.min(indices.len() - 1);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(indices.len());
    for (offset, position) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= body.y + body.height {
            break;
        }
        let issue = &app.issues[indices[position]];
        let rect = Rect::new(body.x, y, body.width, 2);
        if position == selected {
            fill(frame, rect, theme.color("surface0"));
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color(issue_status_icon(issue).1),
            );
        } else if app.hover.as_ref() == Some(&Action::SelectIssue(position)) {
            fill(frame, rect, theme.color("surface1"));
        }
        let (icon, color) = issue_status_icon(issue);
        // 竖条和图标之间空一格，不然会粘在一起喵~
        let title_width = body.width.saturating_sub(8) as usize;
        let title = Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(theme.color(color))),
            Span::styled(
                format!("#{} ", issue.number),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format::truncate(&format::clean_text(&issue.title), title_width),
                Style::default().fg(theme.color("text")),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(title),
            Rect::new(body.x + 2, y, body.width.saturating_sub(2), 1),
        );
        let author = issue.author();
        let labels = issue.labels_label();
        let meta = format!(
            "   {} · {} · {}{} · {}{}",
            issue.kind_label(),
            issue.state_label(),
            if author.is_empty() { "" } else { "by " },
            if author.is_empty() { "未知" } else { author },
            format::relative_time(&issue.updated_at),
            if labels.is_empty() {
                String::new()
            } else {
                format!(" · {labels}")
            }
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &meta,
                body.width.saturating_sub(2) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x + 2, y + 1, body.width.saturating_sub(2), 1),
        );
        register(hits, rect, Action::SelectIssue(position));
    }
}

fn draw_issue_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::COMMENT),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "速览喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 5 {
        return;
    }
    let Some(issue) = app.selected_issue() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一条记录看看喵~",
            "点左边列表，人家就把正文摆在这里喵~",
        );
        return;
    };
    let (icon, color) = issue_status_icon(&issue);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(theme.color(color))),
            Span::styled(
                format!("#{} ", issue.number),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                issue.kind_label().to_string(),
                Style::default().fg(theme.color("text")),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let mut y = inner.y + 1;
    for line in format::wrap_text(&format::clean_text(&issue.title), inner.width as usize, 3) {
        frame.render_widget(
            Paragraph::new(line).style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    if y < inner.y + inner.height {
        let author = issue.author();
        let meta = format!(
            "{} · {} · {}{} · {} {} 条评论",
            issue.state_label(),
            issue.kind_label(),
            if author.is_empty() { "" } else { "by " },
            if author.is_empty() { "未知" } else { author },
            icons::COMMENT,
            issue.comments
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&meta, inner.width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    if !issue.labels.is_empty() && y < inner.y + inner.height {
        let mut spans = vec![Span::styled(
            "标签喵~  ",
            Style::default().fg(theme.color("overlay0")),
        )];
        for label in issue.labels.iter().take(4) {
            spans.push(Span::styled(
                format!(" {} ", format::clean_text(&label.name)),
                Style::default()
                    .fg(issue_label_color(theme, &label.color))
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(" "));
        }
        frame.render_widget(
            Paragraph::new(Line::from(spans)),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    y += 1;
    let body_lines = (inner.y + inner.height).saturating_sub(y + 3) as usize;
    if body_lines >= 2 {
        let body = format::clean_text(issue.body_text());
        for line in format::wrap_text(&body, inner.width as usize, body_lines) {
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }
    let open = icons::label(icons::EXTERNAL, "去浏览器喵~");
    let open_width = format::text_width(&open) as u16 + 4;
    let button_y = inner.y + inner.height.saturating_sub(1);
    if y <= button_y {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, button_y, open_width, 1),
            &open,
            Action::OpenExternal(issue.html_url.clone()),
            true,
        );
    }
}

fn issue_status_icon(issue: &Issue) -> (&'static str, &'static str) {
    if issue.is_merged() {
        (icons::CHECK_CIRCLE, "blue")
    } else if issue.state == "open" {
        (icons::CHECK_CIRCLE, "green")
    } else if issue.is_pull_request() {
        (icons::X_CIRCLE, "red")
    } else {
        (icons::INFO, "overlay0")
    }
}

fn issue_label_color(theme: &Theme, hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    let Some(value) = (hex.len() == 6)
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
    else {
        return theme.color("overlay0");
    };
    let target = (
        ((value >> 16) & 0xff) as i32,
        ((value >> 8) & 0xff) as i32,
        (value & 0xff) as i32,
    );
    const NAMES: [&str; 14] = [
        "rosewater",
        "flamingo",
        "pink",
        "mauve",
        "red",
        "maroon",
        "peach",
        "yellow",
        "green",
        "teal",
        "sky",
        "sapphire",
        "blue",
        "lavender",
    ];
    let mut best = theme.color("overlay0");
    let mut best_distance = i32::MAX;
    for name in NAMES {
        let Color::Rgb(r, g, b) = theme.color(name) else {
            continue;
        };
        let distance = (r as i32 - target.0).pow(2)
            + (g as i32 - target.1).pow(2)
            + (b as i32 - target.2).pow(2);
        if distance < best_distance {
            best_distance = distance;
            best = theme.color(name);
        }
    }
    best
}

fn draw_commits_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下提交页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和发行版详情同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 提交喵~  {}", icons::COMMIT, app.commit_repo_label()),
            title_width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：统计、筛选和小抄都住这里喵~ ──────────
    let accent = theme.color("peach");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let indices = app.commit_indices();
    let total = app.commits.len();
    let mut ci_ok = 0;
    let mut ci_bad = 0;
    let mut ci_pending = 0;
    for commit in &app.commits {
        match app.commit_statuses.get(&commit.sha).map(String::as_str) {
            Some("SUCCESS") => ci_ok += 1,
            Some("FAILURE" | "ERROR") => ci_bad += 1,
            Some("PENDING" | "EXPECTED") => ci_pending += 1,
            _ => {}
        }
    }

    let pill_text = format!("{} {total} 个提交", icons::COMMIT);
    let wanted_branch = format::truncate(&app.commit_branch, 16);
    let branch_width = if wanted_branch.is_empty() {
        0
    } else {
        2 + format::text_width(icons::BRANCH) + 1 + format::text_width(&wanted_branch)
    };
    let pill_width = format::text_width(&pill_text) + 2;
    let latest_budget = (hero_width as usize)
        .saturating_sub(pill_width + branch_width + 6)
        .max(6);
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            app.commits
                .first()
                .map(|commit| {
                    format::truncate(
                        &format::clean_text(commit.summary()),
                        latest_budget,
                    )
                })
                .unwrap_or_else(|| "还没有提交喵~".to_string()),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if !wanted_branch.is_empty() {
        heading.push(release_badge(
            icons::BRANCH,
            &wanted_branch,
            theme.color("blue"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let mut stats = format!("{} 个提交", total);
    if indices.len() != total {
        stats.push_str(&format!("  ·  匹配 {} 个", indices.len()));
    }
    if ci_ok > 0 {
        stats.push_str(&format!("  ·  {} {} 通过", icons::CHECK_CIRCLE, ci_ok));
    }
    if ci_bad > 0 {
        stats.push_str(&format!("  ·  {} {} 失败", icons::X_CIRCLE, ci_bad));
    }
    if ci_pending > 0 {
        stats.push_str(&format!("  ·  {} {} 进行中", icons::CLOCK, ci_pending));
    }
    if ci_ok + ci_bad + ci_pending == 0 {
        stats.push_str("  ·  还没有 CI 状态喵~");
    }
    stats.push_str(&format!(
        "  ·  {} {}",
        icons::INFO,
        if app.commits_has_more {
            "滚到底会自动接下一页"
        } else {
            "已经到底啦"
        }
    ));
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
        hits,
        &app.commit_filter,
        app.commit_filter_focus,
        app.hover.as_ref() == Some(&Action::FocusCommitFilter),
        Action::FocusCommitFilter,
        "按 / 搜提交信息、作者或哈希喵~",
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑提交  ·  Enter 整屏详情  ·  y 复制哈希  ·  b 换分支  ·  o 浏览器喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：左边提交列表，右边速览喵~ ─────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 5 {
        return;
    }
    let left_width = if content.width >= 96 {
        content.width * 3 / 5
    } else {
        content.width * 11 / 20
    };
    let left = Rect::new(content.x, content.y, left_width, content.height);
    let right = Rect::new(
        content.x + left_width + 2,
        content.y,
        content.width.saturating_sub(left_width + 2),
        content.height,
    );
    app.layout.list = left;
    draw_commit_list(frame, app, theme, left, hits);
    if right.width >= 24 {
        app.layout.detail = right;
        draw_commit_detail(frame, app, theme, right, hits);
    }
}

/// CI 小圆球：绿=通过，红=失败，黄=进行中，灰=没有检查喵~
fn ci_ball(status: Option<&String>, theme: &Theme) -> Span<'static> {
    let color = match status.map(String::as_str) {
        Some("SUCCESS") => "green",
        Some("FAILURE" | "ERROR") => "red",
        Some("PENDING" | "EXPECTED") => "yellow",
        _ => "overlay0",
    };
    Span::styled(" \u{25cf} ", Style::default().fg(theme.color(color)))
}

/// 提交身上的标签小胶囊：浅浅的底色配紫色字，乖乖排在作者时间后面喵~
fn commit_tag_spans(theme: &Theme, tags: &[String], budget: u16) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut used = 0u16;
    for tag in tags.iter().take(4) {
        let label = format!("{} {} ", icons::TAG, tag);
        let width = format::text_width(&label) as u16;
        if used + width > budget {
            break;
        }
        used += width + 1;
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default()
                .fg(theme.color("mauve"))
                .bg(theme.color("surface1")),
        ));
        spans.push(Span::raw(" "));
    }
    spans
}

fn draw_commit_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let indices = app.commit_indices();
    let count = if app.commit_filter.value.trim().is_empty() {
        format!("{} 个提交喵~", indices.len())
    } else {
        format!("{}/{} 个喵~", indices.len(), app.commits.len())
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::COMMIT),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                "提交列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {count} "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    if inner.height < 2 {
        return;
    }
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if indices.is_empty() {
        let (title, detail) = if app.commits_loading.is_some() {
            ("人家正在翻提交记录喵~...", "网络慢一点就再等一会儿哦喵~")
        } else if !app.commit_filter.value.trim().is_empty() {
            ("没有匹配的提交喵~", "按 / 改改关键词，或者 Esc 离开筛选喵~")
        } else {
            ("这个分支还没有提交喵~", "按 b 换个分支，或按 r 刷新看看喵~")
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }
    // 底部留一行当续页小抄喵~
    let status_height = if body.height >= 6 { 1 } else { 0 };
    let rows = (body.height.saturating_sub(status_height) / 2).max(1) as usize;
    app.commits_viewport = rows;
    let selected = app.commit_selected.min(indices.len() - 1);
    let list_bottom = body.y + body.height.saturating_sub(status_height);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(indices.len());
    for (offset, position) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= list_bottom {
            break;
        }
        let index = indices[position];
        let commit = &app.commits[index];
        let rect = Rect::new(body.x, y, body.width, 2);
        if position == selected {
            fill(frame, rect, theme.color("surface0"));
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color("peach"),
            );
        } else if app.hover.as_ref() == Some(&Action::SelectCommit(position)) {
            fill(frame, rect, theme.color("surface1"));
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                ci_ball(app.commit_statuses.get(&commit.sha), theme),
                Span::styled(
                    format!("{} ", commit.short_sha()),
                    Style::default()
                        .fg(theme.color("peach"))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format::truncate(
                        &format::clean_text(commit.summary()),
                        body.width.saturating_sub(16) as usize,
                    ),
                    Style::default().fg(theme.color("text")),
                ),
            ])),
            Rect::new(body.x + 2, y, body.width.saturating_sub(2), 1),
        );
        let meta = format!(
            "   {} · {}  ",
            if commit.author_name().is_empty() {
                "未知"
            } else {
                commit.author_name()
            },
            format::relative_time(commit.date())
        );
        let row_width = body.width.saturating_sub(2);
        let meta_width = format::text_width(&meta) as u16;
        let mut meta_spans = vec![Span::styled(
            format::truncate(&meta, row_width as usize),
            Style::default().fg(theme.color("overlay0")),
        )];
        if meta_width < row_width {
            meta_spans.extend(commit_tag_spans(
                theme,
                app.commit_tags_for(&commit.sha),
                row_width - meta_width,
            ));
        }
        frame.render_widget(
            Paragraph::new(Line::from(meta_spans)),
            Rect::new(body.x + 2, y + 1, row_width, 1),
        );
        register(hits, rect, Action::SelectCommit(position));
    }
    if status_height > 0 {
        let page_size = app.config.commit_limit.clamp(10, 100);
        let status = Rect::new(body.x, body.y + body.height - status_height, body.width, 1);
        let (text, color) = if app
            .commits_loading
            .as_ref()
            .is_some_and(|(_, _, page)| *page > 1)
        {
            (
                format!("{} 正在接下面 {page_size} 个提交喵~...", app.spinner()),
                theme.color("blue"),
            )
        } else if !app.commits_has_more {
            (
                "到底啦，没有更多提交了喵~".to_string(),
                theme.color("overlay0"),
            )
        } else {
            (
                format!("滚到底会自动再接 {page_size} 个提交喵~"),
                theme.color("overlay0"),
            )
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&text, status.width as usize))
                .style(Style::default().fg(color)),
            status,
        );
    }
}

fn draw_commit_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::COMMENT),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "提交速览喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let Some(commit) = app.selected_commit() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一个提交看看喵~",
            "点左边列表，人家就把提交信息摆在这里喵~",
        );
        return;
    };
    let mut head = vec![
        ci_ball(app.commit_statuses.get(&commit.sha), theme),
        Span::styled(
            format!("{} {}", icons::COMMIT, commit.short_sha()),
            Style::default()
                .fg(theme.color("peach"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
    ];
    head.extend(commit_tag_spans(
        theme,
        app.commit_tags_for(&commit.sha),
        inner.width.saturating_sub(18),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(head)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let mut y = inner.y + 1;
    let mut meta = vec![
        Span::styled(
            if commit.author_name().is_empty() {
                "未知".to_string()
            } else {
                commit.author_name().to_string()
            },
            Style::default().fg(theme.color("subtext0")),
        ),
        Span::styled(" · ", Style::default().fg(theme.color("surface2"))),
        Span::styled(
            format::relative_time(commit.date()),
            Style::default().fg(theme.color("subtext0")),
        ),
    ];
    if let Some(parent) = commit.parents.first() {
        let parent_text = if commit.parents.len() > 1 {
            format!("  ·  合并提交 · {} 个父提交", commit.parents.len())
        } else {
            format!("  ·  父提交 {}", parent.sha.get(..7).unwrap_or(&parent.sha))
        };
        meta.push(Span::styled(
            parent_text,
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(meta)),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 2;
    let button_y = inner.y + inner.height.saturating_sub(1);
    let room = button_y.saturating_sub(y) as usize;
    let detail = app
        .commit_detail
        .as_ref()
        .filter(|detail| detail.sha == commit.sha || detail.sha.is_empty());
    let loading = app
        .commit_detail_loading
        .as_deref()
        .is_some_and(|sha| sha == commit.sha);
    let reserve = usize::from(room > 1 && (detail.is_some() || loading));
    let message_budget = if detail.is_some() || loading {
        room.saturating_sub(reserve).min(8)
    } else {
        room
    };
    let message = format::clean_text(&commit.commit.message);
    let lines = format::wrap_message(&message, inner.width as usize);
    app.commit_scroll_max = lines.len().saturating_sub(message_budget) as u16;
    app.commit_scroll = app.commit_scroll.min(app.commit_scroll_max);
    for line in lines
        .iter()
        .skip(app.commit_scroll as usize)
        .take(message_budget)
    {
        frame.render_widget(
            Paragraph::new(line.as_str()).style(Style::default().fg(theme.color("text"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    if y < button_y {
        if let Some(detail) = detail {
            let additions = detail
                .stats
                .as_ref()
                .map(|stats| stats.additions)
                .unwrap_or_else(|| detail.files.iter().map(|file| file.additions).sum());
            let deletions = detail
                .stats
                .as_ref()
                .map(|stats| stats.deletions)
                .unwrap_or_else(|| detail.files.iter().map(|file| file.deletions).sum());
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        format!("{} 个文件 ", detail.files.len()),
                        Style::default().fg(theme.color("subtext0")),
                    ),
                    Span::styled(
                        format!("+{additions}"),
                        Style::default().fg(theme.color("green")),
                    ),
                    Span::raw(" "),
                    Span::styled(
                        format!("-{deletions}"),
                        Style::default().fg(theme.color("red")),
                    ),
                ])),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
            if detail.files.is_empty() && y < button_y {
                frame.render_widget(
                    Paragraph::new("没有文件改动喵~")
                        .style(Style::default().fg(theme.color("overlay0"))),
                    Rect::new(inner.x, y, inner.width, 1),
                );
                y += 1;
            }
            let rows = button_y.saturating_sub(y) as usize;
            let mut shown = 0;
            for (index, file) in detail.files.iter().take(rows).enumerate() {
                let (marker, color) = match file.status.as_str() {
                    "added" => ("A", "green"),
                    "removed" => ("D", "red"),
                    "renamed" => ("R", "blue"),
                    _ => ("M", "peach"),
                };
                let diff = format!("+{} -{}", file.additions, file.deletions);
                let diff_width = format::text_width(&diff) as u16;
                let name_width = inner.width.saturating_sub(diff_width + 3);
                let row = Rect::new(inner.x, y, inner.width, 1);
                if app.hover.as_ref() == Some(&Action::OpenCommitFile(index)) {
                    fill(frame, row, theme.color("surface1"));
                }
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            format!("{marker} "),
                            Style::default()
                                .fg(theme.color(color))
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format::truncate(
                                &format::clean_text(&file.filename),
                                name_width as usize,
                            ),
                            Style::default().fg(theme.color("subtext1")),
                        ),
                    ])),
                    Rect::new(inner.x, y, name_width, 1),
                );
                frame.render_widget(
                    Paragraph::new(diff)
                        .alignment(Alignment::Right)
                        .style(Style::default().fg(theme.color("overlay0"))),
                    Rect::new(inner.x, y, inner.width, 1),
                );
                register(hits, row, Action::OpenCommitFile(index));
                y += 1;
                shown += 1;
            }
            if shown < detail.files.len() && y < button_y {
                frame.render_widget(
                    Paragraph::new(format!(
                        "点文件看 diff · 还有 {} 个文件，o 去 GitHub 看全部喵~",
                        detail.files.len() - shown
                    ))
                    .style(Style::default().fg(theme.color("overlay0"))),
                    Rect::new(inner.x, y, inner.width, 1),
                );
            }
        } else if loading {
            frame.render_widget(
                Paragraph::new(format!("{} 正在读改动文件喵~...", app.spinner()))
                    .style(Style::default().fg(theme.color("peach"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
        } else {
            frame.render_widget(
                Paragraph::new(format::truncate(
                    "按 r 把改动文件读出来喵~",
                    inner.width as usize,
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
        }
    }
    let open = icons::label(icons::EXTERNAL, "去 GitHub 看喵~");
    let open_width = format::text_width(&open) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(1),
            open_width,
            1,
        ),
        &open,
        Action::OpenExternal(commit.html_url.clone()),
        true,
    );
}

fn draw_commit_detail_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 40 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下提交详情喵~",
        );
        return;
    }
    let Some(commit) = app.selected_commit() else {
        draw_center_message(
            frame,
            theme,
            area,
            "还没有挑提交喵~",
            "回提交列表选一个再看嘛喵~",
        );
        return;
    };
    let sha = commit.short_sha();
    let author = if commit.author_name().is_empty() {
        "未知".to_string()
    } else {
        commit.author_name().to_string()
    };
    let date = format::relative_time(commit.date());
    let parent = commit
        .parents
        .first()
        .map(|parent| parent.sha.get(..7).unwrap_or(&parent.sha).to_string());
    let parents = commit.parents.len();
    let html_url = commit.html_url.clone();
    let (ci_label, ci_color) = match app.commit_statuses.get(&commit.sha).map(String::as_str) {
        Some("SUCCESS") => ("CI 通过喵~", "green"),
        Some("FAILURE" | "ERROR") => ("CI 失败喵~", "red"),
        Some("PENDING" | "EXPECTED") => ("CI 进行中喵~", "yellow"),
        _ => ("没有 CI 检查喵~", "overlay0"),
    };
    let status_ball = ci_ball(app.commit_statuses.get(&commit.sha), theme);

    // 顶栏：返回、标题、右边两个小按钮喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let copy_label = icons::label(icons::COPY, "复制哈希");
    let copy_width = format::text_width(&copy_label) as u16 + 4;
    let copy_x = inner.x + inner.width.saturating_sub(copy_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(copy_x, inner.y, copy_width, 1),
        &copy_label,
        Action::CopyCommitHash,
        false,
    );
    let mut title_right = copy_x;
    if !html_url.is_empty() {
        let open_label = icons::label(icons::EXTERNAL, "GitHub");
        let open_width = format::text_width(&open_label) as u16 + 4;
        if copy_x > open_width + 2 {
            let open_x = copy_x - open_width - 1;
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(open_x, inner.y, open_width, 1),
                &open_label,
                Action::OpenExternal(html_url.clone()),
                true,
            );
            title_right = open_x;
        }
    }
    let title_x = inner.x + back_width + 2;
    let title_width = title_right.saturating_sub(title_x + 1);
    let title = format!(
        "{} · {}",
        icons::label(icons::COMMIT, "提交详情喵~"),
        app.commit_repo_label()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(title_x, inner.y, title_width, 1),
    );

    // 第二行：哈希、CI、作者和时间喵~
    let mut meta = vec![
        status_ball,
        Span::styled(
            format!("{} {sha}", icons::COMMIT),
            Style::default()
                .fg(theme.color("peach"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ", Style::default()),
        Span::styled(ci_label, Style::default().fg(theme.color(ci_color))),
        Span::styled("   ", Style::default()),
        Span::styled(author, Style::default().fg(theme.color("subtext0"))),
        Span::styled(" · ", Style::default().fg(theme.color("surface2"))),
        Span::styled(date, Style::default().fg(theme.color("subtext0"))),
    ];
    if let Some(parent) = parent {
        meta.push(Span::styled(
            if parents > 1 {
                format!("  ·  合并提交 · {parents} 个父提交")
            } else {
                format!("  ·  父提交 {parent}")
            },
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(meta)),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    // 有标签就单独占一行，标签名字长也不怕挤到别的信息喵~
    let commit_tags = app.commit_tags_for(&commit.sha);
    let has_commit_tags = !commit_tags.is_empty();
    if has_commit_tags {
        let mut tag_line = vec![Span::styled(
            format!("{} 标签 ", icons::TAG),
            Style::default().fg(theme.color("overlay0")),
        )];
        tag_line.extend(commit_tag_spans(
            theme,
            commit_tags,
            inner.width.saturating_sub(8),
        ));
        frame.render_widget(
            Paragraph::new(Line::from(tag_line)),
            Rect::new(inner.x, inner.y + 2, inner.width, 1),
        );
    }

    let bottom = inner.y + inner.height;
    let content_top = inner.y + if has_commit_tags { 3 } else { 2 };
    let message = format::clean_text(&commit.commit.message);
    let (file_total, additions, deletions) = app
        .commit_detail
        .as_ref()
        .filter(|detail| detail.sha == commit.sha || detail.sha.is_empty())
        .map(|detail| {
            let additions = detail
                .stats
                .as_ref()
                .map(|stats| stats.additions)
                .unwrap_or_else(|| detail.files.iter().map(|file| file.additions).sum());
            let deletions = detail
                .stats
                .as_ref()
                .map(|stats| stats.deletions)
                .unwrap_or_else(|| detail.files.iter().map(|file| file.deletions).sum());
            (detail.files.len(), additions, deletions)
        })
        .unwrap_or((0, 0, 0));
    let loading = app.commit_detail_loading.as_deref() == Some(commit.sha.as_str());
    if file_total == 0 {
        app.commit_file = None;
    } else {
        app.commit_file = Some(app.commit_file.unwrap_or(0).min(file_total - 1));
    }
    let selected = app.commit_file.unwrap_or(0);

    if inner.height >= 17 && inner.width >= 46 {
        // 宽裕的时候用两块圆角面板：上面说明、下面改动文件，把屏幕铺得漂漂亮亮喵~
        let available = bottom.saturating_sub(content_top);
        let text_width = inner.width.saturating_sub(4) as usize;
        let lines = format::wrap_message(&message, text_width);
        let gap = 1_u16;
        let msg_need = lines.len().max(1) as u16 + 4;
        let files_need = file_total.max(1) as u16 + 4;
        let (msg_h, files_h) = if msg_need + files_need + gap <= available {
            // 两边都装得下：剩下的空间按 四六 分给说明和文件列表喵~
            let extra = available - (msg_need + files_need + gap);
            let extra_msg = extra * 40 / 100;
            (msg_need + extra_msg, files_need + extra - extra_msg)
        } else {
            // 装不下：说明按需要拿，至少给文件列表留几条喵~
            let min_files = 7_u16.min(available.saturating_sub(gap + 4));
            let room = available.saturating_sub(gap + min_files);
            let msg_h = msg_need.min(room).max(room.min(5));
            (msg_h, available.saturating_sub(gap + msg_h))
        };

        // ---- 提交说明面板喵~ ----
        let msg_rect = Rect::new(inner.x, content_top, inner.width, msg_h);
        let msg_focus = !app.commit_detail_focus_files;
        draw_commit_panel(frame, theme, msg_rect, msg_focus);
        let msg_title = Rect::new(
            msg_rect.x + 2,
            msg_rect.y + 1,
            msg_rect.width.saturating_sub(4),
            1,
        );
        let msg_rows = msg_h.saturating_sub(4) as usize;
        app.commit_scroll_max = lines.len().saturating_sub(msg_rows) as u16;
        app.commit_scroll = app.commit_scroll.min(app.commit_scroll_max);
        let msg_note = if lines.len() > msg_rows && msg_rows > 0 {
            format!(
                "{}-{}/{} 行",
                app.commit_scroll as usize + 1,
                (app.commit_scroll as usize + msg_rows).min(lines.len()),
                lines.len()
            )
        } else {
            format!("一共 {} 行", lines.len())
        };
        let note_width = format::text_width(&msg_note) as u16;
        let title_room = msg_title.width.saturating_sub(note_width + 2);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::COMMENT),
                    Style::default().fg(theme.color(if msg_focus { "mauve" } else { "overlay1" })),
                ),
                Span::styled(
                    format::truncate("提交说明喵~", title_room as usize),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(msg_title.x, msg_title.y, title_room, 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&msg_note, msg_title.width as usize))
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color(if lines.len() > msg_rows {
                    "peach"
                } else {
                    "overlay0"
                }))),
            Rect::new(msg_title.x, msg_title.y, msg_title.width, 1),
        );
        let msg_list = Rect::new(
            msg_rect.x + 2,
            msg_rect.y + 3,
            msg_rect.width.saturating_sub(4),
            msg_rows as u16,
        );
        app.layout.detail = msg_list;
        if message.is_empty() {
            frame.render_widget(
                Paragraph::new(format::truncate(
                    "这条提交没有写说明喵~",
                    msg_list.width as usize,
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(msg_list.x, msg_list.y, msg_list.width, 1),
            );
        } else {
            let scroll = app.commit_scroll as usize;
            for (row, line) in lines.iter().skip(scroll).take(msg_rows).enumerate() {
                // 第一行标题加粗亮一点，正文淡一点喵~
                let style = if scroll + row == 0 {
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.color("subtext0"))
                };
                frame.render_widget(
                    Paragraph::new(line.as_str()).style(style),
                    Rect::new(msg_list.x, msg_list.y + row as u16, msg_list.width, 1),
                );
            }
        }

        // ---- 改动文件面板喵~ ----
        let files_rect = Rect::new(inner.x, content_top + msg_h + gap, inner.width, files_h);
        draw_commit_panel(frame, theme, files_rect, app.commit_detail_focus_files);
        let files_title = Rect::new(
            files_rect.x + 2,
            files_rect.y + 1,
            files_rect.width.saturating_sub(4),
            1,
        );
        let mut note_spans = Vec::new();
        if file_total > 0 || loading {
            note_spans.push(Span::styled(
                format!("+{additions}"),
                Style::default().fg(theme.color("green")),
            ));
            note_spans.push(Span::raw(" "));
            note_spans.push(Span::styled(
                format!("-{deletions}"),
                Style::default().fg(theme.color("red")),
            ));
            note_spans.push(Span::styled(
                format!("  ·  {file_total} 个文件"),
                Style::default().fg(theme.color("subtext0")),
            ));
            if file_total > 0 {
                note_spans.push(Span::styled(
                    format!("  ·  {}/{}", selected + 1, file_total),
                    Style::default().fg(theme.color(if app.commit_detail_focus_files {
                        "peach"
                    } else {
                        "overlay0"
                    })),
                ));
            }
        }
        let note_line = Line::from(note_spans);
        let note_width = (note_line.width() as u16).min(files_title.width);
        let files_title_room = files_title.width.saturating_sub(note_width + 2);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::FOLDER_OPEN),
                    Style::default().fg(theme.color(if app.commit_detail_focus_files {
                        "mauve"
                    } else {
                        "overlay1"
                    })),
                ),
                Span::styled(
                    format::truncate("改动文件喵~", files_title_room as usize),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(files_title.x, files_title.y, files_title_room, 1),
        );
        if note_width > 0 {
            frame.render_widget(
                Paragraph::new(note_line).alignment(Alignment::Right),
                Rect::new(
                    files_title.x + files_title.width.saturating_sub(note_width),
                    files_title.y,
                    note_width,
                    1,
                ),
            );
        }
        let files_list = Rect::new(
            files_rect.x + 2,
            files_rect.y + 3,
            files_rect.width.saturating_sub(4),
            files_h.saturating_sub(4),
        );
        app.layout.list = files_list;
        let detail = app
            .commit_detail
            .as_ref()
            .filter(|detail| detail.sha == commit.sha || detail.sha.is_empty());
        draw_commit_files_rows(frame, app, theme, files_list, hits, detail, loading);
        return;
    }

    // 矮窄终端就退回朴素排版，内容照样都在喵~
    let available = bottom.saturating_sub(content_top) as usize;
    let message_budget = available
        .saturating_sub(5)
        .clamp(2, 12)
        .min(available.saturating_sub(1));
    let lines = format::wrap_message(&message, inner.width as usize);
    app.layout.detail = Rect::new(inner.x, content_top, inner.width, message_budget as u16);
    app.commit_scroll_max = lines.len().saturating_sub(message_budget) as u16;
    app.commit_scroll = app.commit_scroll.min(app.commit_scroll_max);
    let mut y = content_top;
    if message.is_empty() {
        frame.render_widget(
            Paragraph::new("这条提交没有写说明喵~")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    } else {
        let scroll = app.commit_scroll as usize;
        for (row, line) in lines.iter().skip(scroll).take(message_budget).enumerate() {
            let style = if scroll + row == 0 {
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.color("subtext0"))
            };
            frame.render_widget(
                Paragraph::new(line.as_str()).style(style),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }
    app.layout.list = Rect::default();
    if y >= bottom {
        return;
    }
    let mut stats = vec![
        Span::styled(
            format!("{file_total} 个文件 "),
            Style::default().fg(theme.color("subtext0")),
        ),
        Span::styled(
            format!("+{additions}"),
            Style::default().fg(theme.color("green")),
        ),
        Span::raw(" "),
        Span::styled(
            format!("-{deletions}"),
            Style::default().fg(theme.color("red")),
        ),
    ];
    if file_total > 0 {
        stats.push(Span::styled(
            format!("  ·  {}/{}", selected + 1, file_total),
            Style::default().fg(theme.color(if app.commit_detail_focus_files {
                "peach"
            } else {
                "overlay0"
            })),
        ));
    }
    if lines.len() > message_budget {
        let start = app.commit_scroll as usize + 1;
        let end = (app.commit_scroll as usize + message_budget).min(lines.len());
        stats.push(Span::styled(
            format!("  ·  说明 {start}-{end}/{}", lines.len()),
            Style::default().fg(theme.color(if app.commit_detail_focus_files {
                "overlay0"
            } else {
                "peach"
            })),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(stats)),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    let files_list = Rect::new(inner.x, y, inner.width, bottom.saturating_sub(y));
    app.layout.list = files_list;
    let detail = app
        .commit_detail
        .as_ref()
        .filter(|detail| detail.sha == commit.sha || detail.sha.is_empty());
    draw_commit_files_rows(frame, app, theme, files_list, hits, detail, loading);
}

/// 提交详情里的小面板：圆角边框 + 底色，聚焦的那个用紫紫的边框亮起来喵~
fn draw_commit_panel(frame: &mut Frame, theme: &Theme, rect: Rect, focused: bool) {
    if rect.height < 3 || rect.width < 8 {
        return;
    }
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color(if focused {
                "mauve"
            } else {
                "surface1"
            }))),
        rect,
    );
}

/// 改动文件列表：选中高亮、点击打开 diff、加载/空状态都在这里喵~
fn draw_commit_files_rows(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    rect: Rect,
    hits: &mut Vec<HitBox>,
    detail: Option<&crate::model::CommitDetail>,
    loading: bool,
) {
    if rect.height == 0 || rect.width == 0 {
        return;
    }
    let Some(detail) = detail else {
        let (text, color) = if loading {
            (format!("{} 正在读改动文件喵~...", app.spinner()), "peach")
        } else {
            ("按 r 把改动文件读出来喵~".to_string(), "overlay0")
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&text, rect.width as usize))
                .style(Style::default().fg(theme.color(color))),
            Rect::new(rect.x, rect.y, rect.width, 1),
        );
        return;
    };
    if detail.files.is_empty() {
        let (text, color) = if loading {
            (format!("{} 正在读改动文件喵~...", app.spinner()), "peach")
        } else {
            ("没有文件改动喵~".to_string(), "overlay0")
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&text, rect.width as usize))
                .style(Style::default().fg(theme.color(color))),
            Rect::new(rect.x, rect.y, rect.width, 1),
        );
        return;
    }
    let rows = rect.height as usize;
    let selected = app
        .commit_file
        .unwrap_or(0)
        .min(detail.files.len().saturating_sub(1));
    let offset = selected.saturating_sub(rows.saturating_sub(1));
    for (row, (index, file)) in detail
        .files
        .iter()
        .enumerate()
        .skip(offset)
        .take(rows)
        .enumerate()
    {
        let row_rect = Rect::new(rect.x, rect.y + row as u16, rect.width, 1);
        if app.commit_file == Some(index) {
            fill(frame, row_rect, theme.color("surface0"));
        } else if app.hover.as_ref() == Some(&Action::OpenCommitFile(index)) {
            fill(frame, row_rect, theme.color("surface1"));
        }
        let (marker, color) = match file.status.as_str() {
            "added" => ("A", "green"),
            "removed" => ("D", "red"),
            "renamed" => ("R", "blue"),
            _ => ("M", "peach"),
        };
        let diff = format!("+{} -{}", file.additions, file.deletions);
        let diff_width = format::text_width(&diff) as u16;
        let name_width = rect.width.saturating_sub(diff_width + 3);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{marker} "),
                    Style::default()
                        .fg(theme.color(color))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format::truncate(
                        &format::clean_text(&file.filename),
                        name_width.saturating_sub(2) as usize,
                    ),
                    Style::default().fg(theme.color("subtext1")),
                ),
            ])),
            Rect::new(rect.x, row_rect.y, name_width.max(1), 1),
        );
        frame.render_widget(
            Paragraph::new(diff)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, row_rect.y, rect.width, 1),
        );
        register(hits, row_rect, Action::OpenCommitFile(index));
    }
}

fn draw_commit_file_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 40 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下文件差异喵~",
        );
        return;
    }
    let selected_sha = app.selected_commit().map(|commit| commit.sha);
    let data = app
        .commit_file
        .zip(app.commit_detail.as_ref())
        .and_then(|(index, detail)| {
            if selected_sha.as_deref().is_some_and(|sha| {
                !detail.sha.is_empty() && detail.sha.as_str() != sha
            }) {
                return None;
            }
            detail.files.get(index).map(|file| {
                (
                    index,
                    detail.files.len(),
                    format::clean_text(&file.filename),
                    file.status.clone(),
                    file.additions,
                    file.deletions,
                    file.patch.clone(),
                )
            })
        });
    let Some((index, total, filename, file_status, additions, deletions, patch)) = data else {
        draw_center_message(
            frame,
            theme,
            area,
            "还没有挑改动文件喵~",
            "回提交详情或提交列表点一个文件嘛喵~",
        );
        return;
    };
    let status = match file_status.as_str() {
        "added" => ("新增", "green"),
        "removed" => ("删除", "red"),
        "renamed" => ("重命名", "blue"),
        _ => ("修改", "peach"),
    };
    let commit_url = app
        .selected_commit()
        .map(|commit| commit.html_url)
        .unwrap_or_default();

    // 顶栏：返回、标题、右边去 GitHub 的小按钮喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let mut title_right = inner.x + inner.width;
    if !commit_url.is_empty() {
        let open_label = icons::label(icons::EXTERNAL, "去 GitHub 看喵~");
        let open_width = format::text_width(&open_label) as u16 + 4;
        if inner.width > open_width + 24 {
            let open_x = inner.x + inner.width.saturating_sub(open_width);
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(open_x, inner.y, open_width, 1),
                &open_label,
                Action::OpenExternal(commit_url),
                true,
            );
            title_right = open_x;
        }
    }
    let title_x = inner.x + back_width + 2;
    let title_width = title_right.saturating_sub(title_x + 1);
    let title = format!(
        "{} · {}",
        icons::label(icons::FILE, "改动文件喵~"),
        app.commit_repo_label()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(title_x, inner.y, title_width, 1),
    );

    // 第二行：状态牌 + 文件名喵~
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", status.0),
                Style::default()
                    .fg(theme.color(status.1))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} ", icons::FILE),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                format::truncate(&filename, inner.width.saturating_sub(16) as usize),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let bottom = inner.y + inner.height;
    let content_top = inner.y + 4;
    let panel_mode = inner.height >= 15 && inner.width >= 46;
    let panel_rect = Rect::new(
        inner.x,
        content_top,
        inner.width,
        bottom.saturating_sub(content_top),
    );
    let body = if panel_mode {
        Rect::new(
            panel_rect.x + 2,
            panel_rect.y + 3,
            panel_rect.width.saturating_sub(4),
            panel_rect.height.saturating_sub(4),
        )
    } else {
        Rect::new(
            inner.x,
            content_top,
            inner.width,
            bottom.saturating_sub(content_top),
        )
    };
    let diff_lines: Vec<(String, Color)> = match patch.as_deref().filter(|patch| !patch.is_empty())
    {
        Some(patch) => patch
            .lines()
            .map(|line| {
                let color = if line.starts_with("+++") || line.starts_with("---") {
                    theme.color("overlay0")
                } else if line.starts_with('+') {
                    theme.color("green")
                } else if line.starts_with('-') {
                    theme.color("red")
                } else if line.starts_with("@@") {
                    theme.color("blue")
                } else {
                    theme.color("subtext0")
                };
                (line.to_string(), color)
            })
            .collect(),
        None => Vec::new(),
    };
    let rows = body.height as usize;
    app.commit_file_scroll_max = diff_lines.len().saturating_sub(rows) as u16;
    app.commit_file_scroll = app.commit_file_scroll.min(app.commit_file_scroll_max);
    let scroll = app.commit_file_scroll as usize;
    let scrollable = diff_lines.len() > rows;
    let scroll_note = if scrollable {
        format!(
            "{}-{}/{} 行",
            scroll + 1,
            (scroll + rows).min(diff_lines.len()),
            diff_lines.len()
        )
    } else {
        format!("一共 {} 行", diff_lines.len())
    };

    // 第三行：增删小账本 + 第几个文件 + 滚动范围喵~
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("+{additions}"),
                Style::default().fg(theme.color("green")),
            ),
            Span::raw(" "),
            Span::styled(
                format!("-{deletions}"),
                Style::default().fg(theme.color("red")),
            ),
            Span::styled(
                format!("  ·  第 {}/{} 个文件喵~", index + 1, total),
                Style::default().fg(theme.color("subtext0")),
            ),
            Span::styled(
                format!("  ·  差异 {scroll_note}"),
                Style::default().fg(theme.color(if scrollable { "peach" } else { "overlay0" })),
            ),
        ])),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    if panel_mode {
        draw_commit_panel(frame, theme, panel_rect, true);
        let title_row = Rect::new(
            panel_rect.x + 2,
            panel_rect.y + 1,
            panel_rect.width.saturating_sub(4),
            1,
        );
        let note = if diff_lines.is_empty() {
            "没有 diff 喵~".to_string()
        } else {
            scroll_note.clone()
        };
        let note_width = format::text_width(&note) as u16;
        let title_room = title_row.width.saturating_sub(note_width + 2);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::CODE),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format::truncate("文件差异喵~", title_room as usize),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(title_row.x, title_row.y, title_room, 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&note, title_row.width as usize))
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color(if scrollable {
                    "peach"
                } else {
                    "overlay0"
                }))),
            Rect::new(title_row.x, title_row.y, title_row.width, 1),
        );
    }

    if diff_lines.is_empty() {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "这个文件没有可显示的 diff 喵~",
                body.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x, body.y, body.width, 1),
        );
        if body.height > 1 {
            frame.render_widget(
                Paragraph::new(format::truncate(
                    "可能是二进制、太大，或者被 GitHub 省略了。按 o 去网页看喵~",
                    body.width as usize,
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(body.x, body.y + 1, body.width, 1),
            );
        }
    } else {
        for (row, (line, color)) in diff_lines.iter().skip(scroll).take(rows).enumerate() {
            frame.render_widget(
                Paragraph::new(format::truncate(line, body.width as usize))
                    .style(Style::default().fg(*color)),
                Rect::new(body.x, body.y + row as u16, body.width, 1),
            );
        }
    }
}

fn draw_branches_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下分支页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和发行版详情同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title = format!("{} 分支喵~  {}", icons::BRANCH, app.branch_repo_label());
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：当前分支、统计、筛选和小抄喵~ ──────────
    let accent = theme.color("blue");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let current = app.context_branch();
    let indices = app.branch_indices();
    let total = app.branches.len();
    let protected = app.branches.iter().filter(|branch| branch.protected).count();
    let pill_text = format!("{} {total} 个分支", icons::BRANCH);
    let pill_width = format::text_width(&pill_text) + 2;
    let branch_budget = (hero_width as usize).saturating_sub(pill_width + 20).max(6);
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
    ];
    if current.trim().is_empty() {
        heading.push(Span::styled(
            "还没定位到当前分支喵~".to_string(),
            Style::default().fg(theme.color("overlay0")),
        ));
    } else {
        heading.push(release_badge(
            icons::CHECK,
            &format::truncate(&current, branch_budget),
            theme.color("green"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let mut stats = format!("{total} 个分支");
    if indices.len() != total {
        stats.push_str(&format!("  ·  {} 个匹配", indices.len()));
    }
    if protected > 0 {
        stats.push_str(&format!("  ·  {} {protected} 个受保护", icons::LOCK));
    }
    stats.push_str(&format!(
        "  ·  {} {}",
        icons::INFO,
        if current.trim().is_empty() {
            "挑一条分支 Enter 切过去".to_string()
        } else {
            format!("当前在 {}", format::truncate(&current, 20))
        }
    ));
    if app.branches_loading.is_some() {
        stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
        hits,
        &app.branch_filter,
        app.branch_filter_focus,
        app.hover.as_ref() == Some(&Action::FocusBranchFilter),
        Action::FocusBranchFilter,
        "按 / 搜分支名，Enter 离开搜索框喵~",
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑分支  ·  Enter 切换  ·  y 复制名  ·  o GitHub 树  ·  g/G 首尾喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：分支列表 + 分支详情喵~ ───────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let detail_width = if content.width >= 94 {
        (content.width * 2 / 5).max(34)
    } else {
        0
    };
    let gap = if detail_width > 0 { 2 } else { 0 };
    let list_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(detail_width + gap),
        content.height,
    );
    app.layout.list = list_rect;
    draw_branch_list_overlay(frame, app, theme, list_rect, hits, &current, &indices);
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_rect.width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_branch_detail_overlay(frame, app, theme, detail_rect, hits, &current);
    }
}

fn draw_branch_list_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    current: &str,
    indices: &[usize],
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::BRANCH),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                "分支列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 个喵~ ", app.branches.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    app.branch_viewport = body.height.max(1) as usize;
    let max_offset = indices.len().saturating_sub(app.branch_viewport.max(1));
    app.branch_offset = app.branch_offset.min(max_offset);
    if indices.is_empty() {
        let (title, detail) = if app.branches_loading.is_some() {
            ("分支还没到喵~", "人家正在取分支列表喵~...")
        } else if !app.branch_filter.value.trim().is_empty() {
            ("没有匹配的分支喵~", "换个关键词，或者按 Esc 退出搜索喵~")
        } else {
            ("分支还没到喵~", "按 r 再刷新一下嘛喵~")
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }
    for (row, index) in indices
        .iter()
        .skip(app.branch_offset)
        .take(app.branch_viewport)
        .enumerate()
    {
        let position = app.branch_offset + row;
        let branch = &app.branches[*index];
        let item = Rect::new(body.x, body.y + row as u16, body.width, 1);
        let selected = position == app.branch_selected;
        let active = branch.name == current;
        let hovered = matches!(
            app.hover.as_ref(),
            Some(Action::ChooseBranch(name)) if name == &branch.name
        );
        if selected || active || hovered {
            fill(
                frame,
                item,
                if selected || hovered {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
            fill(
                frame,
                Rect::new(item.x, item.y, 1, 1),
                theme.color(if active { "green" } else { "blue" }),
            );
        }
        let prefix_style = Style::default().fg(if active || selected {
            theme.color("overlay1")
        } else {
            theme.color("overlay0")
        });
        let tail_style = if active {
            Style::default()
                .fg(theme.color("green"))
                .add_modifier(Modifier::BOLD)
        } else if selected {
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext1"))
        };
        let sha: String = branch.commit.sha.chars().take(7).collect();
        let right = if branch.protected {
            format!("{} {sha}", icons::LOCK)
        } else {
            sha
        };
        let right_width = format::text_width(&right) as u16 + 1;
        let shown = format::truncate(
            &branch.name,
            item.width.saturating_sub(right_width + 5) as usize,
        );
        let mut line = vec![Span::styled(
            format!("{} ", if active { icons::CHECK } else { icons::BRANCH }),
            Style::default().fg(if active {
                theme.color("green")
            } else {
                theme.color("blue")
            }),
        )];
        if let Some((prefix, tail)) = shown.rsplit_once('/') {
            line.push(Span::styled(format!("{prefix}/"), prefix_style));
            line.push(Span::styled(tail.to_string(), tail_style));
        } else {
            line.push(Span::styled(shown, tail_style));
        }
        frame.render_widget(
            Paragraph::new(Line::from(line)),
            Rect::new(
                item.x + 2,
                item.y,
                item.width.saturating_sub(right_width + 3),
                1,
            ),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(Style::default().fg(if branch.protected {
                    theme.color("peach")
                } else {
                    theme.color("overlay0")
                })),
            Rect::new(item.x, item.y, item.width.saturating_sub(1), 1),
        );
        register(hits, item, Action::ChooseBranch(branch.name.clone()));
    }
}

fn draw_branch_detail_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    current: &str,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "分支详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let Some(branch) = app.selected_branch() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一个分支看看喵~",
            "点左边列表，人家就把分支信息摆在这里喵~",
        );
        return;
    };
    let active = branch.name == current;
    let sha: String = branch.commit.sha.chars().take(7).collect();
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", if active { icons::CHECK } else { icons::BRANCH }),
                Style::default().fg(if active {
                    theme.color("green")
                } else {
                    theme.color("blue")
                }),
            ),
            Span::styled(
                format::truncate(&branch.name, inner.width as usize - 2),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let state = if active {
        "当前就在这条分支上喵~"
    } else {
        "按 Enter 切过去喵~"
    };
    frame.render_widget(
        Paragraph::new(format!("{} commit {sha}  ·  {state}", icons::COMMIT))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    if inner.height > 5 {
        let guard = if branch.protected {
            format!("{} 受保护分支，推之前会多检查一下喵~", icons::LOCK)
        } else {
            format!("{} 普通分支，可以放心 push 喵~", icons::BRANCH)
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&guard, inner.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, inner.y + 2, inner.width, 1),
        );
    }
    let mut button_x = inner.x;
    let mut y = inner.y + 4;
    let buttons = [
        (
            icons::label(icons::CHECK, "切到这边喵~"),
            Action::ChooseBranch(branch.name.clone()),
            true,
        ),
        (
            icons::label(icons::COPY, "复制名喵~"),
            Action::CopyBranchName,
            false,
        ),
        (
            icons::label(icons::EXTERNAL, "GitHub 树喵~"),
            Action::OpenBranchTree,
            false,
        ),
    ];
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if button_x + width > inner.x + inner.width {
            button_x = inner.x;
            y += 1;
            if y >= inner.y + inner.height {
                break;
            }
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, y, width, 1),
            &label,
            action,
            primary,
        );
        button_x += width + 1;
    }
    if y + 2 < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "Enter 切换 · y 复制名 · o GitHub 树 · / 搜索喵~",
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y + 2, inner.width, 1),
        );
    }
}

fn draw_forks_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下 Fork 页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和发行版详情同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title = format!("{} Fork 喵~  {}", icons::FORK, app.forks_repo_label());
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：Fork 统计和小抄喵~ ────────────────
    let total = app
        .forks_repo
        .as_ref()
        .map(|repo| repo.forks_count)
        .unwrap_or(0);
    let accent = theme.color("mauve");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 5);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let loaded = app.forks.len();
    let pill_text = format!("{} {loaded} 个 Fork", icons::FORK);
    let pill_width = format::text_width(&pill_text) + 2;
    let badge_budget = (hero_width as usize).saturating_sub(pill_width + 8).max(6);
    let mut heading = vec![Span::styled(
        format!(" {pill_text} "),
        Style::default()
            .bg(accent)
            .fg(theme.on_accent())
            .add_modifier(Modifier::BOLD),
    )];
    if total > 0 {
        heading.push(Span::raw("  "));
        heading.push(release_badge(
            icons::FORK,
            &format::truncate(&format!("仓库共有 {total} 个 Fork"), badge_budget),
            theme.color("mauve"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let mut stats = format!("已加载 {loaded} 个");
    if total > 0 {
        stats.push_str(&format!("  ·  仓库共有 {total} 个"));
    }
    stats.push_str("  ·  每次抓 50 个，滚到底自动接着抓");
    if app
        .forks_loading
        .as_ref()
        .is_some_and(|(_, page)| *page > 1)
    {
        stats.push_str(&format!("  ·  {} 接着抓", app.spinner()));
    }
    if let Some(fetched) = app.forks_fetched_at {
        stats.push_str(&format!(
            "  ·  同步于 {}",
            format::relative_epoch(fetched, crate::cache::now_epoch())
        ));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑 Fork  ·  Enter 打开仓库  ·  o 浏览器  ·  y 复制地址  ·  r 刷新喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
    );

    // ── 左右圆角面板：Fork 列表 + Fork 详情喵~ ───────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let detail_width = if content.width >= 94 {
        (content.width * 2 / 5).max(34)
    } else {
        0
    };
    let gap = if detail_width > 0 { 2 } else { 0 };
    let list_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(detail_width + gap),
        content.height,
    );
    app.layout.list = list_rect;
    draw_fork_list(frame, app, theme, list_rect, hits);
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_rect.width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_fork_detail(frame, app, theme, detail_rect, hits);
    }
}

fn draw_fork_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < CARD_HEIGHT + 2 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::FORK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "Fork 列表喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 个喵~ ", app.forks.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let status_height = if body.height > CARD_HEIGHT + 2 { 1 } else { 0 };
    let body = Rect::new(
        body.x,
        body.y,
        body.width,
        body.height.saturating_sub(status_height + u16::from(status_height > 0)),
    );
    let status = Rect::new(
        body.x,
        body.y + body.height + u16::from(status_height > 0),
        body.width,
        status_height,
    );
    let viewport = (body.height / CARD_STEP).max(1) as usize;
    app.forks_viewport = viewport;

    if app.forks.is_empty() {
        let (title, detail) = if app.forks_loading.is_some() {
            ("人家正在数 Fork 喵~...", "第一次同步要等一小会儿哦喵~")
        } else if let Some(error) = app.forks_error.as_deref() {
            ("Fork 没接上喵~", error)
        } else {
            (
                "这个仓库还没有 Fork 喵~",
                "按 r 刷新看看，或者去 GitHub 看看嘛喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
    } else {
        let page = (app.forks_selected / viewport).min((app.forks.len() - 1) / viewport);
        let start = page * viewport;
        let hovered = app.hover.clone();
        for (row, index) in (start..app.forks.len()).take(viewport).enumerate() {
            let card = Rect::new(
                body.x,
                body.y + row as u16 * CARD_STEP,
                body.width.saturating_sub(1),
                CARD_HEIGHT,
            );
            if card.y + CARD_HEIGHT > body.y + body.height {
                break;
            }
            let fork = app.forks[index].clone();
            let action = Action::SelectFork(index);
            let is_selected = index == app.forks_selected;
            let is_hovered = hovered.as_ref() == Some(&action);
            let owner_action = Action::OpenProfile(fork.owner_name().to_string());
            let owner_hovered = hovered.as_ref() == Some(&owner_action);
            register(hits, card, action);
            draw_repo_card(
                frame,
                theme,
                card,
                &fork,
                is_selected,
                is_hovered,
                owner_hovered,
                false,
                app.config.language_icons,
                hits,
            );
        }
        if app.forks.len() > viewport {
            let scroll_rect = Rect::new(
                body.x + body.width.saturating_sub(1),
                body.y,
                1,
                body.height,
            );
            let track = Style::default().fg(theme.color("surface0"));
            for y in 0..scroll_rect.height {
                frame.render_widget(
                    Paragraph::new("|").style(track),
                    Rect::new(scroll_rect.x, scroll_rect.y + y, 1, 1),
                );
            }
            let ratio = viewport as f32 / app.forks.len() as f32;
            let thumb = ((scroll_rect.height as f32 * ratio).round() as u16).max(1);
            let progress = if app.forks.len() > viewport {
                start as f32 / (app.forks.len() - viewport) as f32
            } else {
                0.0
            };
            let thumb_y =
                ((scroll_rect.height.saturating_sub(thumb)) as f32 * progress).round() as u16;
            for y in 0..thumb {
                if thumb_y + y >= scroll_rect.height {
                    break;
                }
                frame.render_widget(
                    Paragraph::new("|").style(Style::default().fg(theme.color("blue"))),
                    Rect::new(scroll_rect.x, scroll_rect.y + thumb_y + y, 1, 1),
                );
            }
        }
    }

    if status.height == 0 {
        return;
    }
    let (text, color) = if app
        .forks_loading
        .as_ref()
        .is_some_and(|(_, page)| *page > 1)
    {
        (
            format!("{} 正在接下面 50 个喵~...", app.spinner()),
            theme.color("blue"),
        )
    } else if let Some(error) = app.forks_error.as_deref() {
        (
            format!(
                "{} {}",
                icons::WARNING,
                format::truncate(error, status.width as usize)
            ),
            theme.color("red"),
        )
    } else if !app.forks_has_more && !app.forks.is_empty() {
        (
            "到底啦，没有更多 Fork 了喵~".to_string(),
            theme.color("overlay0"),
        )
    } else if app.forks.is_empty() {
        (String::new(), theme.color("overlay0"))
    } else {
        (
            "往下滚到最底下，人家会再抓 50 个喵~".to_string(),
            theme.color("overlay0"),
        )
    };
    if !text.is_empty() {
        frame.render_widget(
            Paragraph::new(format::truncate(&text, status.width as usize))
                .style(Style::default().fg(color)),
            status,
        );
    }
}

fn draw_fork_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "Fork 详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let Some(fork) = app.selected_fork() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一个 Fork 看看喵~",
            "点左边列表，人家就把这个小仓库摆在这里喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::FORK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                format::truncate(&fork.display_full_name(), inner.width as usize - 2),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let meta = format!(
        "{} {} 星  ·  {} {}  ·  {} {}",
        icons::STAR,
        fork.stargazers_count,
        icons::FORK,
        fork.forks_count,
        icons::CODE,
        language_text(fork.language_label(), app.config.language_icons),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} 更新于 {}",
                icons::CLOCK,
                format::relative_time(fork.updated_at())
            ),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let desc = format::truncate(
        &format::clean_text(fork.description_text()),
        inner.width as usize,
    );
    frame.render_widget(
        Paragraph::new(desc).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 4, inner.width, 1),
    );
    let mut button_x = inner.x;
    let mut y = inner.y + 6;
    let buttons = [
        (
            icons::label(icons::REPO, "打开仓库喵~"),
            Action::OpenFork,
            true,
        ),
        (
            icons::label(icons::EXTERNAL, "去 GitHub 喵~"),
            Action::OpenForkBrowser,
            false,
        ),
        (
            icons::label(icons::COPY, "复制地址喵~"),
            Action::CopyForkClone,
            false,
        ),
    ];
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if button_x + width > inner.x + inner.width {
            button_x = inner.x;
            y += 1;
            if y >= inner.y + inner.height {
                break;
            }
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, y, width, 1),
            &label,
            action,
            primary,
        );
        button_x += width + 1;
    }
    if y + 2 < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "Enter 打开仓库 · o 浏览器 · y 复制克隆地址 · r 刷新喵~",
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y + 2, inner.width, 1),
        );
    }
}

fn draw_actions_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 13 || inner.width < 40 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下工作流页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、运行工作流、刷新喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let mut title_right = refresh_x;
    let run_label = icons::label(icons::PLAY, "运行工作流喵~");
    let run_width = format::text_width(&run_label) as u16 + 4;
    if refresh_x > inner.x + back_width + run_width + 8 {
        let run_x = refresh_x - run_width - 1;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(run_x, inner.y, run_width, 1),
            &run_label,
            Action::OpenWorkflowRunner,
            true,
        );
        title_right = run_x;
    }
    let repo = app
        .action_repo
        .clone()
        .unwrap_or_else(|| "还没有选仓库".to_string());
    let title = format!("{} 工作流喵~  {repo}", icons::COGS);
    let title_width = title_right.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：统计、操作和一眼小抄喵~ ───────────────
    let accent = theme.color("blue");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let total = app.action_runs.len();
    let count_of = |needle: &str| {
        app.action_runs
            .iter()
            .filter(|run| run.conclusion.as_deref() == Some(needle))
            .count()
    };
    let ok = count_of("success");
    let bad = count_of("failure");
    let cancelled = count_of("cancelled");
    let running = app
        .action_runs
        .iter()
        .filter(|run| run.status != "completed")
        .count();
    let latest = app
        .action_runs
        .first()
        .map(|run| format::relative_time(&run.created_at))
        .unwrap_or_else(|| "还没跑过喵~".to_string());

    let pill_text = format!("{} 运行记录", icons::COGS);
    let pill_width = format::text_width(&pill_text) + 2;
    let headline_budget = (hero_width as usize).saturating_sub(pill_width + 8).max(8);
    let headline = app
        .action_runs
        .first()
        .map(|run| {
            format::truncate(
                &format!(
                    "#{} {}",
                    run.run_number,
                    format::clean_text(run.title())
                ),
                headline_budget,
            )
        })
        .unwrap_or_else(|| "还没有运行记录喵~".to_string());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {pill_text} "),
                Style::default()
                    .bg(accent)
                    .fg(theme.on_accent())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                headline,
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let mut stats = format!("{total} 条运行");
    if ok > 0 {
        stats.push_str(&format!("  ·  {} {ok} 成功", icons::CHECK_CIRCLE));
    }
    if bad > 0 {
        stats.push_str(&format!("  ·  {} {bad} 失败", icons::X_CIRCLE));
    }
    if running > 0 {
        stats.push_str(&format!("  ·  {} {running} 进行中", icons::CLOCK));
    }
    if cancelled > 0 {
        stats.push_str(&format!("  ·  {cancelled} 取消"));
    }
    stats.push_str(&format!("  ·  {} 最近 {latest}", icons::INFO));
    if app.action_runs_loading {
        stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    // 第三行：重跑 / 取消 / 去 GitHub 按钮喵~
    let mut button_x = hero_x;
    let rerun_label = icons::label(icons::PLAY, "重跑喵~");
    let rerun_width = format::text_width(&rerun_label) as u16 + 4;
    if button_x + rerun_width <= hero_x + hero_width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, hero.y + 3, rerun_width, 1),
            &rerun_label,
            Action::RerunActionRun,
            false,
        );
        button_x += rerun_width + 1;
    }
    let cancel_label = icons::label(icons::X_CIRCLE, "取消喵~");
    let cancel_width = format::text_width(&cancel_label) as u16 + 4;
    if button_x + cancel_width <= hero_x + hero_width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, hero.y + 3, cancel_width, 1),
            &cancel_label,
            Action::CancelActionRun,
            false,
        );
        button_x += cancel_width + 1;
    }
    if let Some(run) = app.selected_action_run()
        && !run.html_url.is_empty()
    {
        let open_label = icons::label(icons::EXTERNAL, "去 GitHub喵~");
        let open_width = format::text_width(&open_label) as u16 + 4;
        if button_x + open_width <= hero_x + hero_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_x, hero.y + 3, open_width, 1),
                &open_label,
                Action::OpenExternal(run.html_url.clone()),
                false,
            );
        }
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑运行  ·  Enter 整屏详情  ·  R 重跑  ·  X 取消  ·  x 运行工作流  ·  o 浏览器喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：运行记录 + 任务与步骤喵~ ─────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let left_width = if content.width >= 96 {
        content.width * 2 / 5
    } else {
        content.width * 45 / 100
    };
    let left = Rect::new(content.x, content.y, left_width, content.height);
    let right = Rect::new(
        content.x + left_width + 2,
        content.y,
        content.width.saturating_sub(left_width + 2),
        content.height,
    );
    draw_action_runs_panel(frame, app, theme, left, hits);
    if right.width >= 20 {
        draw_action_jobs_panel(frame, app, theme, right, hits);
    }
}

fn draw_action_runs_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::COGS),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                "运行记录喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 条喵~ ", app.action_runs.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let body = block.inner(area);
    let body = Rect::new(
        body.x + 1,
        body.y,
        body.width.saturating_sub(2),
        body.height,
    );
    if body.height < 2 {
        return;
    }
    if app.action_runs.is_empty() {
        let (title, detail) = if app.action_runs_loading {
            ("人家正在翻工作流记录喵~...", "第一次同步要等一小会儿哦喵~")
        } else {
            (
                "还没有运行记录喵~",
                "这个仓库还没跑过 Actions，或者人家没权限看喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }

    let rows = (body.height / 2).max(1) as usize;
    let selected = app.action_selected.min(app.action_runs.len() - 1);
    app.action_selected = selected;
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(app.action_runs.len());
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= body.y + body.height {
            break;
        }
        let rect = Rect::new(body.x, y, body.width, 2);
        let run = &app.action_runs[index];
        let (icon, color) = workflow_status_icon(&run.status, run.conclusion.as_deref());
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
            // 竖条和图标之间留一格，和议题列表一个规矩喵~
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color(color),
            );
        } else if app.hover.as_ref() == Some(&Action::SelectActionRun(index)) {
            fill(frame, rect, theme.color("surface1"));
        }
        let title_width = body.width.saturating_sub(8) as usize;
        let title = Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(theme.color(color))),
            Span::styled(
                format!("#{} ", run.run_number),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format::truncate(&format::clean_text(run.title()), title_width),
                Style::default().fg(theme.color("text")),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(title),
            Rect::new(body.x + 2, y, body.width.saturating_sub(2), 1),
        );
        let event = if run.event.trim().is_empty() {
            "手动"
        } else {
            run.event.as_str()
        };
        let branch = if run.branch().is_empty() {
            "无分支"
        } else {
            run.branch()
        };
        let meta = format!(
            "{} · {} · {} · {}",
            format::clean_text(event),
            format::clean_text(branch),
            run.status_label(),
            format::relative_time(&run.created_at)
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &meta,
                body.width.saturating_sub(2) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x + 2, y + 1, body.width.saturating_sub(2), 1),
        );
        register(hits, rect, Action::SelectActionRun(index));
    }
}

fn draw_action_jobs_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let selected_run = app.selected_action_run();
    let mut title = vec![
        Span::styled(
            format!(" {} ", icons::CODE),
            Style::default().fg(theme.color("mauve")),
        ),
        Span::styled(
            "任务与步骤喵~",
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if let Some(run) = selected_run.as_ref() {
        title.push(Span::styled(
            format!(
                " #{} {} ",
                run.run_number,
                format::truncate(&format::clean_text(run.title()), 24)
            ),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(title));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if body.height < 2 {
        return;
    }
    let Some(run) = selected_run else {
        draw_center_message(
            frame,
            theme,
            body,
            "先在左边挑一条运行记录喵~",
            "挑好之后人家会把任务和步骤列出来喵~",
        );
        return;
    };
    if app.action_jobs.is_empty() {
        let (title, detail) = if app.action_jobs_loading == Some(run.id) {
            ("人家正在读任务详情喵~...", "任务多的时候要等一小会儿哦喵~")
        } else {
            (
                "还没有任务详情喵~",
                "这条运行可能还在排队，或者接口没给任务喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut actions: Vec<(usize, Action)> = Vec::new();
    for job in &app.action_jobs {
        let (icon, color) = workflow_status_icon(&job.status, job.conclusion.as_deref());
        let duration = job
            .duration_label()
            .unwrap_or_else(|| "未开始".to_string());
        let name = format::truncate(
            &format::clean_text(&job.name),
            body.width.saturating_sub(20) as usize,
        );
        lines.push(Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(theme.color(color))),
            Span::styled(name, Style::default().fg(theme.color("text"))),
            Span::styled(
                format!("  {}  {}", job.status_label(), duration),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
        if !job.html_url.is_empty() {
            actions.push((lines.len() - 1, Action::OpenExternal(job.html_url.clone())));
        }
        for step in &job.steps {
            let (step_icon, step_color) =
                workflow_status_icon(&step.status, step.conclusion.as_deref());
            lines.push(Line::from(vec![
                Span::styled(
                    format!("  {step_icon} "),
                    Style::default().fg(theme.color(step_color)),
                ),
                Span::styled(
                    format::truncate(
                        &format::clean_text(&step.name),
                        body.width.saturating_sub(16) as usize,
                    ),
                    Style::default().fg(theme.color("subtext0")),
                ),
                Span::styled(
                    format!("  {}", step.status_label()),
                    Style::default().fg(theme.color("overlay0")),
                ),
            ]));
        }
        lines.push(Line::default());
    }
    lines.push(Line::from(Span::styled(
        "点任务行或按 Enter 看整屏详情，再 Enter 读日志喵~",
        Style::default().fg(theme.color("overlay0")),
    )));
    app.action_jobs_scroll_max = lines.len().saturating_sub(body.height as usize) as u16;
    app.action_jobs_scroll = app.action_jobs_scroll.min(app.action_jobs_scroll_max);
    render_scrolled(
        frame,
        body,
        lines,
        actions,
        app.action_jobs_scroll,
        theme,
        hits,
        app.hover.as_ref(),
    );
}

/// 运行详情页：发行版详情同款——圆角 hero 卡片 + 左右圆角面板喵~
fn draw_action_run_detail_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下运行详情喵~",
        );
        return;
    }
    let Some(run) = app.action_run_detail.clone() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有正在看的运行喵~",
            "回工作流页挑一条运行记录喵~",
        );
        return;
    };

    // 选中任务夹紧，刷新后不越界喵~
    if app.action_jobs.is_empty() {
        app.action_detail_job = 0;
    } else {
        app.action_detail_job = app.action_detail_job.min(app.action_jobs.len() - 1);
    }

    // ── 顶栏：返回、标题、刷新喵~ ───────────────────────────
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let repo = app.action_repo.clone().unwrap_or_default();
    let title = format!(
        "{} 运行详情喵~  {}  #{}",
        icons::SPARKLE,
        repo,
        run.run_number
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── 状态色板和统计喵~ ────────────────────────────────
    let (status_icon, status_color_key) =
        workflow_status_icon(&run.status, run.conclusion.as_deref());
    let accent = theme.color(status_color_key);
    let running = run.status != "completed";
    let duration = if run.status == "completed" {
        run.run_started_at
            .as_deref()
            .and_then(|start| format::duration_label(start, Some(run.updated_at.as_str())))
            .unwrap_or_else(|| "--".to_string())
    } else {
        format::duration_label(
            run.run_started_at.as_deref().unwrap_or(&run.created_at),
            None,
        )
        .unwrap_or_else(|| "--".to_string())
    };
    // 从创建到真正开跑的小等待时光喵~
    let queue = run
        .run_started_at
        .as_deref()
        .and_then(|start| format::duration_label(&run.created_at, Some(start)));
    let started_clock = run
        .run_started_at
        .as_deref()
        .and_then(format::clock_label);

    // ── Hero 圆角卡片：状态、标题、元信息、按钮喵~ ───────────
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    // 第一行：状态 pill + 标题 + 分支 / 事件徽章
    let pill_text = format!("{status_icon} {}", run.status_label());
    let pill_width = format::text_width(&pill_text) + 2;
    let branch_text = format::truncate(&format::clean_text(run.branch()), 14);
    let event_text = format::truncate(&format::clean_text(&run.event), 10);
    let branch_width = if branch_text.is_empty() {
        0
    } else {
        2 + format::text_width(icons::BRANCH) + 1 + format::text_width(&branch_text)
    };
    let event_width = if event_text.is_empty() {
        0
    } else {
        2 + format::text_width(icons::PLAY) + 1 + format::text_width(&event_text)
    };
    let title_budget = (hero_width as usize)
        .saturating_sub(pill_width + 2 + branch_width + event_width + 2)
        .max(4);
    let run_title = format::truncate(&format::clean_text(run.title()), title_budget);
    let mut heading: Vec<Span> = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            run_title,
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if !branch_text.is_empty() {
        heading.push(release_badge(
            icons::BRANCH,
            &branch_text,
            theme.color("peach"),
        ));
    }
    if !event_text.is_empty() {
        heading.push(release_badge(icons::PLAY, &event_text, theme.color("mauve")));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    // 第二行：仓库、工作流、用时、触发人、创建时间
    let actor = run
        .actor
        .as_ref()
        .map(|actor| actor.login.trim())
        .filter(|login| !login.is_empty())
        .unwrap_or("未知");
    let mut stats = format!(
        "{} {}  ·  #{} {}  ·  {} 跑 {}  ·  {} 排队 {}  ·  {} {}",
        icons::REPO,
        repo,
        run.run_number,
        format::clean_text(run.workflow_name()),
        icons::PLAY,
        duration,
        icons::CLOCK,
        queue.unwrap_or_else(|| "--".to_string()),
        icons::USER,
        actor,
    );
    if let Some(clock) = started_clock {
        stats.push_str(&format!("  ·  {} {clock} 开始", icons::CLOCK));
    }
    stats.push_str(&format!(
        "  ·  {} {} 创建",
        icons::INFO,
        format::relative_time(&run.created_at)
    ));
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    // 第三行：重跑 / 取消 / 去 GitHub 按钮
    let mut button_x = hero_x;
    let rerun_label = icons::label(icons::PLAY, "重跑喵~");
    let rerun_width = format::text_width(&rerun_label) as u16 + 4;
    if button_x + rerun_width <= hero_x + hero_width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, hero.y + 3, rerun_width, 1),
            &rerun_label,
            Action::RerunActionRun,
            true,
        );
        button_x += rerun_width + 1;
    }
    if running {
        let cancel_label = icons::label(icons::X_CIRCLE, "取消喵~");
        let cancel_width = format::text_width(&cancel_label) as u16 + 4;
        if button_x + cancel_width <= hero_x + hero_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_x, hero.y + 3, cancel_width, 1),
                &cancel_label,
                Action::CancelActionRun,
                false,
            );
            button_x += cancel_width + 1;
        }
    }
    if !run.html_url.is_empty() {
        let open_label = icons::label(icons::EXTERNAL, "去 GitHub喵~");
        let open_width = format::text_width(&open_label) as u16 + 4;
        if button_x + open_width <= hero_x + hero_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_x, hero.y + 3, open_width, 1),
                &open_label,
                Action::OpenExternal(run.html_url.clone()),
                false,
            );
        }
    }

    // 第四行：小抄
    let hint = format!(
        "{} Tab 换面板  ·  Enter 看日志  ·  d 下载产物  ·  O 任务网页  ·  R 重跑{}",
        icons::INFO,
        if running { "  ·  X 取消" } else { "" }
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&hint, hero_width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右分栏：任务卡片 + 步骤卡片喵~ ────────────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let left_width = if content.width >= 96 {
        content.width * 2 / 5
    } else {
        content.width * 45 / 100
    };
    let left = Rect::new(content.x, content.y, left_width, content.height);
    let right = Rect::new(
        content.x + left_width + 2,
        content.y,
        content.width.saturating_sub(left_width + 2),
        content.height,
    );

    // 先拷一份任务列表，后面画产物面板要可变借用 app 喵~
    let jobs = app.action_jobs.clone();
    let ok_jobs = jobs
        .iter()
        .filter(|job| job.conclusion.as_deref() == Some("success"))
        .count();
    let bad_jobs = jobs
        .iter()
        .filter(|job| {
            matches!(
                job.conclusion.as_deref(),
                Some("failure" | "timed_out" | "cancelled" | "startup_failure" | "action_required")
            )
        })
        .count();

    let jobs_loading = app.action_jobs_loading == Some(run.id);
    let mut jobs_note = format!(" {} 个 · 成功 {} · 失败 {} ", jobs.len(), ok_jobs, bad_jobs);
    if jobs_loading && !jobs.is_empty() {
        jobs_note.push_str(&format!("· {} 刷新中 ", app.spinner()));
    }
    let jobs_focused = app.action_detail_focus == ActionDetailFocus::Jobs;
    let jobs_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color(if jobs_focused {
            "mauve"
        } else {
            "surface1"
        })))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::CODE),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "任务喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(jobs_note, Style::default().fg(theme.color("overlay0"))),
        ]));
    frame.render_widget(jobs_block.clone(), left);
    let jobs_inner = jobs_block.inner(left);
    app.layout.detail = left;
    if jobs_inner.height < 2 {
        return;
    }
    let jobs_footer_y = jobs_inner.y + jobs_inner.height - 1;
    let jobs_rect = Rect::new(
        jobs_inner.x,
        jobs_inner.y,
        jobs_inner.width,
        jobs_inner.height.saturating_sub(1),
    );

    if jobs.is_empty() {
        if jobs_loading {
            draw_center_message(
                frame,
                theme,
                jobs_rect,
                "人家正在读任务和步骤喵~...",
                "运行详情马上就好喵~",
            );
        } else {
            draw_center_message(
                frame,
                theme,
                jobs_rect,
                "还没有任务详情喵~",
                "这条运行可能还在排队，或者接口没给任务喵~",
            );
        }
        app.action_detail_scroll = 0;
        app.action_detail_scroll_max = 0;
    }

    let selected_index = app.action_detail_job;
    let rows = (jobs_rect.height as usize / 2).max(1);
    let start = if jobs.is_empty() {
        0
    } else {
        selected_index
            .saturating_sub(rows.saturating_sub(1))
            .min(jobs.len().saturating_sub(rows))
    };
    let end = (start + rows).min(jobs.len());
    for (offset, index) in (start..end).enumerate() {
        let job = &jobs[index];
        let y = jobs_rect.y + offset as u16 * 2;
        let rect = Rect::new(jobs_rect.x, y, jobs_rect.width, 2);
        let action = Action::SelectActionJob(index);
        let selected = index == selected_index;
        let hovered = app.hover.as_ref() == Some(&action);
        let (job_icon, job_color_key) =
            workflow_status_icon(&job.status, job.conclusion.as_deref());
        let job_color = theme.color(job_color_key);
        fill(
            frame,
            rect,
            if selected || hovered {
                theme.color("surface1")
            } else {
                theme.color("surface0")
            },
        );
        fill(
            frame,
            Rect::new(rect.x, rect.y, 1, 2),
            if selected {
                job_color
            } else {
                theme.color("surface2")
            },
        );
        let right_text = job.status_label();
        let right_width = (format::text_width(right_text) + 2) as u16;
        let name_width = rect.width.saturating_sub(6 + right_width) as usize;
        let clean_name = format::clean_text(&job.name);
        let name = format::truncate(&clean_name, name_width);
        let name_style = Style::default().fg(theme.color("text"));
        let name_style = if selected {
            name_style.add_modifier(Modifier::BOLD)
        } else {
            name_style
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{job_icon} "), Style::default().fg(job_color)),
                Span::styled(name, name_style),
            ])),
            Rect::new(rect.x + 2, y, rect.width.saturating_sub(3), 1),
        );
        frame.render_widget(
            Paragraph::new(right_text.to_string())
                .alignment(Alignment::Right)
                .style(
                    Style::default()
                        .fg(job_color)
                        .add_modifier(Modifier::BOLD),
                ),
            Rect::new(rect.x, y, rect.width.saturating_sub(2), 1),
        );
        let done_steps = job.steps.iter().filter(|step| step.finished()).count();
        let job_duration = job
            .duration_label()
            .unwrap_or_else(|| "未开始".to_string());
        // 卡片第二行塞下步骤进度、跑步时长和 runner 喵~
        let detail = format!(
            "{} 步 {}/{} · {} · {}",
            job.steps.len(),
            done_steps,
            job.steps.len(),
            job_duration,
            job.runner_label()
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &detail,
                rect.width.saturating_sub(3) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x + 2, y + 1, rect.width.saturating_sub(3), 1),
        );
        register(hits, rect, action);
    }
    if !jobs.is_empty() {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "j/k 挑任务 · Tab 换面板喵~",
                jobs_inner.width as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(jobs_inner.x, jobs_footer_y, jobs_inner.width, 1),
        );
    }

    if right.width < 12 {
        return;
    }
    // 右栏再切成上步骤、下产物，产物少的时候就不占地方喵~
    let wanted = (app.action_artifacts.len().max(1) as u16 + 4).clamp(5, 8);
    let artifacts_h = if right.height >= 15 {
        wanted.min(right.height / 2)
    } else {
        0
    };
    let (right, artifacts_rect) = if artifacts_h > 0 {
        (
            Rect::new(
                right.x,
                right.y,
                right.width,
                right.height.saturating_sub(artifacts_h + 1),
            ),
            Some(Rect::new(
                right.x,
                right.y + right.height.saturating_sub(artifacts_h),
                right.width,
                artifacts_h,
            )),
        )
    } else {
        (right, None)
    };
    // 产物面板先画，后面步骤翻不出东西也不影响它喵~
    if let Some(artifacts_rect) = artifacts_rect {
        draw_action_artifacts_panel(frame, app, theme, artifacts_rect, hits);
    }
    let Some(job) = jobs.get(selected_index).cloned() else {
        return;
    };
    let job_title = format::truncate(&format::clean_text(&job.name), 24);
    let steps_focused = app.action_detail_focus == ActionDetailFocus::Steps;
    let steps_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color(if steps_focused {
            "mauve"
        } else {
            "surface1"
        })))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::CHECK_SQUARE),
                Style::default().fg(theme.color("green")),
            ),
            Span::styled(
                "步骤喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {job_title} "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(steps_block.clone(), right);
    let steps_inner = steps_block.inner(right);
    if steps_inner.height < 2 {
        return;
    }

    let compact = steps_inner.height < 5;
    let summary_y = steps_inner.y;
    let footer_y = steps_inner.y + steps_inner.height - 1;
    let cards_top = if compact {
        steps_inner.y
    } else {
        steps_inner.y + 2
    };
    let cards_bottom = if compact {
        steps_inner.y + steps_inner.height
    } else {
        footer_y
    };
    let cards_rect = Rect::new(
        steps_inner.x,
        cards_top,
        steps_inner.width,
        cards_bottom.saturating_sub(cards_top),
    );

    if !compact {
        let (job_icon, job_color_key) =
            workflow_status_icon(&job.status, job.conclusion.as_deref());
        let job_color = theme.color(job_color_key);
        let done_steps = job.steps.iter().filter(|step| step.finished()).count();
        let job_duration = job
            .duration_label()
            .unwrap_or_else(|| "未开始".to_string());
        let summary = format!(
            "{job_icon} {}  ·  {}/{} 步完成  ·  {job_duration}",
            job.status_label(),
            done_steps,
            job.steps.len()
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&summary, steps_inner.width as usize)).style(
                Style::default()
                    .fg(job_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(steps_inner.x, summary_y, steps_inner.width, 1),
        );
        // 第二行：runner、排队/跑步时长和步骤耗时总和喵~
        let step_time: i64 = job
            .steps
            .iter()
            .map(|step| {
                format::seconds_between(
                    step.started_at.as_deref(),
                    step.completed_at.as_deref(),
                )
                .unwrap_or(0)
            })
            .sum();
        let mut runner_line = format!(
            "{} {}  ·  排队 {}  ·  跑步 {}",
            icons::COGS,
            job.runner_label(),
            job.queue_label().unwrap_or_else(|| "--".to_string()),
            job_duration
        );
        if step_time > 0 {
            runner_line.push_str(&format!("  ·  步骤合计 {}", format::short_duration(step_time)));
        }
        frame.render_widget(
            Paragraph::new(format::truncate(&runner_line, steps_inner.width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(steps_inner.x, steps_inner.y + 1, steps_inner.width, 1),
        );
    }

    if job.steps.is_empty() {
        app.action_detail_scroll = 0;
        app.action_detail_scroll_max = 0;
        draw_center_message(
            frame,
            theme,
            cards_rect,
            "这个任务还没有步骤喵~",
            "可能还在排队，按 r 刷新看看喵~",
        );
        return;
    }
    if cards_rect.height < 2 {
        return;
    }

    let step_rows = (cards_rect.height as usize / 2).max(1);
    let step_max = job.steps.len().saturating_sub(step_rows);
    app.action_detail_scroll_max = step_max as u16;
    app.action_detail_scroll = app.action_detail_scroll.min(step_max as u16);
    let step_scroll = app.action_detail_scroll as usize;
    let bar_width = if step_max > 0 { 1 } else { 0 };
    let card_width = cards_rect.width.saturating_sub(bar_width);
    let step_end = (step_scroll + step_rows).min(job.steps.len());
    for (offset, step) in job.steps[step_scroll..step_end].iter().enumerate() {
        let y = cards_rect.y + offset as u16 * 2;
        let rect = Rect::new(cards_rect.x, y, card_width, 2);
        let action = Action::OpenActionJobLog;
        let hovered = app.hover.as_ref() == Some(&action);
        let (step_icon, step_color_key) =
            workflow_status_icon(&step.status, step.conclusion.as_deref());
        let step_color = theme.color(step_color_key);
        fill(
            frame,
            rect,
            if hovered {
                theme.color("surface1")
            } else {
                theme.color("surface0")
            },
        );
        fill(
            frame,
            Rect::new(rect.x, rect.y, 1, 2),
            theme.color("surface2"),
        );
        let right_text = step.status_label();
        let right_width = format::text_width(right_text) + 2;
        let number = format!("{}. ", step.number);
        let prefix_width = 2 + 2 + format::text_width(&number);
        let name_width = (rect.width as usize)
            .saturating_sub(prefix_width + right_width + 1);
        let step_name = format::truncate(&format::clean_text(&step.name), name_width);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{step_icon} "), Style::default().fg(step_color)),
                Span::styled(number, Style::default().fg(theme.color("overlay0"))),
                Span::styled(step_name, Style::default().fg(theme.color("text"))),
            ])),
            Rect::new(rect.x + 2, y, rect.width.saturating_sub(3), 1),
        );
        frame.render_widget(
            Paragraph::new(right_text.to_string())
                .alignment(Alignment::Right)
                .style(Style::default().fg(step_color).add_modifier(Modifier::BOLD)),
            Rect::new(rect.x, y, rect.width.saturating_sub(2), 1),
        );
        // 第二行：第几步、耗时、什么时候开始喵~
        let mut step_meta = format!("第 {} 步", step.number);
        if let Some(duration) = step.duration_label() {
            step_meta.push_str(&format!(" · 耗时 {duration}"));
        }
        if let Some(clock) = step.started_at.as_deref().and_then(format::clock_label) {
            step_meta.push_str(&format!(" · {clock} 开始"));
        }
        frame.render_widget(
            Paragraph::new(format::truncate(
                &step_meta,
                rect.width.saturating_sub(3) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x + 2, y + 1, rect.width.saturating_sub(3), 1),
        );
        register(hits, rect, action);
    }
    if step_max > 0 {
        let track = Rect::new(
            cards_rect.x + cards_rect.width - 1,
            cards_rect.y,
            1,
            cards_rect.height,
        );
        if !theme.transparent {
            fill(frame, track, theme.color("mantle"));
        }
        let thumb_h = ((cards_rect.height as usize * cards_rect.height as usize)
            / (cards_rect.height as usize + step_max))
            .max(1)
            .min(cards_rect.height as usize) as u16;
        let travel = cards_rect.height.saturating_sub(thumb_h) as usize;
        let thumb_y = if step_max > 0 {
            step_scroll * travel / step_max
        } else {
            0
        };
        fill(
            frame,
            Rect::new(track.x, cards_rect.y + thumb_y as u16, 1, thumb_h),
            theme.color("mauve"),
        );
    }
    if !compact {
        let footer = if step_max > 0 {
            "PgUp/PgDn 翻步骤 · Enter 看日志 · O 网页 · d 下载产物 · Tab 换面板喵~".to_string()
        } else {
            "Enter 看任务日志 · O 开任务网页 · d 下载产物 · Tab 换面板喵~".to_string()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&footer, steps_inner.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(steps_inner.x, footer_y, steps_inner.width, 1),
        );
    }
}

/// 构建产物面板：一次运行留下的小包裹，Enter 抱回家喵~
fn draw_action_artifacts_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 20 || area.height < 3 {
        return;
    }
    let focused = app.action_detail_focus == ActionDetailFocus::Artifacts;
    let total_size: u64 = app
        .action_artifacts
        .iter()
        .map(|artifact| artifact.size_in_bytes)
        .sum();
    let expired = app
        .action_artifacts
        .iter()
        .filter(|artifact| artifact.expired)
        .count();
    let artifacts_loading = app.action_artifacts_loading.is_some_and(|id| {
        app.action_artifacts_for == Some(id)
            || app
                .action_run_detail
                .as_ref()
                .is_some_and(|run| run.id == id)
    });
    let mut note = format!(
        "{} 个 · {} ",
        app.action_artifacts.len(),
        format::format_size(total_size)
    );
    if expired > 0 {
        note.push_str(&format!("· {expired} 个过期 "));
    }
    if artifacts_loading && !app.action_artifacts.is_empty() {
        note.push_str(&format!("· {} 刷新中 ", app.spinner()));
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color(if focused {
            "mauve"
        } else {
            "surface1"
        })))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::ARCHIVE),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                "构建产物喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(note, Style::default().fg(theme.color("overlay0"))),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    if inner.height == 0 {
        return;
    }

    if app.action_artifacts.is_empty() {
        let (title, detail) = if artifacts_loading {
            (
                format!("{} 人家正在数产物喵~...", app.spinner()).to_string(),
                "一次运行留下的包裹马上就到喵~",
            )
        } else {
            (
                "这次运行没有留下产物喵~".to_string(),
                "有些工作流本来就不上传产物，安安静静也挺好喵~",
            )
        };
        draw_center_message(frame, theme, inner, &title, detail);
        return;
    }

    // 选中的产物没过期，就给面板底部留一行小下载按钮喵~
    let download = app
        .action_artifacts
        .get(app.action_artifact_selected)
        .filter(|artifact| !artifact.expired && !artifact.archive_download_url.is_empty())
        .is_some()
        && inner.height >= 3;
    let list = if download {
        Rect::new(
            inner.x,
            inner.y,
            inner.width,
            inner.height.saturating_sub(1),
        )
    } else {
        inner
    };
    if download {
        let label = icons::label(icons::DOWNLOAD, "下载产物喵~");
        let width = format::text_width(&label) as u16 + 4;
        let button_y = inner.y + inner.height - 1;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x + inner.width.saturating_sub(width), button_y, width, 1),
            &label,
            Action::DownloadActionArtifact,
            true,
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                "Enter 也能下载喵~",
                inner.width.saturating_sub(width + 2) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, button_y, inner.width.saturating_sub(width + 1), 1),
        );
    }

    let rows = list.height as usize;
    let selected = app
        .action_artifact_selected
        .min(app.action_artifacts.len().saturating_sub(1));
    app.action_artifact_selected = selected;
    let start = selected.saturating_sub(rows.saturating_sub(1));
    let end = (start + rows).min(app.action_artifacts.len());
    for (offset, index) in (start..end).enumerate() {
        let artifact = &app.action_artifacts[index];
        let rect = Rect::new(list.x, list.y + offset as u16, list.width, 1);
        let action = Action::SelectActionArtifact(index);
        let hovered = app.hover.as_ref() == Some(&action);
        if index == selected {
            fill(
                frame,
                rect,
                theme.color(if focused { "surface1" } else { "surface0" }),
            );
        } else if hovered {
            fill(frame, rect, theme.color("surface0"));
        }
        let color = if artifact.expired {
            "overlay0"
        } else if index == selected && focused {
            "peach"
        } else {
            "subtext1"
        };
        let meta = format!(
            "{} · {}",
            format::format_size(artifact.size_in_bytes),
            artifact.expires_label()
        );
        let meta_width = format::text_width(&meta) as u16;
        let name_width = rect.width.saturating_sub(meta_width + 4).max(4);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::ARCHIVE),
                    Style::default().fg(theme.color(if artifact.expired {
                        "overlay0"
                    } else {
                        "peach"
                    })),
                ),
                Span::styled(
                    format::truncate(&format::clean_text(&artifact.name), name_width as usize),
                    Style::default().fg(theme.color(color)),
                ),
            ])),
            Rect::new(rect.x + 1, rect.y, name_width + 2, 1),
        );
        frame.render_widget(
            Paragraph::new(meta)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1),
        );
        register(hits, rect, action);
    }
}

/// 任务日志整屏页：和发行版详情同款顶栏 + hero 卡片 + 圆角正文面板喵~
fn draw_action_job_log_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 32 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摊得开日志喵~",
        );
        return;
    }
    let Some(job) = app.action_log_job.clone() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有正在看的日志喵~",
            "回运行详情挑一个任务嘛喵~",
        );
        return;
    };

    // ── 顶栏：返回、标题、重读 / 网页按钮喵~ ──────────────
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let reload_label = icons::label(icons::REFRESH, "重读喵~");
    let reload_width = format::text_width(&reload_label) as u16 + 4;
    let reload_x = inner.x + inner.width.saturating_sub(reload_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(reload_x, inner.y, reload_width, 1),
        &reload_label,
        Action::OpenActionJobLog,
        false,
    );
    let mut title_right = reload_x;
    if !job.html_url.is_empty() {
        let open_label = icons::label(icons::EXTERNAL, "网页喵~");
        let open_width = format::text_width(&open_label) as u16 + 4;
        if reload_x > inner.x + open_width + 12 {
            let open_x = reload_x - open_width - 1;
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(open_x, inner.y, open_width, 1),
                &open_label,
                Action::OpenExternal(job.html_url.clone()),
                true,
            );
            title_right = open_x;
        }
    }
    let title = format!(
        "{} 任务日志喵~  {}",
        icons::TERMINAL,
        format::truncate(&format::clean_text(&job.name), 40)
    );
    let title_width = title_right.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：状态、耗时、runner、搜索框喵~ ────────
    let (status_icon, status_color_key) =
        workflow_status_icon(&job.status, job.conclusion.as_deref());
    let accent = theme.color(status_color_key);
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 5);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let pill_text = format!("{status_icon} {}", job.status_label());
    let lines = app.action_log_line_count();
    let match_note = if app.action_log_search.value.trim().is_empty() {
        format!("{lines} 行")
    } else {
        format!(
            "{lines} 行 · 匹配 {} 条",
            app.action_log_matches.len()
        )
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {pill_text} "),
                Style::default()
                    .bg(accent)
                    .fg(theme.on_accent())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                format::clean_text(&job.name),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  {match_note} "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ])),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let runner_line = format!(
        "{} {}  ·  排队 {}  ·  跑步 {}",
        icons::COGS,
        job.runner_detail(),
        job.queue_label().unwrap_or_else(|| "--".to_string()),
        job.duration_label().unwrap_or_else(|| "未结束".to_string())
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&runner_line, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
        hits,
        &app.action_log_search,
        app.action_log_search_focus,
        app.hover.as_ref() == Some(&Action::FocusActionLogSearch),
        Action::FocusActionLogSearch,
        "按 / 搜日志关键词喵~",
    );

    // ── 日志正文：圆角面板 + 行号 + 关键字高亮喵~ ──────────
    let body_top = hero.y + hero.height + 1;
    let body = Rect::new(
        inner.x,
        body_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(body_top),
    );
    if body.height < 3 {
        return;
    }
    app.layout.detail = body;
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::TERMINAL),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "输出喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    " {} 行 · {} ",
                    lines,
                    if app.action_log_loading.is_some() {
                        format!("{} 正在取", app.spinner())
                    } else if app.action_log_error.is_some() {
                        "没拿到喵".to_string()
                    } else {
                        "读好啦".to_string()
                    }
                ),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), body);
    let text_area = block.inner(body);
    if text_area.height < 2 {
        return;
    }
    let footer_y = text_area.y + text_area.height - 1;
    let view = Rect::new(
        text_area.x,
        text_area.y,
        text_area.width,
        text_area.height.saturating_sub(1),
    );

    if let Some(error) = app.action_log_error.clone() {
        draw_center_message(frame, theme, view, "日志没有拿到喵~", &error);
        return;
    }
    if app.action_log_text.is_empty() {
        let (title, detail) = if app.action_log_loading.is_some() {
            (
                format!("{} 人家正在把日志抱回来喵~...", app.spinner()).to_string(),
                "日志大了要等一下，别急喵~",
            )
        } else {
            (
                "这次任务没留下日志喵~".to_string(),
                "按 r 再要一次，或者按 o 去网页看喵~",
            )
        };
        draw_center_message(frame, theme, view, &title, &detail);
        return;
    }

    let all_lines: Vec<&str> = app.action_log_text.lines().collect();
    let rows = view.height as usize;
    app.action_log_view_rows = rows.max(1);
    app.action_log_scroll_max = all_lines.len().saturating_sub(rows) as u16;
    if app.action_log_scroll > app.action_log_scroll_max {
        app.action_log_scroll = app.action_log_scroll_max;
    }
    let scroll = app.action_log_scroll as usize;
    let query = app.action_log_search.value.trim().to_lowercase();
    let current_match_line = app
        .action_log_matches
        .get(app.action_log_match_index)
        .copied();
    let number_width = (all_lines.len().max(1).to_string().len() + 1) as u16;
    let bar_width = if app.action_log_scroll_max > 0 { 1 } else { 0 };
    let line_width = view.width.saturating_sub(number_width + bar_width);
    let scroll_x = app.action_log_scroll_x as usize;
    for (row, (index, raw)) in all_lines
        .iter()
        .enumerate()
        .skip(scroll)
        .take(rows)
        .enumerate()
    {
        let y = view.y + row as u16;
        let line_rect = Rect::new(view.x, y, view.width.saturating_sub(bar_width), 1);
        let is_current = current_match_line == Some(index);
        let matched = !query.is_empty() && raw.to_lowercase().contains(&query);
        if is_current {
            fill(frame, line_rect, theme.color("surface1"));
        } else if matched {
            fill(frame, line_rect, theme.color("surface0"));
        }
        let line_color = if is_current {
            "yellow"
        } else if matched {
            "peach"
        } else {
            "subtext0"
        };
        frame.render_widget(
            Paragraph::new(format!("{:>width$} ", index + 1, width = number_width as usize - 1))
                .style(Style::default().fg(theme.color("surface2"))),
            Rect::new(line_rect.x, y, number_width, 1),
        );
        let visible = if scroll_x > 0 {
            let chars: String = raw.chars().skip(scroll_x).collect();
            chars
        } else {
            (*raw).to_string()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &visible.replace('\t', "  "),
                line_width as usize,
            ))
            .style(Style::default().fg(theme.color(line_color))),
            Rect::new(line_rect.x + number_width, y, line_width, 1),
        );
    }
    if app.action_log_scroll_max > 0 {
        let track = Rect::new(
            view.x + view.width - 1,
            view.y,
            1,
            view.height,
        );
        if !theme.transparent {
            fill(frame, track, theme.color("mantle"));
        }
        let total = all_lines.len() as u16;
        let thumb_h = ((view.height as usize * view.height as usize)
            / (view.height as usize + app.action_log_scroll_max as usize))
            .max(1)
            .min(view.height as usize) as u16;
        let travel = view.height.saturating_sub(thumb_h) as usize;
        let thumb_y = if app.action_log_scroll_max > 0 {
            (app.action_log_scroll as usize * travel) / app.action_log_scroll_max as usize
        } else {
            0
        };
        let _ = total;
        fill(
            frame,
            Rect::new(track.x, view.y + thumb_y as u16, 1, thumb_h),
            theme.color("mauve"),
        );
    }
    let (start, end) = if all_lines.is_empty() {
        (0, 0)
    } else {
        (scroll + 1, (scroll + rows).min(all_lines.len()))
    };
    let has_query = !app.action_log_search.value.trim().is_empty();
    let footer = if !app.action_log_matches.is_empty() {
        format!(
            "{start}-{end}/{lines} 行  ·  第 {}/{} 个匹配  ·  / 搜  n/N 跳  Esc 回运行详情喵~",
            app.action_log_match_index + 1,
            app.action_log_matches.len()
        )
    } else if has_query {
        format!(
            "{start}-{end}/{lines} 行  ·  没有匹配到关键词喵~  / 改关键词  Esc 关搜索  h/l 横移  r 重读喵~"
        )
    } else {
        format!("{start}-{end}/{lines} 行  ·  / 搜日志  n/N 跳匹配  h/l 横移  r 重读  Esc 返回喵~")
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&footer, text_area.width as usize))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(text_area.x, footer_y, text_area.width, 1),
    );
}

fn draw_cache_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 40 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下缓存管理喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title = format!("{} 缓存管理喵~", icons::DATABASE);
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：总览、缓存目录和小抄喵~ ─────────────
    let now = crate::cache::now_epoch();
    let total = app.cache_stats;
    let stale_files = app
        .cache_entries
        .iter()
        .filter(|entry| entry.is_stale(now, crate::cache::STALE_CACHE_SECS))
        .count();
    let stale_bytes: u64 = app
        .cache_entries
        .iter()
        .filter(|entry| entry.is_stale(now, crate::cache::STALE_CACHE_SECS))
        .map(|entry| entry.bytes)
        .sum();
    let accent = theme.color("blue");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let pill_text = format!("{} {} 个文件", icons::DATABASE, total.files);
    let size_text = format!("{} 占用", format::format_size(total.bytes));
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        release_badge(icons::DATABASE, &size_text, theme.color("green")),
    ];
    if stale_files > 0 {
        heading.push(Span::raw("  "));
        heading.push(release_badge(
            icons::WARNING,
            &format!(
                "{stale_files} 个超过 7 天（{}）",
                format::format_size(stale_bytes)
            ),
            theme.color("peach"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let stats = format!(
        "共 {} 个文件  ·  占用 {}  ·  7 天以上旧缓存 {} 个{}",
        total.files,
        format::format_size(total.bytes),
        stale_files,
        if stale_files > 0 {
            format!("（{}）", format::format_size(stale_bytes))
        } else {
            String::new()
        }
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    let dir = app.cache.dir().display().to_string();
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 缓存目录：{dir}", icons::FOLDER_OPEN),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 分组  PgUp/PgDn 文件  Enter 清空本组  p 清旧  P 清全部旧  y 路径  o 目录  r 刷新喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：分组列表 + 分组详情喵~ ──────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let gap = if content.width >= 90 { 2 } else { 0 };
    let list_width = if content.width >= 90 {
        (content.width * 42 / 100).max(38)
    } else {
        content.width
    };
    let list_rect = Rect::new(content.x, content.y, list_width, content.height);
    app.layout.list = list_rect;
    draw_cache_group_list(frame, app, theme, list_rect, hits, now);
    let detail_width = content.width.saturating_sub(list_width + gap);
    if detail_width >= 24 {
        let detail_rect = Rect::new(
            content.x + list_width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_cache_detail(frame, app, theme, detail_rect, hits, now);
    }
}

fn draw_cache_group_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    now: i64,
) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    let groups = cache_groups();
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::DATABASE),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                "缓存分组喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 组喵~ ", groups.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if body.width < 10 || body.height == 0 {
        return;
    }
    let selected = app.cache_row.min(groups.len().saturating_sub(1));
    let rows = body.height as usize;
    let start = if selected >= rows { selected + 1 - rows } else { 0 };
    let end = (start + rows).min(groups.len());
    let hovered = app.hover.clone();
    for (offset, index) in (start..end).enumerate() {
        let group = &groups[index];
        let entries: Vec<_> = app
            .cache_entries
            .iter()
            .filter(|entry| group.prefixes.iter().any(|prefix| entry.key.starts_with(prefix)))
            .collect();
        let files = entries.len();
        let bytes: u64 = entries.iter().map(|entry| entry.bytes).sum();
        let stale = entries
            .iter()
            .filter(|entry| entry.is_stale(now, crate::cache::STALE_CACHE_SECS))
            .count();
        let item = Rect::new(body.x, body.y + offset as u16, body.width, 1);
        let is_selected = index == selected;
        let action = Action::SelectCacheRow(index);
        let is_hovered = hovered.as_ref() == Some(&action);
        if is_selected || is_hovered {
            fill(
                frame,
                item,
                if is_selected {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
            fill(
                frame,
                Rect::new(item.x, item.y, 1, 1),
                theme.color(if is_selected { "blue" } else { "surface2" }),
            );
        }
        let right = if stale > 0 {
            format!(
                "{} {files} 个 · {} ",
                icons::WARNING,
                format::format_size(bytes)
            )
        } else {
            format!("{files} 个 · {} ", format::format_size(bytes))
        };
        let right_style = if stale > 0 {
            Style::default().fg(theme.color("peach"))
        } else if files == 0 {
            Style::default().fg(theme.color("surface2"))
        } else {
            Style::default().fg(theme.color("overlay0"))
        };
        let right_width = format::text_width(&right) as u16;
        let label = format::truncate(
            group.label,
            item.width.saturating_sub(right_width + 5) as usize,
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", if is_selected { icons::DATABASE } else { icons::FOLDER_OPEN }),
                    Style::default().fg(if is_selected {
                        theme.color("blue")
                    } else {
                        theme.color("overlay0")
                    }),
                ),
                Span::styled(
                    label,
                    if is_selected {
                        Style::default()
                            .fg(theme.color("text"))
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme.color("subtext1"))
                    },
                ),
            ])),
            Rect::new(
                item.x + 2,
                item.y,
                item.width.saturating_sub(right_width + 3),
                1,
            ),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(right_style),
            Rect::new(item.x, item.y, item.width.saturating_sub(1), 1),
        );
        register(hits, item, action);
    }
}

fn draw_cache_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    now: i64,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "分组详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let groups = cache_groups();
    let index = app.cache_row.min(groups.len().saturating_sub(1));
    let group = &groups[index];
    let entries: Vec<_> = app
        .cache_entries
        .iter()
        .filter(|entry| group.prefixes.iter().any(|prefix| entry.key.starts_with(prefix)))
        .collect();
    let files = entries.len();
    let bytes: u64 = entries.iter().map(|entry| entry.bytes).sum();
    let stale_files = entries
        .iter()
        .filter(|entry| entry.is_stale(now, crate::cache::STALE_CACHE_SECS))
        .count();
    let stale_bytes: u64 = entries
        .iter()
        .filter(|entry| entry.is_stale(now, crate::cache::STALE_CACHE_SECS))
        .map(|entry| entry.bytes)
        .sum();
    let share = if app.cache_stats.bytes > 0 {
        bytes * 100 / app.cache_stats.bytes
    } else {
        0
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::DATABASE),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                format::truncate(group.label, inner.width.saturating_sub(2) as usize),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let mut meta = format!(
        "{files} 个文件  ·  {}  ·  占全部 {share}%",
        format::format_size(bytes)
    );
    if stale_files > 0 {
        meta.push_str(&format!(
            "  ·  {} 个旧缓存（{}）",
            stale_files,
            format::format_size(stale_bytes)
        ));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let prefixes = if group.prefixes.contains(&"") {
        "匹配全部缓存文件喵~".to_string()
    } else {
        format!("匹配前缀：{}", group.prefixes.join(", "))
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&prefixes, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    // 按钮：清空本组 / 清 7 天前 / 清全部旧 / 清空全部 / 打开目录 / 复制路径喵~
    let mut button_x = inner.x;
    let mut y = inner.y + 4;
    let buttons = [
        (
            icons::label(icons::TRASH, "清空本组喵~"),
            Action::ClearCacheGroup(index),
            false,
        ),
        (
            icons::label(icons::CLOCK, "清 7 天前喵~"),
            Action::PruneCacheGroup(index),
            false,
        ),
        (
            icons::label(icons::CLOCK, "清全部旧喵~"),
            Action::PruneCacheAll,
            false,
        ),
        (
            icons::label(icons::FOLDER_OPEN, "打开目录喵~"),
            Action::OpenCacheDir,
            true,
        ),
        (
            icons::label(icons::COPY, "复制路径喵~"),
            Action::CopyCacheDir,
            false,
        ),
        (
            icons::label(icons::TRASH, "清空全部喵~"),
            Action::ClearCacheAll,
            false,
        ),
    ];
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if button_x + width > inner.x + inner.width {
            button_x = inner.x;
            y += 1;
            if y >= inner.y + inner.height {
                break;
            }
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, y, width, 1),
            &label,
            action,
            primary,
        );
        button_x += width + 1;
    }

    // 文件清单喵~
    let list_top = y + 2;
    let bottom = inner.y + inner.height;
    if list_top + 2 >= bottom {
        return;
    }
    let viewport = (bottom - list_top - 1).max(1) as usize;
    let max_scroll = files.saturating_sub(viewport);
    app.cache_file_scroll = app.cache_file_scroll.min(max_scroll);
    let start = app.cache_file_scroll;
    let end = (start + viewport).min(files);
    let header = if files == 0 {
        format!("{} 文件喵~ 空空如也喵~", icons::CODE)
    } else {
        format!(
            "{} 文件喵~  {}-{} / {} 个  ·  按新旧排喵~",
            icons::CODE,
            start + 1,
            end,
            files
        )
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&header, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay1"))),
        Rect::new(inner.x, list_top, inner.width, 1),
    );
    if files == 0 {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "这个分组里还没有缓存文件喵~ 去逛逛就会攒起来啦~",
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, list_top + 1, inner.width, 1),
        );
        return;
    }
    for (offset, entry) in entries[start..end].iter().enumerate() {
        let row_y = list_top + 1 + offset as u16;
        let stale = entry.is_stale(now, crate::cache::STALE_CACHE_SECS);
        let age = entry
            .fetched_at
            .map(|at| format::relative_epoch(at, now))
            .unwrap_or_else(|| "读不出来".to_string());
        let right = format!("{}  {age} ", format::format_size(entry.bytes));
        let right_width = format::text_width(&right) as u16;
        let key_style = if stale {
            Style::default().fg(theme.color("peach"))
        } else {
            Style::default().fg(theme.color("subtext1"))
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", if stale { icons::WARNING } else { icons::DATABASE }),
                    Style::default().fg(if stale {
                        theme.color("peach")
                    } else {
                        theme.color("blue")
                    }),
                ),
                Span::styled(
                    format::truncate(
                        &entry.key,
                        inner.width.saturating_sub(right_width + 4) as usize,
                    ),
                    key_style,
                ),
            ])),
            Rect::new(inner.x, row_y, inner.width.saturating_sub(right_width), 1),
        );
        frame.render_widget(
            Paragraph::new(right)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, row_y, inner.width, 1),
        );
    }
    if max_scroll > 0 {
        let hint = format!(
            "PgUp/PgDn 翻文件  ·  {}-{} / {}",
            start + 1,
            end,
            files
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&hint, inner.width as usize))
                .style(Style::default().fg(theme.color("surface2"))),
            Rect::new(inner.x, bottom - 1, inner.width, 1),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_workflow_field(
    frame: &mut Frame,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    x: u16,
    y: u16,
    width: u16,
    label: &str,
    input: &TextInput,
    editing: bool,
    placeholder: &str,
    action: Action,
) {
    let label_width = format::text_width(label) as u16;
    frame.render_widget(
        Paragraph::new(format::truncate(label, width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(x, y, width, 1),
    );
    let input_x = x + label_width.saturating_add(2);
    let input_width = width.saturating_sub(label_width.saturating_add(2));
    let input_rect = Rect::new(input_x, y, input_width, 1);
    if input_width > 0 {
        fill(
            frame,
            input_rect,
            if editing {
                theme.color("surface1")
            } else {
                theme.color("surface0")
            },
        );
        let empty = input.is_empty();
        let shown = if empty {
            placeholder.to_string()
        } else {
            input.value.clone()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&shown, input_width as usize)).style(if empty {
                Style::default().fg(theme.color("overlay0"))
            } else {
                Style::default().fg(theme.color("text"))
            }),
            input_rect,
        );
        if editing {
            let cursor_x = if empty {
                input_x
            } else {
                input_x + (input.cursor as u16).min(input_width.saturating_sub(1))
            };
            frame.set_cursor_position(Position::new(cursor_x, y));
        }
    }
    register(hits, Rect::new(x, y, width, 1), action);
}

fn draw_workflow_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(10).min(80);
    let height = area.height.saturating_sub(6).min(26);
    if width < 40 || height < 14 {
        draw_center_message(
            frame,
            theme,
            area,
            "运行工作流弹窗摆不下啦喵~",
            "把终端拉大一点再按 x，或按 Esc 关掉弹窗喵~",
        );
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::PLAY, "运行工作流喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let repo = app
        .action_repo
        .clone()
        .unwrap_or_else(|| "还没有选仓库".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{repo} · 只有支持 workflow_dispatch 的工作流才能手动运行喵~"),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let list_top = inner.y + 3;
    let list_height = inner.height.saturating_sub(11).max(2);
    let list_area = Rect::new(inner.x, list_top, inner.width, list_height);
    if app.action_workflows.is_empty() {
        let (title, detail) = if app.action_workflows_loading {
            (
                "人家正在取工作流列表喵~...",
                "仓库里的 YAML 有点多的话要等一小会儿喵~",
            )
        } else {
            (
                "这个仓库还没有工作流喵~",
                "先往 .github/workflows 里放一个 workflow_dispatch 吧喵~",
            )
        };
        draw_center_message(frame, theme, list_area, title, detail);
    } else {
        let rows = list_height as usize;
        let selected = app.workflow_selected.min(app.action_workflows.len() - 1);
        let start = selected.saturating_sub(rows.saturating_sub(1));
        let end = (start + rows).min(app.action_workflows.len());
        for (offset, index) in (start..end).enumerate() {
            let y = list_area.y + offset as u16;
            let row = Rect::new(list_area.x, y, list_area.width, 1);
            let workflow = &app.action_workflows[index];
            if index == selected {
                fill(frame, row, theme.color("surface0"));
            }
            let name = if workflow.name.trim().is_empty() {
                workflow.file_name()
            } else {
                workflow.name.as_str()
            };
            let label = format!(
                "{} {}  {}  {}",
                icons::COGS,
                format::clean_text(name),
                workflow.state_label(),
                format::clean_text(&workflow.path)
            );
            let style = if index == selected {
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.color("subtext0"))
            };
            frame.render_widget(
                Paragraph::new(format::truncate(&label, list_area.width as usize)).style(style),
                row,
            );
            register(hits, row, Action::SelectWorkflow(index));
        }
    }

    let ref_y = list_top + list_height + 1;
    draw_workflow_field(
        frame,
        theme,
        hits,
        inner.x,
        ref_y,
        inner.width,
        "分支/标签喵~",
        &app.workflow_ref,
        app.workflow_ref_editing,
        "默认分支喵~",
        Action::EditWorkflowRef,
    );
    draw_workflow_field(
        frame,
        theme,
        hits,
        inner.x,
        ref_y + 1,
        inner.width,
        "inputs JSON喵~",
        &app.workflow_inputs,
        app.workflow_inputs_editing,
        "{}",
        Action::EditWorkflowInputs,
    );

    if let Some(error) = app.workflow_error.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, ref_y + 2, inner.width, 1),
        );
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            "j/k 挑  Tab 换输入框  Enter 运行  r 刷新列表  o 开工作流  Esc 关掉喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, ref_y + 3, inner.width, 1),
    );

    let bottom = inner.y + inner.height.saturating_sub(1);
    let mut x = inner.x;
    let run_label = if app.workflow_running {
        format!("{} 提交中喵~", app.spinner())
    } else {
        icons::label(icons::PLAY, "运行喵~")
    };
    let run_width = format::text_width(&run_label) as u16 + 4;
    if x + run_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, run_width, 1),
            &run_label,
            Action::RunWorkflow,
            true,
        );
        x += run_width + 1;
    }
    let refresh_label = icons::label(icons::REFRESH, "刷新列表喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    if x + refresh_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, refresh_width, 1),
            &refresh_label,
            Action::RefreshWorkflows,
            false,
        );
        x += refresh_width + 1;
    }
    let close_label = "关掉喵~";
    let close_width = format::text_width(close_label) as u16 + 4;
    if x + close_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, close_width, 1),
            close_label,
            Action::CloseOverlay,
            false,
        );
    }
    app.layout.overlay = rect;
}

fn draw_fork_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(12).min(68);
    let height = area.height.saturating_sub(8).min(15);
    if width < 38 || height < 10 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::FORK, "Fork 仓库喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let Some(repo) = app.fork_repo.as_ref() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选仓库喵~",
            "关掉这个小窗口再挑一个嘛喵~",
        );
        app.layout.overlay = rect;
        return;
    };
    let mut y = inner.y + 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::REPO, repo.display_full_name()),
            inner.width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "作者 @{}   {} 星标   {} Fork   默认分支 {}喵~",
                repo.owner_name(),
                format::human_count(repo.stargazers_count),
                format::human_count(repo.forks_count),
                app.branch_for(repo)
            ),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 2;
    let target = app.login.as_deref().unwrap_or("未登录");
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 会复制到你的账号 @{} 下面喵~", icons::USER, target),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("blue"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "Fork 只是复制一份，原仓库不会被改动喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "之后可以在自己的账号里继续改，或者再发合并请求喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );

    let bottom = inner.y + inner.height.saturating_sub(1);
    let mut x = inner.x;
    let confirm = if app.fork_loading.is_some() {
        format!("{} 正在 Fork 喵~", app.spinner())
    } else {
        icons::label(icons::FORK, "开始 Fork 喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    if x + confirm_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, confirm_width, 1),
            &confirm,
            Action::ConfirmFork,
            true,
        );
        x += confirm_width + 1;
    }
    let cancel = "再想想喵~";
    let cancel_width = format::text_width(cancel) as u16 + 4;
    if x + cancel_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, cancel_width, 1),
            cancel,
            Action::CloseOverlay,
            false,
        );
    }
    app.layout.overlay = rect;
}

fn draw_clone_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(14).min(66);
    let height = area.height.saturating_sub(10).min(13);
    if width < 34 || height < 9 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    app.layout.overlay = rect;
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::TERMINAL, "克隆仓库喵~")).style(
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let Some(repo) = app.clone_target.as_ref() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选仓库喵~",
            "关掉这个小窗口再挑一个嘛喵~",
        );
        return;
    };
    let full_name = repo.display_full_name();
    let name = if repo.name.is_empty() {
        full_name.rsplit('/').next().unwrap_or("repo").to_string()
    } else {
        repo.name.clone()
    };
    let directory = app.config.expanded_clone_dir();
    let destination = directory.join(&name);
    let mut y = inner.y + 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {full_name}", icons::REPO),
            inner.width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} 放到 {} 喵~",
                icons::DOWNLOAD_DIR,
                format::display_path(&destination)
            ),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    let source = format!("{} 走加速通道 {} 喵~", icons::GLOBE, app.client.proxy());
    frame.render_widget(
        Paragraph::new(format::truncate(&source, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "克隆目录可以在设置页里改；同名目录会停下来，不会覆盖喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );

    let bottom = inner.y + inner.height.saturating_sub(1);
    let mut x = inner.x;
    let confirm = if app.clone_running() {
        format!("{} 正在克隆喵~", app.spinner())
    } else {
        icons::label(icons::TERMINAL, "开始克隆喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    if x + confirm_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, confirm_width, 1),
            &confirm,
            Action::ConfirmClone,
            true,
        );
        x += confirm_width + 1;
    }
    let cancel = "再想想喵~";
    let cancel_width = format::text_width(cancel) as u16 + 4;
    if x + cancel_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, cancel_width, 1),
            cancel,
            Action::CloseOverlay,
            false,
        );
    }
}

fn draw_delete_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(14).min(60);
    let height = area.height.saturating_sub(10).min(12);
    if width < 34 || height < 9 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("red"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::TRASH, "删除仓库喵~")).style(
            Style::default()
                .fg(theme.color("red"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let Some(repo) = app.delete_repo.as_ref() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选仓库喵~",
            "关掉这个小窗口再挑一个嘛喵~",
        );
        app.layout.overlay = rect;
        return;
    };
    let mut y = inner.y + 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::REPO, repo.display_full_name()),
            inner.width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "这个操作不能撤销喵！仓库里的议题、发行版和 Actions 记录都会一起消失喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("peach"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "确定要从 GitHub 删除这个仓库吗喵？",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("red"))),
        Rect::new(inner.x, y, inner.width, 1),
    );

    let bottom = inner.y + inner.height.saturating_sub(1);
    let mut x = inner.x;
    let confirm = if app.delete_loading.is_some() {
        format!("{} 正在删除喵~", app.spinner())
    } else {
        icons::label(icons::TRASH, "确认删除喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    if x + confirm_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, confirm_width, 1),
            &confirm,
            Action::ConfirmDeleteRepo,
            true,
        );
        x += confirm_width + 1;
    }
    let cancel = "取消喵~";
    let cancel_width = format::text_width(cancel) as u16 + 4;
    if x + cancel_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, cancel_width, 1),
            cancel,
            Action::CloseOverlay,
            false,
        );
    }
    app.layout.overlay = rect;
}

fn draw_file_tree_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    repo: &Repo,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    if app.tree_fullscreen {
        draw_tree_fullscreen(frame, app, theme, repo, area, hits);
        return;
    }
    fill(frame, area, theme.color("mantle"));
    register(hits, area, Action::FocusRepoPane(RepoPane::Tree));
    let focused = app.repo_pane == RepoPane::Tree;
    let dir = app.tree_dir.clone();
    let loading = app
        .tree_loading
        .as_ref()
        .is_some_and(|(name, loading_dir)| {
            name == &repo.display_full_name() && loading_dir == &dir
        });
    let (dirs, files) = app
        .tree
        .as_ref()
        .map(|tree| {
            let entries = tree.children(&dir);
            let dirs = entries.iter().filter(|entry| entry.kind == "tree").count();
            (dirs, entries.len().saturating_sub(dirs))
        })
        .unwrap_or((0, 0));
    let note = if loading && app.tree.is_none() {
        format!("{} 读取中喵~", app.spinner())
    } else if app.tree.is_some() {
        format!("{dirs} 目录 · {files} 文件")
    } else {
        String::new()
    };
    let block = repo_panel(theme, area, focused, icons::FOLDER_OPEN, "文件树喵~", &note);
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let fullscreen_label = icons::label(icons::EXPAND, "全屏");
    let fullscreen_width = format::text_width(&fullscreen_label) as u16 + 4;
    let download_label = icons::label(icons::DOWNLOAD, "下载");
    let download_width = format::text_width(&download_label) as u16 + 4;
    let show_fullscreen = inner.height > 0 && inner.width > fullscreen_width + 18;
    let show_download = inner.height > 0
        && inner.width
            > download_width + 18 + if show_fullscreen { fullscreen_width + 1 } else { 0 };
    let mut right = inner.x + inner.width;
    if show_fullscreen {
        right = right.saturating_sub(fullscreen_width);
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right, inner.y, fullscreen_width, 1),
            &fullscreen_label,
            Action::ToggleTreeFullscreen,
            false,
        );
        right = right.saturating_sub(1);
    }
    if show_download {
        right = right.saturating_sub(download_width);
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right, inner.y, download_width, 1),
            &download_label,
            Action::DownloadTreeDir,
            true,
        );
        right = right.saturating_sub(1);
    }
    let search_width = if show_fullscreen || show_download {
        right.saturating_sub(inner.x)
    } else {
        inner.width
    };
    if search_width > 12 {
        draw_filter_line(
            frame,
            theme,
            Rect::new(inner.x, inner.y, search_width, 1),
            hits,
            &app.tree_search,
            app.tree_search_focus,
            app.hover.as_ref() == Some(&Action::FocusTreeSearch),
            Action::FocusTreeSearch,
            "按 / 搜全仓库文件喵~",
        );
    }
    let body = Rect::new(
        inner.x,
        inner.y + 1,
        inner.width,
        inner.height.saturating_sub(1),
    );
    if body.height == 0 {
        return;
    }
    app.tree_view_rows = body.height as usize;
    if !app.config.show_file_tree {
        draw_center_message(
            frame,
            theme,
            body,
            "文件树预览没开喵~",
            "到设置页里手动打开，人家才会去取文件树哦喵~",
        );
        app.tree_scroll = 0;
        app.tree_scroll_max = 0;
        return;
    }
    if !app.tree_search.value.trim().is_empty() {
        draw_tree_search_results(frame, app, theme, body, hits, 1);
        return;
    }
    if loading && app.tree.is_none() {
        let label = if dir.is_empty() {
            "根目录".to_string()
        } else {
            format!("{}/", format::truncate(&dir, 28))
        };
        draw_center_message(
            frame,
            theme,
            body,
            &format!("{} 正在翻 {label} 喵~", app.spinner()),
            "只取当前目录，翻进子目录时再加载，不会一次拉全仓库喵~",
        );
        app.tree_scroll = 0;
        app.tree_scroll_max = 0;
        return;
    }
    let row_count = app.tree_row_count();
    if row_count == 0 {
        app.tree_selected = 0;
    } else {
        app.tree_selected = app.tree_selected.min(row_count - 1);
    }
    let selected_index = app.tree_selected;
    let Some(tree) = app.tree.as_ref() else {
        draw_center_message(
            frame,
            theme,
            body,
            "文件树还没到喵~",
            "按 r 刷新一下，或者稍后再看看嘛喵~",
        );
        return;
    };
    let entries = tree.children(&dir);
    if entries.is_empty() && dir.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "仓库里空空的喵~",
            "这个分支下面还没有文件呢喵~",
        );
        return;
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut actions = Vec::new();
    let mut row_index = 0usize;
    if !dir.is_empty() {
        let parent = dir
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_string())
            .unwrap_or_default();
        let selected = selected_index == row_index;
        let bar = if selected { "▌ " } else { "  " };
        let marker = format!("{} ", icons::BACK);
        actions.push((
            lines.len(),
            Action::OpenTreePath {
                path: parent,
                directory: true,
            },
        ));
        let line = Line::from(vec![
            Span::styled(
                bar,
                Style::default()
                    .fg(theme.color("mauve"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(marker, Style::default().fg(theme.color("blue"))),
            Span::styled(
                ".. 返回上一级喵~",
                Style::default().fg(if selected {
                    theme.color("text")
                } else {
                    theme.color("subtext1")
                }),
            ),
        ])
        .style(if selected {
            Style::default().bg(theme.color("surface0"))
        } else {
            Style::default()
        });
        lines.push(line);
        row_index += 1;
    }
    for entry in entries.iter().take(crate::app::TREE_ENTRY_LIMIT) {
        let name = entry
            .path
            .rsplit_once('/')
            .map(|(_, name)| name)
            .unwrap_or(&entry.path)
            .to_string();
        let directory = entry.kind == "tree";
        let icon = if directory {
            icons::FOLDER_OPEN
        } else {
            file_icon(&name)
        };
        let icon_color = if directory {
            theme.color("blue")
        } else {
            file_icon_color(&name, theme)
        };
        let selected = selected_index == row_index;
        let bar = if selected { "▌ " } else { "  " };
        let marker = if directory {
            format!("{} ", icons::CHEVRON_RIGHT)
        } else {
            "  ".to_string()
        };
        let size_text = if directory {
            String::new()
        } else {
            entry.size.map(format::format_size).unwrap_or_default()
        };
        let size_width = format::text_width(&size_text);
        let prefix_width = format::text_width(bar)
            + format::text_width(&marker)
            + format::text_width(icon)
            + 1;
        let label_width = (body.width as usize)
            .saturating_sub(prefix_width + size_width + 4)
            .max(1);
        let label = format::truncate(&format::clean_text(&name), label_width);
        let action = Action::OpenTreePath {
            path: entry.path.clone(),
            directory,
        };
        actions.push((lines.len(), action));
        let mut spans = vec![
            Span::styled(
                bar,
                Style::default()
                    .fg(theme.color("mauve"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                marker,
                Style::default().fg(if directory {
                    theme.color("blue")
                } else {
                    theme.color("surface2")
                }),
            ),
            Span::styled(format!("{icon} "), Style::default().fg(icon_color)),
            Span::styled(
                label.clone(),
                Style::default()
                    .fg(if selected {
                        theme.color("text")
                    } else if directory {
                        theme.color("blue")
                    } else {
                        theme.color("subtext0")
                    })
                    .add_modifier(if selected || directory {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ];
        if size_width > 0
            && body.width as usize > prefix_width + format::text_width(&label) + size_width + 4
        {
            let pad = (body.width as usize)
                .saturating_sub(prefix_width + format::text_width(&label) + size_width + 1);
            spans.push(Span::styled(" ".repeat(pad), Style::default()));
            spans.push(Span::styled(
                size_text,
                Style::default().fg(theme.color("overlay0")),
            ));
        }
        let line = Line::from(spans).style(if selected {
            Style::default().bg(theme.color("surface0"))
        } else {
            Style::default()
        });
        lines.push(line);
        row_index += 1;
    }
    if entries.is_empty() {
        lines.push(Line::from(Span::styled(
            "这个文件夹空空的喵~",
            Style::default().fg(theme.color("overlay0")),
        )));
    }
    if tree.truncated || entries.len() > crate::app::TREE_ENTRY_LIMIT {
        lines.push(Line::from(Span::styled(
            format!(
                "{} 文件太多啦，只展示前 {} 项喵~ 更多内容可以按 F 全屏（同样只列前 {} 项）或直接去 GitHub 翻喵~",
                icons::WARNING,
                crate::app::TREE_ENTRY_LIMIT,
                crate::app::TREE_ENTRY_LIMIT
            ),
            Style::default().fg(theme.color("peach")),
        )));
    }
    app.tree_view_rows = body.height as usize;
    app.tree_scroll_max = lines.len().saturating_sub(body.height as usize) as u16;
    if selected_index < app.tree_scroll as usize {
        app.tree_scroll = selected_index.min(u16::MAX as usize) as u16;
    } else if selected_index >= app.tree_scroll as usize + body.height as usize {
        app.tree_scroll = selected_index
            .saturating_add(1)
            .saturating_sub(body.height as usize)
            .min(u16::MAX as usize) as u16;
    }
    app.tree_scroll = app.tree_scroll.min(app.tree_scroll_max);
    render_scrolled(
        frame,
        body,
        lines,
        actions,
        app.tree_scroll,
        theme,
        hits,
        app.hover.as_ref(),
    );
}

/// 文件树搜索结果：压平成一条条路径，选中就亮起来喵~
fn draw_tree_search_results(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    row_height: u16,
) {
    if area.height < row_height || area.width < 10 {
        return;
    }
    app.ensure_tree_search();
    let query = app.tree_search.value.trim().to_string();
    if query.is_empty() {
        return;
    }
    let loading = app.tree_search_loading.is_some()
        && app.tree_search_loading.as_ref() == app.tree_search_for.as_ref();
    if app.tree_search_entries.is_empty() {
        if loading {
            draw_center_message(
                frame,
                theme,
                area,
                "人家正在翻整棵文件树喵~...",
                "仓库大的话要多等一小会儿哦喵~",
            );
        } else if let Some(error) = app.tree_search_error.as_deref() {
            draw_center_message(frame, theme, area, "全仓库文件树没拿到喵~", error);
        } else {
            draw_center_message(
                frame,
                theme,
                area,
                "这棵树空空的喵~",
                "按 Esc 清空搜索，再去目录里看看嘛喵~",
            );
        }
        return;
    }
    let indices = app.tree_search_indices();
    if indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            area,
            "没有找到匹配的文件喵~",
            "换个关键词试试，或者按 Esc 清空搜索喵~",
        );
        return;
    }
    let rows = (area.height / row_height).max(1) as usize;
    app.tree_search_viewport = rows;
    let mut selected_pos = indices
        .iter()
        .position(|index| *index == app.tree_search_selected);
    if selected_pos.is_none() {
        app.tree_search_selected = indices[0];
        selected_pos = Some(0);
    }
    let selected_pos = selected_pos.unwrap_or(0);
    let start = selected_pos
        .saturating_sub(rows.saturating_sub(1))
        .min(indices.len().saturating_sub(rows));
    let end = (start + rows).min(indices.len());
    let hovered = app.hover.clone();
    for (offset, index) in indices[start..end].iter().copied().enumerate() {
        let entry = &app.tree_search_entries[index];
        let y = area.y + offset as u16 * row_height;
        let rect = Rect::new(area.x, y, area.width, row_height);
        await_search_row(frame, app, theme, hits, rect, entry, index, &hovered, row_height);
    }
    if loading {
        frame.render_widget(
            Paragraph::new(format!("{} 还在补全整棵文件树喵~", app.spinner()))
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(area.x, area.y + area.height.saturating_sub(1), area.width, 1),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn await_search_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    entry: &TreeEntry,
    index: usize,
    hovered: &Option<Action>,
    row_height: u16,
) {
    let action = Action::OpenTreeSearch(index);
    let selected = app.tree_search_selected == index;
    let is_hovered = hovered.as_ref() == Some(&action);
    fill(
        frame,
        rect,
        if selected {
            theme.color("surface1")
        } else if is_hovered {
            theme.color("surface0")
        } else {
            theme.color("mantle")
        },
    );
    if selected || is_hovered {
        fill(
            frame,
            Rect::new(rect.x, rect.y, 1, rect.height),
            theme.color("blue"),
        );
    }
    let directory = entry.kind == "tree";
    let (parent, name) = entry
        .path
        .rsplit_once('/')
        .map(|(parent, name)| (parent, name))
        .unwrap_or(("", entry.path.as_str()));
    let icon = if directory {
        icons::FOLDER_OPEN
    } else {
        file_icon(name)
    };
    let size = entry.size.map(format::format_size).unwrap_or_default();
    let size_width = format::text_width(&size) as u16;
    let mut title = vec![Span::styled(
        format!("{icon} "),
        Style::default().fg(if directory {
            theme.color("blue")
        } else {
            theme.color("overlay1")
        }),
    )];
    if !parent.is_empty() {
        title.push(Span::styled(
            format!("{}/", format::clean_text(parent)),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    title.push(Span::styled(
        format::clean_text(name),
        Style::default()
            .fg(theme.color("text"))
            .add_modifier(Modifier::BOLD),
    ));
    let title_width = rect
        .width
        .saturating_sub(size_width + 4)
        .max(6) as usize;
    frame.render_widget(
        Paragraph::new(Line::from(title)).style(Style::default()),
        Rect::new(rect.x + 2, rect.y, title_width as u16, 1),
    );
    if !size.is_empty() {
        frame.render_widget(
            Paragraph::new(size)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, rect.width.saturating_sub(2), 1),
        );
    }
    if row_height > 1 {
        let detail = if directory {
            format!("{} 文件夹 · Enter 进入喵~", icons::FOLDER_OPEN)
        } else {
            let ext = name
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_uppercase())
                .unwrap_or_default();
            if ext.is_empty() {
                format!("{} 文件 · Enter 预览喵~", icons::FILE)
            } else {
                format!(
                    "{} {} 文件 · Enter 预览喵~",
                    icons::FILE,
                    format::truncate(&ext, 10)
                )
            }
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &detail,
                rect.width.saturating_sub(4) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x + 2, rect.y + 1, rect.width.saturating_sub(2), 1),
        );
    }
    register(hits, rect, action);
}

fn draw_plain_button(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    label: &str,
    action: Action,
) {
    let hovered = app.hover.as_ref() == Some(&action);
    frame.render_widget(
        Paragraph::new(format!(" {label} ")).style(
            Style::default()
                .fg(if hovered {
                    theme.color("blue")
                } else {
                    theme.color("subtext1")
                })
                .add_modifier(if hovered {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
        rect,
    );
    register(hits, rect, action);
}

fn draw_tree_fullscreen(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    repo: &Repo,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    register(hits, area, Action::FocusRepoPane(RepoPane::Tree));
    if area.width < 30 || area.height < 12 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，全屏文件树才摆得开喵~",
        );
        return;
    }
    let branch = app.branch_for(repo);
    let current_dir = app.tree_dir.clone();
    let loading = app
        .tree_loading
        .as_ref()
        .is_some_and(|(name, dir)| name == &repo.display_full_name() && dir == &current_dir);
    let counts = app
        .tree
        .as_ref()
        .map(|tree| {
            let entries = tree.children(&current_dir);
            let directories = entries.iter().filter(|entry| entry.kind == "tree").count();
            let files = entries.iter().filter(|entry| entry.kind == "blob").count();
            (directories, files)
        })
        .unwrap_or((0, 0));

    // 顶部信息卡：仓库、分支、路径和操作按钮喵~
    let header = Rect::new(area.x, area.y, area.width, 6);
    fill(frame, header, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        header,
    );
    let hx = header.x + 2;
    let hw = header.width.saturating_sub(4);
    let exit_label = icons::label(icons::BACK, "退出全屏");
    let exit_width = format::text_width(&exit_label) as u16 + 4;
    let download_label = icons::label(icons::DOWNLOAD, "下载目录");
    let download_width = format::text_width(&download_label) as u16 + 4;
    let refresh_label = icons::label(icons::REFRESH, "刷新");
    let refresh_width = format::text_width(&refresh_label) as u16 + 2;
    let exit_x = header.x + header.width.saturating_sub(exit_width + 2);
    let download_x = exit_x.saturating_sub(download_width + 1);
    let refresh_x = download_x.saturating_sub(refresh_width + 1);
    let show_download = download_x > hx + 22;
    let show_refresh = show_download && refresh_x > hx + 18;
    let show_exit = exit_x > hx + 12;
    let title_right = if show_refresh {
        refresh_x
    } else if show_download {
        download_x
    } else if show_exit {
        exit_x
    } else {
        hx + hw
    };
    let title_width = title_right.saturating_sub(hx + 1);
    if title_width > 8 {
        let title = format!(
            "{} 文件树  ·  {}",
            icons::FOLDER_OPEN,
            repo.display_full_name()
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&title, title_width as usize)).style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(hx, header.y + 1, title_width, 1),
        );
    }
    if show_exit {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(exit_x, header.y + 1, exit_width, 1),
            &exit_label,
            Action::ToggleTreeFullscreen,
            false,
        );
    }
    if show_download {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(download_x, header.y + 1, download_width, 1),
            &download_label,
            Action::DownloadTreeDir,
            true,
        );
    }
    if show_refresh {
        draw_plain_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(refresh_x, header.y + 1, refresh_width, 1),
            &refresh_label,
            Action::Refresh,
        );
    }
    let dir_label = if current_dir.is_empty() {
        "根目录".to_string()
    } else {
        format::truncate(&current_dir, 40)
    };
    let mut meta = format!(
        "{} {}  ·  {dir_label}",
        icons::BRANCH,
        format::truncate(&branch, 24)
    );
    if loading {
        meta.push_str(&format!("  ·  {} 读取中", app.spinner()));
    } else {
        meta.push_str(&format!("  ·  {} 目录 · {} 文件", counts.0, counts.1));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, hw as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hx, header.y + 2, hw, 1),
    );
    draw_tree_breadcrumbs(
        frame,
        app,
        theme,
        repo,
        Rect::new(hx, header.y + 3, hw, 1),
        hits,
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hx, header.y + 4, hw, 1),
        hits,
        &app.tree_search,
        app.tree_search_focus,
        app.hover.as_ref() == Some(&Action::FocusTreeSearch),
        Action::FocusTreeSearch,
        "按 / 搜全仓库文件喵~",
    );

    // 目录列表卡片：每项两行，底色沿用面板背景，悬停才提亮喵~
    let list_rect = Rect::new(
        area.x,
        header.y + header.height + 1,
        area.width,
        area.height.saturating_sub(header.height + 1),
    );
    fill(frame, list_rect, theme.color("mantle"));
    let list_note = if loading {
        format!("{} 读取中", app.spinner())
    } else {
        format!("{} 项", counts.0 + counts.1)
    };
    let block = repo_panel(
        theme,
        list_rect,
        true,
        icons::FOLDER_OPEN,
        "目录内容",
        &list_note,
    );
    frame.render_widget(block.clone(), list_rect);
    let body = block.inner(list_rect);
    if body.height < 3 || body.width < 12 {
        return;
    }
    if !app.tree_search.value.trim().is_empty() {
        let footer = Rect::new(body.x, body.y + body.height - 1, body.width, 1);
        let rows_area = Rect::new(body.x, body.y, body.width, body.height - 1);
        draw_tree_search_results(frame, app, theme, rows_area, hits, 2);
        frame.render_widget(
            Paragraph::new(format::truncate(
                "j/k 挑结果 · Enter 打开 · / 改关键词 · Esc 清空搜索喵~",
                footer.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            footer,
        );
        return;
    }
    if loading && app.tree.is_none() {
        let label = if current_dir.is_empty() {
            "根目录".to_string()
        } else {
            format!("{}/", format::truncate(&current_dir, 32))
        };
        draw_center_message(
            frame,
            theme,
            body,
            &format!("{} 正在翻 {label} 喵~", app.spinner()),
            "只取当前目录，翻进子目录时再加载，不会一次拉全仓库喵~",
        );
        return;
    }
    let Some(tree) = app.tree.as_ref() else {
        draw_center_message(
            frame,
            theme,
            body,
            "文件树还没到喵~",
            "按 r 刷新一下，或者稍后再看看嘛喵~",
        );
        return;
    };
    let footer = Rect::new(body.x, body.y + body.height - 1, body.width, 1);
    let rows_area = Rect::new(body.x, body.y, body.width, body.height - 1);
    let entries = tree.children(&current_dir);
    let mut rows: Vec<TreeRow> = Vec::new();
    if !current_dir.is_empty() {
        let parent = current_dir
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_string())
            .unwrap_or_default();
        rows.push(TreeRow {
            name: ".. 返回上一级".to_string(),
            path: parent,
            directory: true,
            size: None,
            parent: true,
        });
    }
    let limited = entries.len() > crate::app::TREE_ENTRY_LIMIT;
    for entry in entries.into_iter().take(crate::app::TREE_ENTRY_LIMIT) {
        let name = entry
            .path
            .rsplit_once('/')
            .map(|(_, name)| name)
            .unwrap_or(&entry.path)
            .to_string();
        rows.push(TreeRow {
            name,
            path: entry.path.clone(),
            directory: entry.kind == "tree",
            size: entry.size,
            parent: false,
        });
    }
    if rows.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "仓库里空空的喵~",
            "这个分支下面还没有文件呢喵~",
        );
        return;
    }
    let visible = (rows_area.height as usize / 2).max(1);
    app.tree_view_rows = visible;
    app.tree_selected = app.tree_selected.min(rows.len().saturating_sub(1));
    let selected_index = app.tree_selected;
    app.tree_scroll_max = rows.len().saturating_sub(visible) as u16;
    if selected_index < app.tree_scroll as usize {
        app.tree_scroll = selected_index.min(u16::MAX as usize) as u16;
    } else if selected_index >= app.tree_scroll as usize + visible {
        app.tree_scroll = selected_index
            .saturating_add(1)
            .saturating_sub(visible)
            .min(u16::MAX as usize) as u16;
    }
    app.tree_scroll = app.tree_scroll.min(app.tree_scroll_max);
    let start = app.tree_scroll as usize;
    for (row, item) in rows.iter().skip(start).take(visible).enumerate() {
        let row_index = start + row;
        let y = rows_area.y + row as u16 * 2;
        let action = Action::OpenTreePath {
            path: item.path.clone(),
            directory: item.directory,
        };
        let selected = row_index == selected_index;
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(rows_area.x, y, rows_area.width, 2);
        fill(
            frame,
            rect,
            if selected {
                theme.color("surface0")
            } else if hovered {
                theme.color("surface1")
            } else {
                theme.color("mantle")
            },
        );
        if selected || hovered {
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, 2),
                if selected {
                    theme.color("mauve")
                } else {
                    theme.color("blue")
                },
            );
        }
        let (icon, icon_color) = if item.parent {
            (icons::BACK, theme.color("blue"))
        } else if item.directory {
            (icons::FOLDER_OPEN, theme.color("blue"))
        } else {
            (file_icon(&item.name), file_icon_color(&item.name, theme))
        };
        let trailing = if item.parent {
            String::new()
        } else if item.directory {
            icons::CHEVRON_RIGHT.to_string()
        } else {
            item.size.map(format::format_size).unwrap_or_default()
        };
        let trailing_width = format::text_width(&trailing) as u16;
        let name_width = rect.width.saturating_sub(trailing_width + 10);
        let name_style = if item.parent || item.directory || selected {
            Style::default()
                .fg(if item.directory && !selected {
                    theme.color("blue")
                } else {
                    theme.color("text")
                })
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{icon} "), Style::default().fg(icon_color)),
                Span::styled(
                    format::truncate(&format::clean_text(&item.name), name_width.max(1) as usize),
                    name_style,
                ),
            ])),
            Rect::new(rect.x + 2, y, rect.width.saturating_sub(2), 1),
        );
        if !trailing.is_empty() {
            frame.render_widget(
                Paragraph::new(trailing)
                    .alignment(Alignment::Right)
                    .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(rect.x, y, rect.width.saturating_sub(2), 1),
            );
        }
        let detail = if item.parent {
            "上一级目录 · Enter 返回喵~".to_string()
        } else if item.directory {
            "文件夹 · Enter 进入 · 下一层按需加载喵~".to_string()
        } else {
            let kind = item
                .name
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_uppercase())
                .unwrap_or_default();
            if kind.is_empty() {
                "文件 · Enter 预览喵~".to_string()
            } else {
                format!("{} · Enter 预览喵~", format::truncate(&kind, 14))
            }
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &detail,
                rect.width.saturating_sub(4) as usize,
            ))
            .style(Style::default().fg(if selected {
                theme.color("subtext0")
            } else {
                theme.color("overlay0")
            })),
            Rect::new(rect.x + 2, y + 1, rect.width.saturating_sub(2), 1),
        );
        register(hits, rect, action);
    }
    let footer_text = if loading {
        format!(
            "{} 正在读取当前目录，旧内容先看着 · d 下载当前目录 · F/Esc 退出喵~",
            app.spinner()
        )
    } else if limited {
        format!(
            "{} 文件太多啦，只列前 {} 项喵~ · / 搜索 · d 下载当前目录 · F/Esc 退出喵~",
            icons::WARNING,
            crate::app::TREE_ENTRY_LIMIT
        )
    } else {
        "Enter 打开 · j/k 选择 · h/← 上一级 · d 下载当前目录 · / 搜索 · F/Esc 退出喵~"
            .to_string()
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&footer_text, footer.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        footer,
    );
}

struct TreeRow {
    name: String,
    path: String,
    directory: bool,
    size: Option<u64>,
    parent: bool,
}

fn draw_tree_breadcrumbs(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    repo: &Repo,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 {
        return;
    }
    let mut parts: Vec<(String, String)> = vec![(
        if repo.name.is_empty() {
            "根目录".to_string()
        } else {
            repo.name.clone()
        },
        String::new(),
    )];
    let mut path = String::new();
    for segment in app
        .tree_dir
        .split('/')
        .filter(|segment| !segment.is_empty())
    {
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(segment);
        parts.push((segment.to_string(), path.clone()));
    }
    let mut x = area.x;
    let end = area.x + area.width;
    for (index, (label, path)) in parts.iter().enumerate() {
        if index > 0 {
            let separator = "  /  ";
            let width = format::text_width(separator) as u16;
            if x + width >= end {
                return;
            }
            frame.render_widget(
                Paragraph::new(separator).style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(x, area.y, width, 1),
            );
            x += width;
        }
        let action = Action::OpenTreePath {
            path: path.clone(),
            directory: true,
        };
        let hovered = app.hover.as_ref() == Some(&action);
        let current = index + 1 == parts.len();
        let label = format::truncate(label, 24);
        let width = format::text_width(&label) as u16 + 2;
        if x + width > end {
            return;
        }
        let rect = Rect::new(x, area.y, width, 1);
        if hovered || current {
            fill(frame, rect, theme.color("surface0"));
        }
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {label} "),
                Style::default()
                    .fg(if current {
                        theme.color("blue")
                    } else if hovered {
                        theme.color("text")
                    } else {
                        theme.color("subtext1")
                    })
                    .add_modifier(if current {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ))),
            rect,
        );
        register(hits, rect, action);
        x += width;
    }
}

fn draw_releases_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    repo: &Repo,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    register(hits, area, Action::FocusRepoPane(RepoPane::Releases));
    let focused = app.repo_pane == RepoPane::Releases;
    let dir_label = format!("{} {}", icons::DOWNLOAD, app.download_path_label());
    let block = repo_panel(theme, area, focused, icons::TAG, "发行版喵~", &dir_label);
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    if inner.height == 0 {
        return;
    }
    let mut right = inner.x + inner.width;
    let full = icons::label(icons::EXPAND, "全屏喵~");
    let full_width = format::text_width(&full) as u16 + 4;
    let show_full = inner.width > full_width + 20 && inner.height >= 2;
    if show_full {
        right = right.saturating_sub(full_width);
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right, inner.y, full_width, 1),
            &full,
            Action::ToggleReleasesFullscreen,
            false,
        );
        right = right.saturating_sub(1);
    }
    let publish = icons::label(icons::TAG, "发布喵~");
    let publish_width = format::text_width(&publish) as u16 + 4;
    let show_publish =
        app.is_own_repo(repo) && inner.width > publish_width + 20 && inner.height >= 2;
    if show_publish && right > inner.x + publish_width {
        right = right.saturating_sub(publish_width);
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(right, inner.y, publish_width, 1),
            &publish,
            Action::OpenPublishRelease,
            false,
        );
        right = right.saturating_sub(1);
    }
    let filter_width = right.saturating_sub(inner.x);
    draw_filter_line(
        frame,
        theme,
        Rect::new(inner.x, inner.y, filter_width, 1),
        hits,
        &app.release_filter,
        app.release_filter_focus,
        app.hover.as_ref() == Some(&Action::ReleaseFilterFocus),
        Action::ReleaseFilterFocus,
        "按 / 搜发行版喵~",
    );
    let body = Rect::new(
        inner.x,
        inner.y + 1,
        inner.width,
        inner.height.saturating_sub(1),
    );
    if let Some(loading) = app.releases_loading.as_ref()
        && loading == &repo.display_full_name()
        && app.releases_loading_page <= 1
    {
        frame.render_widget(
            Paragraph::new(format!("{} 人家正在取发行版喵~...", app.spinner()))
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    if app.releases.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "还没有发行版喵~",
            "等作者发一个，或者按 r 再刷新一下嘛喵~",
        );
        return;
    }
    let indices = app.visible_release_indices();
    if indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "没找到发行版喵~",
            "按 / 改改关键词，或者按 Esc 离开筛选喵~",
        );
        return;
    }
    let rows = body.height as usize;
    app.page_scroll_max = indices.len().saturating_sub(rows) as u16;
    app.page_scroll = app.page_scroll.min(app.page_scroll_max);
    let start = app.page_scroll as usize;
    let end = (start + rows).min(indices.len());
    if end >= indices.len() {
        app.maybe_load_more_releases();
    }
    for (offset, position) in (start..end).enumerate() {
        let index = indices[position];
        let release = &app.releases[index];
        let y = body.y + offset as u16;
        let rect = Rect::new(body.x, y, body.width, 1);
        let action = Action::OpenReleaseDetail(index);
        let hovered = app.hover.as_ref() == Some(&action);
        if hovered {
            fill(frame, rect, theme.color("surface0"));
        } else {
            fill(frame, rect, theme.color("mantle"));
        }
        let meta = if body.width >= 36 {
            format!(
                "{} 个文件 · {} ",
                release.assets.len(),
                format::relative_time(release.date())
            )
        } else {
            format!("{} 个文件 ", release.assets.len())
        };
        let meta_width = format::text_width(&meta) as u16;
        let badge_width = if index == 0 {
            9
        } else if release.prerelease {
            11
        } else {
            0
        };
        let tag_max = rect
            .width
            .saturating_sub(meta_width + badge_width + 6)
            .max(4) as usize;
        let tag_text = format::truncate(&release.tag_name, tag_max);
        let accent = if release.draft {
            theme.color("red")
        } else if release.prerelease {
            theme.color("mauve")
        } else {
            theme.color("blue")
        };
        let mut title = vec![
            Span::styled(
                format!("{} ", icons::TAG),
                Style::default().fg(theme.color("peach")),
            ),
            release_tag_pill(theme, &tag_text, accent),
        ];
        if index == 0 {
            title.push(release_badge(icons::SPARKLE, "最新", theme.color("green")));
        } else if release.prerelease {
            title.push(release_badge(icons::CLOCK, "预发布", theme.color("peach")));
        }
        frame.render_widget(
            Paragraph::new(Line::from(title)),
            Rect::new(rect.x + 1, rect.y, rect.width.saturating_sub(1), 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &meta,
                body.width.saturating_sub(2) as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1),
        );
        register(hits, rect, action);
    }
}

/// 发行版面板的全屏小天地：顶部一张信息卡，下面一排软乎乎的发行版卡片喵~
fn draw_releases_fullscreen(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    repo: &Repo,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    register(hits, area, Action::FocusRepoPane(RepoPane::Releases));
    if area.width < 36 || area.height < 11 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，全屏发行版才摆得开喵~",
        );
        return;
    }

    let total_assets: usize = app
        .releases
        .iter()
        .map(|release| release.assets.len())
        .sum();
    let total_downloads: u64 = app
        .releases
        .iter()
        .flat_map(|release| release.assets.iter())
        .map(|asset| asset.download_count)
        .sum();

    // 顶部信息卡：标题、按钮、统计和筛选都在这里喵~
    let header = Rect::new(area.x, area.y, area.width, 5);
    fill(frame, header, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        header,
    );
    let hx = header.x + 2;
    let hw = header.width.saturating_sub(4);
    let exit_label = icons::label(icons::BACK, "退出全屏");
    let exit_width = format::text_width(&exit_label) as u16 + 4;
    let exit_x = header.x + header.width.saturating_sub(exit_width + 2);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(exit_x, header.y + 1, exit_width, 1),
        &exit_label,
        Action::ToggleReleasesFullscreen,
        true,
    );
    let mut right = exit_x.saturating_sub(1);
    let refresh_label = icons::label(icons::REFRESH, "刷新");
    let refresh_width = format::text_width(&refresh_label) as u16 + 2;
    if right > hx + 28 {
        let refresh_x = right.saturating_sub(refresh_width);
        draw_plain_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(refresh_x, header.y + 1, refresh_width, 1),
            &refresh_label,
            Action::Refresh,
        );
        right = refresh_x.saturating_sub(1);
    }
    if app.is_own_repo(repo) {
        let publish = icons::label(icons::TAG, "发布");
        let publish_width = format::text_width(&publish) as u16 + 4;
        if right > hx + publish_width + 20 {
            let publish_x = right.saturating_sub(publish_width);
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(publish_x, header.y + 1, publish_width, 1),
                &publish,
                Action::OpenPublishRelease,
                false,
            );
            right = publish_x.saturating_sub(1);
        }
    }
    let title_width = right.saturating_sub(hx + 1);
    if title_width > 8 {
        let title = format!("{} 发行版全屏  ·  {}", icons::TAG, repo.display_full_name());
        frame.render_widget(
            Paragraph::new(format::truncate(&title, title_width as usize)).style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(hx, header.y + 1, title_width, 1),
        );
    }
    let mut stats = format!(
        "{} 个发行版  ·  {} 个附件  ·  {} 次下载",
        app.releases.len(),
        total_assets,
        format::human_count(total_downloads)
    );
    if let Some(loading) = app
        .releases_loading
        .as_ref()
        .filter(|name| name.as_str() == repo.display_full_name())
    {
        let _ = loading;
        if app.releases_loading_page > 1 {
            stats.push_str(&format!("  ·  {} 接下一批", app.spinner()));
        } else {
            stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
        }
    }
    stats.push_str(&format!(
        "  ·  {} 保存到 {}",
        icons::DOWNLOAD,
        app.download_path_label()
    ));
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hw as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hx, header.y + 2, hw, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hx, header.y + 3, hw, 1),
        hits,
        &app.release_filter,
        app.release_filter_focus,
        app.hover.as_ref() == Some(&Action::ReleaseFilterFocus),
        Action::ReleaseFilterFocus,
        "按 / 搜发行版喵~",
    );

    let body = Rect::new(
        area.x,
        header.y + 6,
        area.width,
        area.height.saturating_sub(6),
    );
    if body.height < 3 || body.width < 20 {
        return;
    }
    if app.releases.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "还没有发行版喵~",
            "等作者发一个，或者按 r 再刷新一下嘛喵~",
        );
        return;
    }
    let indices = app.visible_release_indices();
    if indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "没找到发行版喵~",
            "按 / 改改关键词，或者按 Esc 离开筛选喵~",
        );
        return;
    }

    // 每张卡片两行，再空一行留呼吸感喵~
    let stride = 3u16;
    let rows = (body.height / stride).max(1) as usize;
    let selected_pos = indices
        .iter()
        .position(|index| *index == app.release_selected)
        .unwrap_or(0);
    let mut start = (app.page_scroll as usize).min(indices.len().saturating_sub(rows));
    if selected_pos < start {
        start = selected_pos;
    } else if selected_pos >= start + rows {
        start = selected_pos + 1 - rows;
    }
    app.page_scroll = start as u16;
    app.page_scroll_max = indices.len().saturating_sub(rows) as u16;
    let end = (start + rows).min(indices.len());
    if end >= indices.len() {
        app.maybe_load_more_releases();
    }
    for (offset, index) in indices[start..end].iter().copied().enumerate() {
        let release = &app.releases[index];
        let y = body.y + offset as u16 * stride;
        let card = Rect::new(body.x, y, body.width, 2);
        let action = Action::OpenReleaseDetail(index);
        let selected = index == app.release_selected;
        let hovered = app.hover.as_ref() == Some(&action);
        let accent = if release.draft {
            theme.color("red")
        } else if release.prerelease {
            theme.color("mauve")
        } else {
            theme.color("blue")
        };
        fill(
            frame,
            card,
            if selected {
                theme.color("surface1")
            } else if hovered {
                theme.color("surface0")
            } else {
                theme.color("mantle")
            },
        );
        fill(
            frame,
            Rect::new(card.x, card.y, 1, card.height),
            if selected || hovered {
                accent
            } else {
                theme.color("surface1")
            },
        );
        let tag_max = (card.width / 4).max(6) as usize;
        let tag_text = format::truncate(&release.tag_name, tag_max);
        let mut title = vec![
            Span::styled(
                format!("{} ", icons::TAG),
                Style::default().fg(theme.color("peach")),
            ),
            release_tag_pill(theme, &tag_text, accent),
            Span::styled("  ", Style::default()),
        ];
        if index == 0 {
            title.push(release_badge(icons::SPARKLE, "最新", theme.color("green")));
        }
        if release.prerelease {
            title.push(release_badge(icons::CLOCK, "预发布", theme.color("peach")));
        }
        if release.draft {
            title.push(release_badge(icons::WARNING, "草稿", theme.color("red")));
        }
        let badge_width = if index == 0 { 11 } else { 0 }
            + if release.prerelease { 13 } else { 0 }
            + if release.draft { 11 } else { 0 };
        let name_max = card
            .width
            .saturating_sub(tag_max as u16 + badge_width + 22)
            .max(6) as usize;
        title.push(Span::styled(
            format::truncate(&format::clean_text(release.title()), name_max),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ));
        frame.render_widget(
            Paragraph::new(Line::from(title)),
            Rect::new(card.x + 2, card.y, card.width.saturating_sub(16), 1),
        );
        frame.render_widget(
            Paragraph::new(format::relative_time(release.date()))
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(card.x, card.y, card.width.saturating_sub(3), 1),
        );

        let downloads: u64 = release
            .assets
            .iter()
            .map(|asset| asset.download_count)
            .sum();
        let summary = release
            .body
            .as_deref()
            .map(format::clean_text)
            .map(|body| body.trim().to_string())
            .filter(|body| !body.is_empty())
            .unwrap_or_else(|| "没有写发行说明喵~".to_string());
        let meta = format!(
            "{} {} 个附件 · {} 次下载",
            icons::ARCHIVE,
            release.assets.len(),
            format::human_count(downloads)
        );
        let meta_width = format::text_width(&meta) as u16;
        frame.render_widget(
            Paragraph::new(format::truncate(
                &summary,
                card.width.saturating_sub(meta_width + 5) as usize,
            ))
            .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(card.x + 2, card.y + 1, card.width.saturating_sub(2), 1),
        );
        frame.render_widget(
            Paragraph::new(meta)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(card.x, card.y + 1, card.width.saturating_sub(3), 1),
        );
        register(hits, card, action);
    }
}

fn draw_readme_panel(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    register(hits, area, Action::FocusRepoPane(RepoPane::Readme));
    let focused = app.repo_pane == RepoPane::Readme;
    let repo_name = app
        .page_repo
        .as_ref()
        .map(|repo| repo.display_full_name())
        .unwrap_or_default();
    let title = if app.readme_fullscreen {
        "README · 全屏喵~"
    } else {
        "README"
    };
    let path_label = app
        .readme
        .as_ref()
        .map(|readme| format::clean_text(&readme.path))
        .unwrap_or_default();
    let block = repo_panel(
        theme,
        area,
        focused || app.readme_fullscreen,
        icons::BOOK,
        title,
        &path_label,
    );
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let mut body = inner;
    if let Some(readme_url) = app.readme.as_ref().map(|readme| readme.html_url.clone()) {
        let open_label = icons::label(icons::EXTERNAL, "去 GitHub 看喵~");
        let open_width = format::text_width(&open_label) as u16 + 2;
        let full_label = icons::label(
            icons::EXPAND,
            if app.readme_fullscreen {
                "退出全屏喵~"
            } else {
                "全屏喵~"
            },
        );
        let full_width = format::text_width(&full_label) as u16 + 4;
        let toolbar = inner.width > open_width + full_width + 6 && inner.height >= 3;
        if toolbar {
            let open_rect = Rect::new(
                inner.x + inner.width.saturating_sub(open_width),
                inner.y,
                open_width,
                1,
            );
            let hovered = app.hover == Some(Action::OpenExternal(readme_url.clone()));
            frame.render_widget(
                Paragraph::new(open_label).style(if hovered {
                    Style::default().fg(theme.color("blue"))
                } else {
                    Style::default().fg(theme.color("overlay0"))
                }),
                open_rect,
            );
            register(hits, open_rect, Action::OpenExternal(readme_url));
            let full_x = open_rect.x.saturating_sub(full_width + 1);
            if full_x > inner.x + 8 {
                draw_button(
                    frame,
                    app,
                    theme,
                    hits,
                    Rect::new(full_x, inner.y, full_width, 1),
                    &full_label,
                    Action::ToggleReadmeFullscreen,
                    app.readme_fullscreen,
                );
            }
            body = Rect::new(
                inner.x,
                inner.y + 1,
                inner.width,
                inner.height.saturating_sub(1),
            );
        }
    }
    if let Some(loading) = app.readme_loading.as_ref()
        && loading == &repo_name
    {
        frame.render_widget(
            Paragraph::new(format!("{} 人家正在读 README 喵~...", app.spinner()))
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    let Some(readme) = app.readme.as_ref() else {
        draw_center_message(
            frame,
            theme,
            body,
            "README 还没到喵~",
            "点一下刷新，或者稍后再看看嘛喵~",
        );
        return;
    };
    let lines = markdown_lines(&readme.content, body.width as usize, theme);
    app.readme_scroll_max = lines.len().saturating_sub(body.height as usize) as u16;
    app.readme_scroll = app.readme_scroll.min(app.readme_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.readme_scroll, 0)),
        body,
    );
}

fn file_icon(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".markdown") {
        icons::BOOK
    } else if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".gif")
        || lower.ends_with(".webp")
        || lower.ends_with(".svg")
        || lower.ends_with(".ico")
    {
        icons::IMAGE
    } else if lower.ends_with(".zip")
        || lower.ends_with(".tar")
        || lower.ends_with(".gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".xz")
        || lower.ends_with(".7z")
    {
        icons::ARCHIVE
    } else if lower.ends_with(".sh")
        || lower.ends_with(".bash")
        || lower.ends_with(".zsh")
        || lower.ends_with(".fish")
        || lower.ends_with(".ps1")
    {
        icons::TERMINAL
    } else if lower.ends_with(".rs")
        || lower.ends_with(".py")
        || lower.ends_with(".js")
        || lower.ends_with(".jsx")
        || lower.ends_with(".ts")
        || lower.ends_with(".tsx")
        || lower.ends_with(".go")
        || lower.ends_with(".java")
        || lower.ends_with(".c")
        || lower.ends_with(".cpp")
        || lower.ends_with(".h")
        || lower.ends_with(".hpp")
        || lower.ends_with(".toml")
        || lower.ends_with(".json")
        || lower.ends_with(".yaml")
        || lower.ends_with(".yml")
        || lower.ends_with(".html")
        || lower.ends_with(".css")
        || lower.ends_with(".lua")
    {
        icons::CODE_FILE
    } else if lower.ends_with(".lock") {
        icons::LOCK
    } else {
        icons::FILE
    }
}

/// 给文件小图标配一点 Catppuccin 颜色，目录和普通文件一眼就能区分喵~
fn file_icon_color(name: &str, theme: &Theme) -> Color {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt") {
        theme.color("lavender")
    } else if lower.ends_with(".rs") {
        theme.color("peach")
    } else if lower.ends_with(".py") {
        theme.color("yellow")
    } else if lower.ends_with(".js") || lower.ends_with(".jsx") {
        theme.color("yellow")
    } else if lower.ends_with(".ts") || lower.ends_with(".tsx") {
        theme.color("blue")
    } else if lower.ends_with(".go") {
        theme.color("sapphire")
    } else if lower.ends_with(".json")
        || lower.ends_with(".toml")
        || lower.ends_with(".yaml")
        || lower.ends_with(".yml")
    {
        theme.color("green")
    } else if lower.ends_with(".sh")
        || lower.ends_with(".bash")
        || lower.ends_with(".zsh")
        || lower.ends_with(".fish")
    {
        theme.color("teal")
    } else if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".gif")
        || lower.ends_with(".webp")
        || lower.ends_with(".svg")
    {
        theme.color("pink")
    } else if lower.ends_with(".zip")
        || lower.ends_with(".tar")
        || lower.ends_with(".gz")
        || lower.ends_with(".tgz")
    {
        theme.color("maroon")
    } else if lower.ends_with(".lock") {
        theme.color("overlay0")
    } else {
        theme.color("overlay1")
    }
}

fn inline_segments(text: &str, base: Style, theme: &Theme) -> Vec<(String, Style)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(String, Style)> = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '\\' && index + 1 < chars.len() {
            plain.push(chars[index + 1]);
            index += 2;
            continue;
        }
        if ch == '!'
            && chars.get(index + 1) == Some(&'[')
            && let Some((alt, url, next)) = parse_link(&chars, index + 1)
        {
            flush_plain(&mut out, &mut plain, base);
            push_image_chip(&mut out, &alt, &url, base, theme);
            index = next;
            continue;
        }
        if ch == '['
            && let Some((label, url, next)) = parse_link(&chars, index)
        {
            flush_plain(&mut out, &mut plain, base);
            let style = base
                .fg(theme.color("blue"))
                .add_modifier(Modifier::UNDERLINED);
            let inner = inline_segments(&label, style, theme);
            let has_text = inner.iter().any(|(text, _)| !text.trim().is_empty());
            out.extend(inner);
            if has_text && (url.starts_with("http://") || url.starts_with("https://")) {
                out.push((" ↗".to_string(), base.fg(theme.color("blue"))));
            }
            index = next;
            continue;
        }
        if ch == '`'
            && let Some(end) = chars[index + 1..].iter().position(|item| *item == '`')
        {
            let end = index + 1 + end;
            let code: String = chars[index + 1..end].iter().collect();
            flush_plain(&mut out, &mut plain, base);
            if !code.is_empty() {
                out.push((
                    format!(" {code} "),
                    base.fg(theme.color("green")).bg(theme.color("surface0")),
                ));
            }
            index = end + 1;
            continue;
        }
        if ch == '<'
            && let Some(end) = chars[index + 1..].iter().position(|item| *item == '>')
        {
            let end = index + 1 + end;
            let inner: String = chars[index + 1..end].iter().collect();
            flush_plain(&mut out, &mut plain, base);
            if inner.starts_with("http://")
                || inner.starts_with("https://")
                || inner.starts_with("mailto:")
            {
                out.push((
                    inner,
                    base.fg(theme.color("blue"))
                        .add_modifier(Modifier::UNDERLINED),
                ));
            } else if let Some(src) = html_image_source(&inner) {
                push_image_chip(&mut out, "", &src, base, theme);
            }
            index = end + 1;
            continue;
        }
        if ch == '*' || ch == '_' {
            let double = chars.get(index + 1) == Some(&ch);
            let marker_len = if double { 2 } else { 1 };
            let after_word = index > 0 && chars[index - 1].is_alphanumeric();
            if !(ch == '_' && after_word)
                && let Some(end) = find_marker(&chars, index + marker_len, marker_len, ch)
                && end > index + marker_len
            {
                let inner: String = chars[index + marker_len..end].iter().collect();
                flush_plain(&mut out, &mut plain, base);
                let style = base.add_modifier(if double {
                    Modifier::BOLD
                } else {
                    Modifier::ITALIC
                });
                out.extend(inline_segments(&inner, style, theme));
                index = end + marker_len;
                continue;
            }
        }
        if ch == '~'
            && chars.get(index + 1) == Some(&'~')
            && let Some(end) = find_marker(&chars, index + 2, 2, '~')
            && end > index + 2
        {
            let inner: String = chars[index + 2..end].iter().collect();
            flush_plain(&mut out, &mut plain, base);
            out.extend(inline_segments(
                &inner,
                base.add_modifier(Modifier::CROSSED_OUT),
                theme,
            ));
            index = end + 2;
            continue;
        }
        if ch == 'h'
            && (starts_with(&chars, index, "https://") || starts_with(&chars, index, "http://"))
        {
            let mut end = index;
            while end < chars.len() && !chars[end].is_whitespace() {
                end += 1;
            }
            flush_plain(&mut out, &mut plain, base);
            let url: String = chars[index..end].iter().collect();
            out.push((
                url,
                base.fg(theme.color("blue"))
                    .add_modifier(Modifier::UNDERLINED),
            ));
            index = end;
            continue;
        }
        plain.push(if ch == '\t' { ' ' } else { ch });
        index += 1;
    }
    flush_plain(&mut out, &mut plain, base);
    out
}

fn push_image_chip(
    out: &mut Vec<(String, Style)>,
    alt: &str,
    url: &str,
    base: Style,
    theme: &Theme,
) {
    if is_badge_url(url) {
        return;
    }
    let label = alt.trim();
    let text = if label.is_empty() {
        if url.starts_with("http") {
            "图片".to_string()
        } else {
            format!("图片 {url}")
        }
    } else {
        format!("图片 {label}")
    };
    out.push((
        format!(" {} {text} ", icons::IMAGE),
        base.fg(theme.color("mauve")).bg(theme.color("surface0")),
    ));
}

fn is_badge_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    [
        "img.shields.io",
        "shields.io",
        "badgen.net",
        "badge",
        "travis-ci",
        "codecov",
        "coveralls",
        "cirrus-ci",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn html_image_source(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    if !lower.trim_start().starts_with("img") {
        return None;
    }
    let start = lower.find("src")?;
    let rest = tag.get(start + 3..)?;
    let equal = rest.find('=')?;
    let value = rest.get(equal + 1..)?.trim_start();
    let quote = value.chars().next()?;
    if quote == '"' || quote == '\'' {
        let end = value.get(1..)?.find(quote)?;
        Some(value.get(1..1 + end)?.to_string())
    } else {
        Some(
            value
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_end_matches('>')
                .to_string(),
        )
    }
}

fn flush_plain(out: &mut Vec<(String, Style)>, plain: &mut String, style: Style) {
    if !plain.is_empty() {
        out.push((std::mem::take(plain), style));
    }
}

fn starts_with(chars: &[char], index: usize, needle: &str) -> bool {
    needle
        .chars()
        .enumerate()
        .all(|(offset, ch)| chars.get(index + offset) == Some(&ch))
}

fn find_marker(chars: &[char], from: usize, len: usize, mark: char) -> Option<usize> {
    let mut index = from;
    while index + len <= chars.len() {
        if chars[index..index + len].iter().all(|ch| *ch == mark) {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn parse_link(chars: &[char], start: usize) -> Option<(String, String, usize)> {
    if chars.get(start) != Some(&'[') {
        return None;
    }
    let mut label = String::new();
    let mut depth = 0usize;
    let mut index = start;
    while index < chars.len() {
        match chars[index] {
            '[' => {
                depth += 1;
                if depth > 1 {
                    label.push('[');
                }
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                label.push(']');
            }
            _ => label.push(chars[index]),
        }
        index += 1;
    }
    if depth != 0 || chars.get(index + 1) != Some(&'(') {
        return None;
    }
    let mut url = String::new();
    let mut paren = 1usize;
    let mut cursor = index + 2;
    while cursor < chars.len() {
        match chars[cursor] {
            '(' => {
                paren += 1;
                url.push('(');
            }
            ')' => {
                paren -= 1;
                if paren == 0 {
                    break;
                }
                url.push(')');
            }
            _ => url.push(chars[cursor]),
        }
        cursor += 1;
    }
    if paren != 0 {
        return None;
    }
    Some((label, url, cursor + 1))
}

fn horizontal_rule(width: usize, theme: &Theme) -> Line<'static> {
    if width < 12 {
        return Line::from(Span::styled(
            "─".repeat(width),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    let left = (width - 3) / 2;
    let right = width - 3 - left;
    let mut spans = vec![Span::styled(
        "─".repeat(left),
        Style::default().fg(theme.color("overlay0")),
    )];
    spans.push(Span::styled(
        " ◆ ",
        Style::default()
            .fg(theme.color("pink"))
            .add_modifier(Modifier::BOLD),
    ));
    spans.push(Span::styled(
        "─".repeat(right),
        Style::default().fg(theme.color("surface2")),
    ));
    Line::from(spans)
}

fn wrap_styled(
    segments: &[(String, Style)],
    width: usize,
    max_lines: usize,
) -> Vec<Vec<Span<'static>>> {
    let width = width.max(4);
    let mut lines: Vec<Vec<Span<'static>>> = vec![Vec::new()];
    let mut used = 0usize;
    for (text, style) in segments {
        let mut chunk = String::new();
        let mut space: Option<bool> = None;
        for ch in text.chars() {
            let is_space = ch == ' ' || ch == '\t';
            if space.is_some_and(|state| state != is_space) {
                emit_chunk(
                    &mut lines,
                    &mut used,
                    &mut chunk,
                    space == Some(true),
                    *style,
                    width,
                );
            }
            if chunk.is_empty() {
                space = Some(is_space);
            }
            chunk.push(ch);
        }
        if !chunk.is_empty() {
            emit_chunk(
                &mut lines,
                &mut used,
                &mut chunk,
                space == Some(true),
                *style,
                width,
            );
        }
    }
    lines.truncate(max_lines.max(1));
    lines
}

// 代码块按字符硬换行，前导空格和缩进都要留着喵~
fn wrap_code(segments: &[(String, Style)], width: usize) -> Vec<Vec<Span<'static>>> {
    let width = width.max(1);
    let mut lines: Vec<Vec<Span<'static>>> = vec![Vec::new()];
    let mut used = 0usize;
    for (text, style) in segments {
        for ch in text.chars() {
            let char_width = format::text_width(&ch.to_string());
            if used + char_width > width && used > 0 {
                lines.push(Vec::new());
                used = 0;
            }
            lines
                .last_mut()
                .unwrap()
                .push(Span::styled(ch.to_string(), *style));
            used += char_width;
        }
    }
    lines
}

fn emit_chunk(
    lines: &mut Vec<Vec<Span<'static>>>,
    used: &mut usize,
    chunk: &mut String,
    is_space: bool,
    style: Style,
    width: usize,
) {
    let text = std::mem::take(chunk);
    let chunk_width = format::text_width(&text);
    if is_space {
        if *used == 0 || *used + chunk_width > width {
            return;
        }
        lines.last_mut().unwrap().push(Span::styled(text, style));
        *used += chunk_width;
        return;
    }
    if *used > 0 && *used + chunk_width > width {
        lines.push(Vec::new());
        *used = 0;
    }
    if chunk_width > width {
        for ch in text.chars() {
            let char_width = format::text_width(&ch.to_string());
            if *used + char_width > width && *used > 0 {
                lines.push(Vec::new());
                *used = 0;
            }
            lines
                .last_mut()
                .unwrap()
                .push(Span::styled(ch.to_string(), style));
            *used += char_width;
        }
        return;
    }
    lines.last_mut().unwrap().push(Span::styled(text, style));
    *used += chunk_width;
}

fn prefixed_lines(
    prefix: &[Span<'static>],
    segments: &[(String, Style)],
    width: usize,
    max_lines: usize,
) -> Vec<Line<'static>> {
    let prefix_width = prefix
        .iter()
        .map(|span| format::text_width(&span.content))
        .sum::<usize>();
    let body_width = width.saturating_sub(prefix_width).max(4);
    let wrapped = wrap_styled(segments, body_width, max_lines);
    let indent = " ".repeat(prefix_width);
    wrapped
        .into_iter()
        .enumerate()
        .map(|(row, spans)| {
            let mut line = if row == 0 {
                prefix.to_vec()
            } else {
                vec![Span::raw(indent.clone())]
            };
            line.extend(spans);
            Line::from(line)
        })
        .collect()
}

fn code_segments(line: &str, lang: &str, theme: &Theme) -> Vec<(String, Style)> {
    let lang = lang.to_ascii_lowercase();
    let comment = match lang.as_str() {
        "sh" | "bash" | "zsh" | "py" | "python" | "toml" | "yaml" | "yml" | "ruby" => "#",
        "sql" | "lua" | "haskell" => "--",
        _ => "//",
    };
    let base = Style::default().fg(theme.color("subtext1"));
    let comment_style = base
        .fg(theme.color("overlay0"))
        .add_modifier(Modifier::ITALIC);
    let string_style = base.fg(theme.color("green"));
    let number_style = base.fg(theme.color("peach"));
    let keyword_style = base.fg(theme.color("mauve")).add_modifier(Modifier::BOLD);
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<(String, Style)> = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < chars.len() {
        if starts_with(&chars, index, comment) {
            flush_plain(&mut out, &mut plain, base);
            let rest: String = chars[index..].iter().collect();
            out.push((rest, comment_style));
            break;
        }
        let ch = chars[index];
        if ch == '"' || ch == '\'' || ch == '`' {
            flush_plain(&mut out, &mut plain, base);
            let mut cursor = index + 1;
            let mut text = String::new();
            text.push(ch);
            while cursor < chars.len() {
                text.push(chars[cursor]);
                if chars[cursor] == '\\' && cursor + 1 < chars.len() {
                    cursor += 1;
                    text.push(chars[cursor]);
                } else if chars[cursor] == ch {
                    cursor += 1;
                    break;
                }
                cursor += 1;
            }
            out.push((text, string_style));
            index = cursor;
            continue;
        }
        if ch.is_ascii_digit() && (index == 0 || !chars[index - 1].is_alphanumeric()) {
            flush_plain(&mut out, &mut plain, base);
            let mut cursor = index;
            let mut text = String::new();
            while cursor < chars.len()
                && (chars[cursor].is_ascii_alphanumeric() || matches!(chars[cursor], '.' | '_'))
            {
                text.push(chars[cursor]);
                cursor += 1;
            }
            out.push((text, number_style));
            index = cursor;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            flush_plain(&mut out, &mut plain, base);
            let mut cursor = index;
            let mut word = String::new();
            while cursor < chars.len() && (chars[cursor].is_alphanumeric() || chars[cursor] == '_')
            {
                word.push(chars[cursor]);
                cursor += 1;
            }
            let style = if is_code_keyword(&word.to_ascii_lowercase()) {
                keyword_style
            } else {
                base
            };
            out.push((word, style));
            index = cursor;
            continue;
        }
        plain.push(ch);
        index += 1;
    }
    flush_plain(&mut out, &mut plain, base);
    if out.is_empty() {
        out.push((String::new(), base));
    }
    out
}

fn task_check(line: &str) -> Option<bool> {
    let line = line.trim_start();
    for (prefix, done) in [
        ("- [x] ", true),
        ("* [x] ", true),
        ("- [X] ", true),
        ("* [X] ", true),
        ("- [ ] ", false),
        ("* [ ] ", false),
    ] {
        if line.starts_with(prefix) {
            return Some(done);
        }
    }
    None
}

fn task_progress_line(done: usize, total: usize, width: usize, theme: &Theme) -> Line<'static> {
    if width < 24 {
        return Line::from(vec![
            Span::styled(
                format!("{} ", icons::CHECK_SQUARE),
                Style::default().fg(theme.color("green")),
            ),
            Span::styled(
                format!("任务 {done}/{total}"),
                Style::default().fg(theme.color("subtext0")),
            ),
        ]);
    }
    let bar = width.saturating_sub(22).clamp(4, 20);
    let filled = (done * bar).checked_div(total).unwrap_or(0);
    let mut spans = vec![
        Span::styled(
            format!("{} ", icons::CHECK_SQUARE),
            Style::default().fg(theme.color("green")),
        ),
        Span::styled("任务 ", Style::default().fg(theme.color("subtext0"))),
        Span::styled(
            format!("{done}/{total} "),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    spans.push(Span::styled(
        "█".repeat(filled),
        Style::default().fg(theme.color("green")),
    ));
    spans.push(Span::styled(
        "░".repeat(bar - filled),
        Style::default().fg(theme.color("surface2")),
    ));
    let percent = (done * 100).checked_div(total).unwrap_or(0);
    spans.push(Span::styled(
        format!(" {percent}%"),
        Style::default().fg(theme.color("overlay0")),
    ));
    Line::from(spans)
}

fn code_accent(lang: &str, theme: &Theme) -> Color {
    match lang.to_ascii_lowercase().as_str() {
        "rust" => theme.color("peach"),
        "py" | "python" => theme.color("blue"),
        "js" | "javascript" | "ts" | "typescript" => theme.color("yellow"),
        "sh" | "bash" | "zsh" | "console" => theme.color("green"),
        "json" | "toml" | "yaml" | "yml" => theme.color("lavender"),
        "sql" => theme.color("mauve"),
        "html" | "css" => theme.color("sapphire"),
        _ => theme.color("blue"),
    }
}

fn is_code_keyword(word: &str) -> bool {
    matches!(
        word,
        "fn" | "let"
            | "mut"
            | "pub"
            | "use"
            | "mod"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "for"
            | "while"
            | "loop"
            | "if"
            | "else"
            | "match"
            | "return"
            | "self"
            | "async"
            | "await"
            | "move"
            | "where"
            | "const"
            | "static"
            | "type"
            | "def"
            | "class"
            | "import"
            | "from"
            | "as"
            | "try"
            | "except"
            | "finally"
            | "with"
            | "lambda"
            | "pass"
            | "raise"
            | "in"
            | "is"
            | "not"
            | "and"
            | "or"
            | "none"
            | "true"
            | "false"
            | "null"
            | "nil"
            | "function"
            | "var"
            | "new"
            | "this"
            | "throw"
            | "catch"
            | "export"
            | "default"
            | "interface"
            | "extends"
            | "package"
            | "func"
            | "go"
            | "defer"
            | "select"
            | "case"
            | "switch"
            | "break"
            | "continue"
            | "echo"
            | "cd"
            | "local"
            | "then"
            | "fi"
            | "done"
            | "do"
            | "esac"
            | "insert"
            | "update"
            | "delete"
    )
}

fn heading_level(line: &str) -> Option<usize> {
    let level = line.chars().take_while(|ch| *ch == '#').count();
    ((1..=6).contains(&level) && line[level..].starts_with(' ')).then_some(level)
}

fn is_table_start(lines: &[&str], index: usize) -> bool {
    lines[index].contains('|')
        && lines
            .get(index + 1)
            .is_some_and(|next| is_table_separator(next))
}

fn is_block_start(lines: &[&str], index: usize) -> bool {
    let candidate = lines[index].trim();
    candidate.is_empty()
        || candidate.starts_with("<!--")
        || candidate.starts_with('>')
        || heading_level(candidate).is_some()
        || candidate.starts_with("```")
        || candidate.starts_with("~~~")
        || is_horizontal_rule(candidate)
        || list_marker(candidate).is_some()
        || is_table_start(lines, index)
}

pub(crate) fn markdown_lines(text: &str, width: usize, theme: &Theme) -> Vec<Line<'static>> {
    let width = width.max(10);
    let mut out: Vec<Line<'static>> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut done = 0;
    let mut total = 0;
    for line in &lines {
        if let Some(state) = task_check(line) {
            total += 1;
            done += usize::from(state);
        }
    }
    let mut task_banner = false;
    let mut index = 0;
    while index < lines.len() && out.len() < 4000 {
        let raw = lines[index].trim_end();
        let trimmed = raw.trim_start();
        let indent = raw.len().saturating_sub(trimmed.len());

        if trimmed.is_empty() {
            if out.last().is_some_and(|line| line.width() > 0) {
                out.push(Line::default());
            }
            index += 1;
            continue;
        }
        if trimmed.starts_with("<!--") {
            while index < lines.len() && !lines[index].contains("-->") {
                index += 1;
            }
            index += 1;
            continue;
        }
        let fence = if trimmed.starts_with("```") {
            Some("```")
        } else if trimmed.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        if let Some(fence) = fence {
            let lang = trimmed.trim_start_matches(['`', '~']).trim().to_string();
            let accent = code_accent(&lang, theme);
            let label = if lang.is_empty() {
                " code ".to_string()
            } else {
                format!(" {lang} ")
            };
            let label = format::truncate(&label, width.saturating_sub(2));
            let label_width = format::text_width(&label);
            let card_bg = Style::default().bg(theme.color("surface0"));
            let mut top = vec![
                Span::styled("╭", card_bg.fg(theme.color("surface2"))),
                Span::styled(label, card_bg.fg(accent).add_modifier(Modifier::BOLD)),
            ];
            top.push(Span::styled(
                "─".repeat(width.saturating_sub(label_width + 2)),
                card_bg.fg(accent),
            ));
            top.push(Span::styled("╮", card_bg.fg(theme.color("surface2"))));
            out.push(Line::from(top));
            index += 1;
            let mut count = 0;
            while index < lines.len() && !lines[index].trim_start().starts_with(fence) {
                let source = lines[index].replace('\t', "    ");
                let mut segments = code_segments(&source, &lang, theme);
                for (_, style) in segments.iter_mut() {
                    *style = style.bg(theme.color("surface0"));
                }
                for chunk in wrap_code(&segments, width.saturating_sub(3)) {
                    let mut spans = vec![
                        Span::styled("│", card_bg.fg(accent)),
                        Span::styled(" ", card_bg),
                    ];
                    let mut used = 2usize;
                    for span in chunk {
                        used += format::text_width(&span.content);
                        spans.push(span);
                    }
                    spans.push(Span::styled(
                        " ".repeat(width.saturating_sub(used + 1)),
                        card_bg,
                    ));
                    spans.push(Span::styled("│", card_bg.fg(theme.color("surface2"))));
                    out.push(Line::from(spans));
                }
                index += 1;
                count += 1;
                if count >= 300 || out.len() >= 4000 {
                    break;
                }
            }
            if index < lines.len() && lines[index].trim_start().starts_with(fence) {
                index += 1;
            }
            let mut bottom = vec![Span::styled("╰", card_bg.fg(theme.color("surface2")))];
            bottom.push(Span::styled(
                "─".repeat(width.saturating_sub(2)),
                card_bg.fg(accent),
            ));
            bottom.push(Span::styled("╯", card_bg.fg(theme.color("surface2"))));
            out.push(Line::from(bottom));
            out.push(Line::default());
            continue;
        }
        if trimmed.contains('|')
            && lines
                .get(index + 1)
                .is_some_and(|next| is_table_separator(next))
        {
            let mut rows = Vec::new();
            while index < lines.len()
                && lines[index].contains('|')
                && !lines[index].trim().is_empty()
            {
                rows.push(lines[index]);
                index += 1;
            }
            out.extend(render_markdown_table(&rows, width, theme));
            out.push(Line::default());
            continue;
        }
        if is_horizontal_rule(trimmed) {
            out.push(horizontal_rule(width, theme));
            index += 1;
            continue;
        }
        if trimmed.starts_with('>') {
            let mut quote = Vec::new();
            while index < lines.len() && lines[index].trim_start().starts_with('>') {
                let content = lines[index]
                    .trim_start()
                    .trim_start_matches('>')
                    .trim_start()
                    .to_string();
                quote.push(content);
                index += 1;
            }
            let first = quote.first().cloned().unwrap_or_default();
            let callout = if first.starts_with("[!") && first.contains(']') {
                let end = first.find(']').unwrap_or(2);
                let label = first[2..end].to_ascii_uppercase();
                let rest = first[end + 1..].trim().to_string();
                Some((label, rest))
            } else {
                None
            };
            let style = Style::default()
                .fg(theme.color("overlay1"))
                .add_modifier(Modifier::ITALIC);
            let (prefix, body) = if let Some((label, rest)) = callout {
                let (icon, color) = match label.as_str() {
                    "NOTE" => (icons::INFO, theme.color("blue")),
                    "TIP" => (icons::FLAME, theme.color("green")),
                    "IMPORTANT" => (icons::WARNING, theme.color("mauve")),
                    "WARNING" => (icons::WARNING, theme.color("yellow")),
                    _ => (icons::WARNING, theme.color("red")),
                };
                let prefix = vec![Span::styled(
                    "┃ ",
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                )];
                out.push(Line::from(vec![
                    prefix[0].clone(),
                    Span::styled(
                        format!(" {icon} {label} "),
                        Style::default()
                            .fg(theme.on_accent())
                            .bg(color)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
                if !rest.is_empty() {
                    let segments = inline_segments(&rest, style, theme);
                    out.extend(prefixed_lines(&prefix, &segments, width, 10));
                }
                quote.remove(0);
                (prefix, quote)
            } else {
                (
                    vec![Span::styled(
                        "▎ ",
                        Style::default().fg(theme.color("overlay0")),
                    )],
                    quote,
                )
            };
            for line in body.iter().filter(|line| !line.is_empty()) {
                let segments = inline_segments(line, style, theme);
                out.extend(prefixed_lines(&prefix, &segments, width, 30));
            }
            out.push(Line::default());
            continue;
        }
        if let Some(level) = heading_level(trimmed) {
            let text = trimmed[level..].trim().trim_end_matches('#').trim_end();
            let (start, prefix, rule) = match level {
                1 => (
                    theme.color("blue"),
                    vec![Span::styled(
                        "▌ ",
                        Style::default()
                            .fg(theme.color("blue"))
                            .add_modifier(Modifier::BOLD),
                    )],
                    Some(("━", width.min(90), true)),
                ),
                2 => (
                    theme.color("lavender"),
                    vec![Span::styled(
                        "▎ ",
                        Style::default().fg(theme.color("mauve")),
                    )],
                    Some(("─", width.min(60), false)),
                ),
                3 => (
                    theme.color("peach"),
                    vec![Span::styled(
                        "▍ ",
                        Style::default().fg(theme.color("peach")),
                    )],
                    None,
                ),
                _ => (
                    theme.color("subtext0"),
                    vec![
                        Span::raw("  "),
                        Span::styled("· ", Style::default().fg(theme.color("overlay0"))),
                    ],
                    None,
                ),
            };
            let style = Style::default().fg(start).add_modifier(if level <= 3 {
                Modifier::BOLD
            } else {
                Modifier::empty()
            });
            let segments = inline_segments(text, style, theme);
            out.extend(prefixed_lines(&prefix, &segments, width, 8));
            if let Some((glyph, rule_width, strong)) = rule {
                let color = if strong {
                    start
                } else {
                    theme.color("surface2")
                };
                out.push(Line::from(Span::styled(
                    glyph.repeat(rule_width),
                    Style::default().fg(color),
                )));
            } else {
                out.push(Line::default());
            }
            index += 1;
            continue;
        }
        if let Some((marker, rest)) = list_marker(trimmed) {
            let level = (indent / 2).min(6);
            let mut prefix = vec![Span::raw("  ".repeat(level))];
            let marker_text = marker.trim();
            let task = marker_text == "[ ]" || marker_text == "[x]";
            let text_style = if task {
                if !task_banner {
                    out.push(task_progress_line(done, total, width, theme));
                    task_banner = true;
                }
                let done = marker_text == "[x]";
                prefix.push(Span::styled(
                    format!(
                        "{} ",
                        if done {
                            icons::CHECK_SQUARE
                        } else {
                            icons::SQUARE
                        }
                    ),
                    Style::default().fg(if done {
                        theme.color("green")
                    } else {
                        theme.color("overlay0")
                    }),
                ));
                if done {
                    Style::default()
                        .fg(theme.color("overlay0"))
                        .add_modifier(Modifier::CROSSED_OUT)
                } else {
                    Style::default().fg(theme.color("subtext0"))
                }
            } else {
                let color = match level + 1 {
                    1 => theme.color("blue"),
                    2 => theme.color("mauve"),
                    3 => theme.color("peach"),
                    _ => theme.color("overlay1"),
                };
                if marker_text == "•" {
                    let glyph = match level {
                        0 => "●",
                        1 => "○",
                        2 => "▪",
                        _ => "·",
                    };
                    prefix.push(Span::styled(
                        format!("{glyph} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ));
                } else {
                    prefix.push(Span::styled(
                        marker,
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ));
                }
                Style::default().fg(theme.color("subtext0"))
            };
            let segments = inline_segments(rest, text_style, theme);
            out.extend(prefixed_lines(&prefix, &segments, width, 40));
            index += 1;
            continue;
        }

        let mut paragraph = String::new();
        while index < lines.len() {
            let first = paragraph.is_empty();
            if !first && is_block_start(&lines, index) {
                break;
            }
            let candidate = lines[index].trim();
            if !first {
                paragraph.push(' ');
            }
            paragraph.push_str(candidate);
            index += 1;
        }
        let segments = inline_segments(
            &paragraph,
            Style::default().fg(theme.color("subtext0")),
            theme,
        );
        if segments.iter().all(|(text, _)| text.trim().is_empty()) {
            continue;
        }
        out.extend(prefixed_lines(&[], &segments, width, 60));
    }
    if out.len() >= 4000 && index < lines.len() {
        out.push(Line::default());
        out.push(Line::from(Span::styled(
            "…… 内容太长啦，后面省略喵~",
            Style::default()
                .fg(theme.color("overlay0"))
                .add_modifier(Modifier::ITALIC),
        )));
    }
    if out.is_empty() {
        out.push(Line::from("这里空空的，人家什么也没读到喵~"));
    }
    out
}

fn list_marker(line: &str) -> Option<(String, &str)> {
    for (marker, prefix) in [
        ("- [ ] ", "[ ] "),
        ("- [x] ", "[x] "),
        ("- [X] ", "[x] "),
        ("* [ ] ", "[ ] "),
        ("* [x] ", "[x] "),
        ("- ", "• "),
        ("* ", "• "),
        ("+ ", "• "),
    ] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some((prefix.to_string(), rest));
        }
    }
    let digits = line.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits > 0
        && digits <= 3
        && matches!(line.as_bytes().get(digits), Some(b'.') | Some(b')'))
        && line.as_bytes().get(digits + 1) == Some(&b' ')
    {
        return Some((
            format!("{}. ", &line[..digits]),
            line[digits + 2..].trim_start(),
        ));
    }
    None
}

fn is_horizontal_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact.len() >= 3
        && compact.chars().all(|ch| matches!(ch, '-' | '*' | '_'))
        && compact
            .chars()
            .next()
            .is_some_and(|first| compact.chars().all(|ch| ch == first))
}

fn is_table_separator(line: &str) -> bool {
    let cells = split_table_row(line);
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let cell = cell.trim();
            cell.contains('-') && cell.chars().all(|ch| ch == '-' || ch == ':')
        })
}

fn table_alignments(line: &str) -> Vec<Alignment> {
    split_table_row(line)
        .iter()
        .map(|cell| {
            let cell = cell.trim();
            if cell.starts_with(':') && cell.ends_with(':') {
                Alignment::Center
            } else if cell.ends_with(':') {
                Alignment::Right
            } else {
                Alignment::Left
            }
        })
        .collect()
}

fn split_table_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut in_code = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
            }
            '`' => {
                in_code = !in_code;
                cell.push(ch);
            }
            '|' if !in_code => {
                cells.push(strip_markdown_inline(cell.trim()));
                cell.clear();
            }
            _ => cell.push(ch),
        }
    }
    cells.push(strip_markdown_inline(cell.trim()));
    cells
}

fn pad_table_cell(text: &str, width: usize, align: Alignment) -> String {
    let text = format::truncate(text, width);
    let pad = width.saturating_sub(format::text_width(&text));
    match align {
        Alignment::Right => format!("{}{text}", " ".repeat(pad)),
        Alignment::Center => {
            let left = pad / 2;
            format!("{}{text}{}", " ".repeat(left), " ".repeat(pad - left))
        }
        _ => format!("{text}{}", " ".repeat(pad)),
    }
}

fn render_markdown_table(rows: &[&str], width: usize, theme: &Theme) -> Vec<Line<'static>> {
    if rows.len() < 2 {
        return Vec::new();
    }
    let header = split_table_row(rows[0]);
    let aligns = table_alignments(rows[1]);
    let body: Vec<Vec<String>> = rows
        .iter()
        .skip(2)
        .map(|row| split_table_row(row))
        .collect();
    let columns = header
        .len()
        .max(body.iter().map(Vec::len).max().unwrap_or(0));
    if columns == 0 {
        return Vec::new();
    }
    if width < 3 * columns + 1 {
        return rows
            .iter()
            .enumerate()
            .filter(|(row, _)| *row != 1)
            .flat_map(|(_, row)| {
                let text = split_table_row(row).join(" · ");
                format::wrap_text(&text, width, 12)
                    .into_iter()
                    .map(Line::from)
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    let mut widths: Vec<usize> = (0..columns)
        .map(|column| {
            std::iter::once(
                header
                    .get(column)
                    .map(|cell| format::text_width(cell))
                    .unwrap_or(0),
            )
            .chain(body.iter().map(|row| {
                row.get(column)
                    .map(|cell| format::text_width(cell))
                    .unwrap_or(0)
            }))
            .max()
            .unwrap_or(1)
            .clamp(2, 48)
        })
        .collect();
    let mut total = 1 + widths.iter().map(|cell| cell + 3).sum::<usize>();
    while total > width {
        let Some((slot, _)) = widths
            .iter()
            .enumerate()
            .filter(|(_, cell)| **cell > 2)
            .max_by_key(|(_, cell)| **cell)
        else {
            break;
        };
        widths[slot] -= 1;
        total -= 1;
    }

    let border_style = Style::default().fg(theme.color("overlay0"));
    let header_style = Style::default()
        .fg(theme.color("blue"))
        .bg(theme.color("surface0"))
        .add_modifier(Modifier::BOLD);
    let cell_style = Style::default().fg(theme.color("subtext0"));
    let border = |left: &str, middle: &str, right: &str| {
        let mut text = String::from(left);
        for (column, cell) in widths.iter().enumerate() {
            text.push_str(&"─".repeat(cell + 2));
            text.push_str(if column + 1 == widths.len() {
                right
            } else {
                middle
            });
        }
        Line::from(Span::styled(text, border_style))
    };
    let render_row = |cells: &[String], align: &[Alignment], style: Style| {
        // 斑马纹要把整行（连边框）一起涂满，不然背景块会断成一块块的喵~
        let edge_style = match style.bg {
            Some(bg) => border_style.bg(bg),
            None => border_style,
        };
        let wrapped: Vec<Vec<String>> = (0..columns)
            .map(|column| {
                let text = cells.get(column).cloned().unwrap_or_default();
                let chunks = format::wrap_text(&text, widths[column], 8);
                if chunks.is_empty() {
                    vec![String::new()]
                } else {
                    chunks
                }
            })
            .collect();
        let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);
        let mut lines = Vec::new();
        for row in 0..height {
            let mut spans = vec![Span::styled("│", edge_style)];
            for column in 0..columns {
                let text = wrapped[column].get(row).cloned().unwrap_or_default();
                let alignment = align.get(column).copied().unwrap_or(Alignment::Left);
                spans.push(Span::styled(
                    format!(" {} ", pad_table_cell(&text, widths[column], alignment)),
                    style,
                ));
                spans.push(Span::styled("│", edge_style));
            }
            lines.push(Line::from(spans));
        }
        lines
    };

    let mut out = vec![border("╭", "┬", "╮")];
    let header_align = aligns.clone();
    out.extend(render_row(&header, &header_align, header_style));
    out.push(border("├", "┼", "┤"));
    for (index, row) in body.iter().enumerate() {
        let style = if index % 2 == 1 {
            cell_style.bg(theme.color("surface0"))
        } else {
            cell_style
        };
        out.extend(render_row(row, &aligns, style));
    }
    out.push(border("╰", "┴", "╯"));
    out
}

fn strip_markdown_images(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '!' && chars.get(index + 1) == Some(&'[') {
            let mut cursor = index + 2;
            let mut depth = 1;
            while cursor < chars.len() && depth > 0 {
                match chars[cursor] {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                cursor += 1;
            }
            if chars.get(cursor) == Some(&'(') {
                cursor += 1;
                let mut paren = 1;
                while cursor < chars.len() && paren > 0 {
                    match chars[cursor] {
                        '(' => paren += 1,
                        ')' => paren -= 1,
                        _ => {}
                    }
                    cursor += 1;
                }
            }
            index = cursor;
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

pub(crate) fn strip_markdown_inline(text: &str) -> String {
    let text = strip_markdown_images(text);
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '!' if chars.peek() == Some(&'[') => {
                chars.next();
                let mut alt = String::new();
                let mut depth = 1;
                for inner in chars.by_ref() {
                    if inner == '[' {
                        depth += 1;
                    } else if inner == ']' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    alt.push(inner);
                }
                if chars.peek() == Some(&'(') {
                    chars.next();
                    for inner in chars.by_ref() {
                        if inner == ')' {
                            break;
                        }
                    }
                }
                out.push_str(&alt);
            }
            '[' => {
                let mut label = String::new();
                let mut found = false;
                for inner in chars.by_ref() {
                    if inner == ']' {
                        found = true;
                        break;
                    }
                    label.push(inner);
                }
                if found && chars.peek() == Some(&'(') {
                    chars.next();
                    for inner in chars.by_ref() {
                        if inner == ')' {
                            break;
                        }
                    }
                }
                out.push_str(&label);
            }
            '*' | '_' | '`' | '~' => {}
            '<' => {
                for inner in chars.by_ref() {
                    if inner == '>' {
                        break;
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    let cleaned = out.trim().to_string();
    format::clean_text(&cleaned)
}

const SETTINGS_CATEGORY_COUNTS: [usize; 6] = [3, 5, 5, 1, 2, 4];

/// 设置页：和发行版详情、帮助页同款——顶栏保存按钮 + 圆角 Hero 卡片 + 左右圆角面板喵~
fn draw_settings_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    app.layout.settings = inner;
    if inner.width < 56 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下设置页喵~",
        );
        return;
    }
    let category_index = app.settings_category.min(SETTINGS_CATEGORIES.len() - 1);
    let (category_name, category_icon) = SETTINGS_CATEGORIES[category_index];
    let accent = help_section_color(theme, category_index);
    let category_count = SETTINGS_CATEGORY_COUNTS[category_index];

    // ── 顶栏：标题 + 保存按钮喵~ ─────────────────────────
    let save_label = icons::label(icons::SAVE, "保存设置喵~");
    let save_width = format::text_width(&save_label) as u16 + 4;
    let save_x = inner.x + inner.width.saturating_sub(save_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(save_x, inner.y, save_width, 1),
        &save_label,
        Action::SaveConfig,
        true,
    );
    let title_width = save_x.saturating_sub(inner.x + 2);
    if title_width > 4 {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::SETTINGS),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    "设置喵~",
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(inner.x, inner.y, title_width, 1),
        );
    }

    // ── Hero 圆角卡片：当前分类、保存状态和提示喵~ ──────────
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 4);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let pill_text = format!("{category_icon} {category_name}");
    let pill_width = format::text_width(&pill_text) + 2;
    let status_spans = if app.config_dirty {
        vec![
            Span::styled(
                format!("{} ", icons::WARNING),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                "有改动还没保存喵~",
                Style::default()
                    .fg(theme.color("peach"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]
    } else {
        vec![
            Span::styled(
                format!("{} ", icons::CHECK),
                Style::default().fg(theme.color("green")),
            ),
            Span::styled(
                "设置都保存好啦喵~",
                Style::default()
                    .fg(theme.color("green"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]
    };
    let status_width = help_spans_width(&status_spans);
    let mut heading = vec![
        Span::styled(
            format!(" {pill_text} "),
            Style::default()
                .bg(accent)
                .fg(theme.on_accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
    ];
    let subtitle_budget = (hero_width as usize).saturating_sub(pill_width + 2 + status_width + 2);
    if subtitle_budget >= 6 {
        heading.push(Span::styled(
            format::truncate("左边挑分类，右边改这一类的设置喵~", subtitle_budget),
            Style::default().fg(theme.color("subtext0")),
        ));
    }
    let pad = (hero_width as usize).saturating_sub(help_spans_width(&heading) + status_width);
    heading.push(Span::raw(" ".repeat(pad)));
    heading.extend(status_spans);
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let hint = format!(
        "{} 这个分类有 {} 项设置  ·  共 {} 个分类可以挑喵~",
        icons::INFO,
        category_count,
        SETTINGS_CATEGORIES.len()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&hint, hero_width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    // ── 内容区：左右圆角面板喵~ ──────────────────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let category_width = (content.width / 4).clamp(18, 24);
    let left = Rect::new(content.x, content.y, category_width, content.height);
    let right = Rect::new(
        content.x + category_width + 2,
        content.y,
        content.width.saturating_sub(category_width + 2),
        content.height,
    );

    let categories_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::COGS),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "分类喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 个 ", SETTINGS_CATEGORIES.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(categories_block.clone(), left);
    let categories_inner = categories_block.inner(left);
    if categories_inner.height >= 2 {
        let footer_y = categories_inner.y + categories_inner.height - 1;
        let list_area = Rect::new(
            categories_inner.x,
            categories_inner.y,
            categories_inner.width,
            categories_inner.height - 1,
        );
        draw_settings_categories(frame, app, theme, list_area, hits);
        frame.render_widget(
            Paragraph::new(format::truncate(
                "点分类也能换喵~",
                categories_inner.width as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(categories_inner.x, footer_y, categories_inner.width, 1),
        );
    } else {
        draw_settings_categories(frame, app, theme, categories_inner, hits);
    }

    if right.width < 16 || right.height < 3 {
        return;
    }
    let items_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(format!(" {category_icon} "), Style::default().fg(accent)),
            Span::styled(
                category_name.to_string(),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {category_count} 项 "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(items_block.clone(), right);
    let items_inner = items_block.inner(right);
    if items_inner.height < 2 {
        draw_settings_rows(frame, app, theme, hits, accent, items_inner);
    } else {
        let footer_y = items_inner.y + items_inner.height - 1;
        let rows_area = Rect::new(
            items_inner.x,
            items_inner.y,
            items_inner.width,
            items_inner.height - 1,
        );
        draw_settings_rows(frame, app, theme, hits, accent, rows_area);
        let footer = if app.config_dirty {
            "有改动还没保存，按 Ctrl+S 或点右上角「保存设置喵~」喵~"
        } else {
            "改完按 Ctrl+S 或点右上角「保存设置喵~」保存哦喵~"
        };
        let footer_color = if app.config_dirty {
            theme.color("peach")
        } else {
            theme.color("overlay0")
        };
        frame.render_widget(
            Paragraph::new(format::truncate(footer, items_inner.width as usize))
                .style(Style::default().fg(footer_color)),
            Rect::new(items_inner.x, footer_y, items_inner.width, 1),
        );
    }
}

fn draw_settings_categories(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height == 0 {
        return;
    }
    let selected = app.settings_category.min(SETTINGS_CATEGORIES.len() - 1);
    // 空间够的话分类之间隔一行，看起来软乎乎的喵~
    let step: u16 = if area.height as usize >= SETTINGS_CATEGORIES.len() * 2 {
        2
    } else {
        1
    };
    for (index, (label, icon)) in SETTINGS_CATEGORIES.iter().enumerate() {
        let y = area.y + index as u16 * step;
        if y >= area.y + area.height {
            break;
        }
        let rect = Rect::new(area.x, y, area.width, 1);
        let action = Action::SetSettingsCategory(index);
        let hovered = app.hover.as_ref() == Some(&action);
        let color = help_section_color(theme, index);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
            fill(frame, Rect::new(rect.x, rect.y, 1, 1), color);
        } else if hovered {
            fill(frame, rect, theme.color("mantle"));
        }
        let (title_color, title_weight) = if index == selected {
            (color, Modifier::BOLD)
        } else {
            (theme.color("subtext1"), Modifier::empty())
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("  {icon} "), Style::default().fg(color)),
                Span::styled(
                    format::truncate(label, rect.width.saturating_sub(5) as usize),
                    Style::default()
                        .fg(title_color)
                        .add_modifier(title_weight),
                ),
            ])),
            rect,
        );
        register(hits, rect, action);
    }
}

fn draw_settings_rows(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    accent: Color,
    rows_area: Rect,
) {
    if rows_area.width < 8 || rows_area.height == 0 {
        return;
    }
    let category_index = app.settings_category.min(SETTINGS_CATEGORIES.len() - 1);
    let category_count = SETTINGS_CATEGORY_COUNTS[category_index];
    let step: u16 = if rows_area.height as usize >= category_count * 2 {
        2
    } else {
        1
    };
    let row = |offset: usize| {
        Rect::new(
            rows_area.x,
            rows_area.y + offset as u16 * step,
            rows_area.width,
            1,
        )
    };
    let last_y = rows_area.y + rows_area.height;
    macro_rules! settings_card {
        ($index:expr, $call:expr) => {{
            let rect = row($index);
            if rect.y < last_y {
                fill(frame, rect, theme.color("surface0"));
                // 内容右移一格，别让图标贴着左边竖条喵~
                let content = Rect::new(
                    rect.x + 1,
                    rect.y,
                    rect.width.saturating_sub(1),
                    1,
                );
                ($call)(frame, &*app, theme, hits, content);
                if app.settings_row == $index {
                    fill(frame, Rect::new(rect.x, rect.y, 1, 1), accent);
                }
            }
        }};
    }
    match category_index {
        0 => {
            settings_card!(0, draw_settings_theme_row);
            settings_card!(
                1,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_toggle_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        1,
                        "透明背景喵~",
                        app.config.transparent,
                        Action::ToggleTransparent,
                    );
                }
            );
            settings_card!(2, draw_default_page_row);
        }
        1 => {
            settings_card!(
                0,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_toggle_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        0,
                        "文件树预览喵~",
                        app.config.show_file_tree,
                        Action::ToggleFileTree,
                    );
                }
            );
            settings_card!(
                1,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_toggle_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        1,
                        "README 预览喵~",
                        app.config.show_readme,
                        Action::ToggleReadme,
                    );
                }
            );
            settings_card!(
                2,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_toggle_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        2,
                        "语言图标喵~",
                        app.config.language_icons,
                        Action::ToggleLanguageIcons,
                    );
                }
            );
            settings_card!(3, draw_commit_limit_row);
            settings_card!(
                4,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_toggle_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        4,
                        "搜索包含 Fork喵~",
                        app.config.search_forks,
                        Action::ToggleSearchForks,
                    );
                }
            );
        }
        2 => {
            for (index, (label, kind)) in [
                ("仓库列表缓存喵~", TtlKind::Repositories),
                ("详情缓存喵~", TtlKind::Detail),
                ("搜索缓存喵~", TtlKind::Search),
            ]
            .into_iter()
            .enumerate()
            {
                settings_card!(
                    index,
                    |frame: &mut Frame,
                     app: &App,
                     theme: &Theme,
                     hits: &mut Vec<HitBox>,
                     rect: Rect| {
                        draw_ttl_row(
                            frame, app, theme, hits, rect, label, kind, index,
                        );
                    }
                );
            }
            settings_card!(
                3,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_action_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        3,
                        "清掉缓存喵~",
                        Action::ClearCache,
                        theme.color("red"),
                    );
                }
            );
            settings_card!(
                4,
                |frame: &mut Frame,
                 app: &App,
                 theme: &Theme,
                 hits: &mut Vec<HitBox>,
                 rect: Rect| {
                    draw_action_row(
                        frame,
                        app,
                        theme,
                        hits,
                        rect,
                        4,
                        "缓存管理喵~",
                        Action::OpenCacheManager,
                        theme.color("blue"),
                    );
                }
            );
        }
        3 => settings_card!(0, draw_proxy_row),
        4 => {
            settings_card!(0, draw_download_dir_row);
            settings_card!(1, draw_clone_dir_row);
        }
        5 => {
            for (index, (label, enabled, field)) in [
                (
                    "新建默认草稿喵~",
                    app.config.release_default_draft,
                    ReleaseField::Draft,
                ),
                (
                    "新建默认预发布喵~",
                    app.config.release_default_prerelease,
                    ReleaseField::Prerelease,
                ),
                (
                    "默认自动生成说明喵~",
                    app.config.release_default_generate_notes,
                    ReleaseField::GenerateNotes,
                ),
                (
                    "默认标记最新喵~",
                    app.config.release_default_latest,
                    ReleaseField::Latest,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                settings_card!(
                    index,
                    |frame: &mut Frame,
                     app: &App,
                     theme: &Theme,
                     hits: &mut Vec<HitBox>,
                     rect: Rect| {
                        draw_toggle_row(
                            frame,
                            app,
                            theme,
                            hits,
                            rect,
                            index,
                            label,
                            enabled,
                            Action::ToggleReleaseDefault(field),
                        );
                    }
                );
            }
        }
        _ => {}
    }
}

fn draw_settings_theme_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
) {
    let action = Action::OpenThemes;
    let selected = app.settings_row == 0;
    let hovered = app.hover.as_ref() == Some(&action);
    if selected || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new(icons::label(icons::PALETTE, "主题喵~"))
            .style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(rect.x + 1, rect.y, 16, 1),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::THEME),
                Style::default().fg(theme.color("pink")),
            ),
            Span::styled(
                app.theme.display_name().to_string(),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(rect.x + 17, rect.y, rect.width.saturating_sub(30), 1),
    );
    frame.render_widget(
        Paragraph::new("Enter 挑喵~")
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1),
    );
    register(hits, rect, action);
}

#[allow(clippy::too_many_arguments)]
fn draw_action_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    row: usize,
    label: &str,
    action: Action,
    color: Color,
) {
    let selected = app.settings_row == row;
    let hovered = app.hover.as_ref() == Some(&action);
    if selected || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    let icon = match action {
        Action::OpenCacheManager => icons::DATABASE,
        _ => icons::TRASH,
    };
    frame.render_widget(
        Paragraph::new(icons::label(icon, label))
            .style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
        Rect::new(rect.x + 1, rect.y, rect.width.saturating_sub(13), 1),
    );
    frame.render_widget(
        Paragraph::new("Enter 执行喵~")
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1),
    );
    register(hits, rect, action);
}

#[allow(clippy::too_many_arguments)]
fn draw_toggle_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    row: usize,
    label: &str,
    enabled: bool,
    action: Action,
) {
    let hovered = app.hover.as_ref() == Some(&action);
    if app.settings_row == row || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    let icon = if enabled {
        icons::CHECK_SQUARE
    } else {
        icons::SQUARE
    };
    frame.render_widget(
        Paragraph::new(format!("{icon} {label}")).style(if enabled {
            Style::default()
                .fg(theme.color("green"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext1"))
        }),
        Rect::new(rect.x + 1, rect.y, rect.width.saturating_sub(12), 1),
    );
    frame.render_widget(
        Paragraph::new(if enabled {
            "已开启喵~"
        } else {
            "已关闭喵~"
        })
        .alignment(Alignment::Right)
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1),
    );
    register(hits, rect, action);
}

fn draw_download_dir_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
) {
    register(hits, rect, Action::SetSettingsRow(0));
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(0));
    if app.settings_row == 0 || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new("下载目录喵~").style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(rect.x + 1, rect.y, 12, 1),
    );
    if app.editing_download_dir {
        let input_width = rect.width.saturating_sub(14);
        let (visible, cursor_column) = visible_input(&app.download_input, true, input_width);
        frame.render_widget(
            Paragraph::new(visible).style(Style::default().fg(theme.color("text"))),
            Rect::new(rect.x + 13, rect.y, input_width, 1),
        );
        let x = rect
            .x
            .saturating_add(13)
            .saturating_add(cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, rect.y));
        return;
    }
    let path = format::truncate(
        &app.download_path_label(),
        rect.width.saturating_sub(31) as usize,
    );
    frame.render_widget(
        Paragraph::new(path).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(rect.x + 13, rect.y, rect.width.saturating_sub(32), 1),
    );
    let edit_action = Action::StartDownloadDirEdit;
    let edit_width = 8;
    let edit_rect = Rect::new(
        rect.x + rect.width.saturating_sub(edit_width),
        rect.y,
        edit_width,
        1,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(edit_rect.x.saturating_sub(9), rect.y, edit_width, 1),
        "打开喵~",
        Action::OpenDownloadDir,
        false,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        edit_rect,
        "编辑喵~",
        edit_action,
        false,
    );
}

fn draw_clone_dir_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
) {
    register(hits, rect, Action::SetSettingsRow(1));
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(1));
    if app.settings_row == 1 || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new("克隆目录喵~").style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(rect.x + 1, rect.y, 12, 1),
    );
    if app.editing_clone_dir {
        let input_width = rect.width.saturating_sub(14);
        let (visible, cursor_column) = visible_input(&app.clone_input, true, input_width);
        frame.render_widget(
            Paragraph::new(visible).style(Style::default().fg(theme.color("text"))),
            Rect::new(rect.x + 13, rect.y, input_width, 1),
        );
        let x = rect
            .x
            .saturating_add(13)
            .saturating_add(cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, rect.y));
        return;
    }
    let path = format::truncate(
        &format::display_path(&app.config.expanded_clone_dir()),
        rect.width.saturating_sub(23) as usize,
    );
    frame.render_widget(
        Paragraph::new(path).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(rect.x + 13, rect.y, rect.width.saturating_sub(23), 1),
    );
    let edit_width = 8;
    let edit_rect = Rect::new(
        rect.x + rect.width.saturating_sub(edit_width),
        rect.y,
        edit_width,
        1,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        edit_rect,
        "编辑喵~",
        Action::StartCloneDirEdit,
        false,
    );
}

fn draw_proxy_row(frame: &mut Frame, app: &App, theme: &Theme, hits: &mut Vec<HitBox>, rect: Rect) {
    register(hits, rect, Action::SetSettingsRow(0));
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(0));
    if app.settings_row == 0 || hovered {
        fill(frame, rect, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new("API 代理喵~").style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(rect.x + 1, rect.y, 12, 1),
    );
    if app.editing_proxy {
        let input_width = rect.width.saturating_sub(14);
        let (visible, cursor_column) = visible_input(&app.proxy_input, true, input_width);
        frame.render_widget(
            Paragraph::new(visible).style(Style::default().fg(theme.color("text"))),
            Rect::new(rect.x + 13, rect.y, input_width, 1),
        );
        let x = rect
            .x
            .saturating_add(13)
            .saturating_add(cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, rect.y));
        return;
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            app.client.proxy(),
            rect.width.saturating_sub(23) as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(rect.x + 13, rect.y, rect.width.saturating_sub(23), 1),
    );
    let edit_rect = Rect::new(rect.x + rect.width.saturating_sub(9), rect.y, 8, 1);
    draw_button(
        frame,
        app,
        theme,
        hits,
        edit_rect,
        "编辑喵~",
        Action::StartProxyEdit,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_ttl_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
    label: &str,
    kind: TtlKind,
    row_index: usize,
) {
    register(hits, area, Action::SetSettingsRow(row_index));
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(row_index));
    if app.settings_row == row_index || hovered {
        fill(frame, area, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new(label).style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(area.x + 1, area.y, 16, 1),
    );
    let value = match kind {
        TtlKind::Repositories => app.config.repos_ttl_secs,
        TtlKind::Detail => app.config.detail_ttl_secs,
        TtlKind::Search => app.config.search_ttl_secs,
    };
    frame.render_widget(
        Paragraph::new(format::ttl_label(value)).style(Style::default().fg(theme.color("text"))),
        Rect::new(area.x + 17, area.y, 12, 1),
    );
    let minus = Action::Ttl(kind, -1);
    let plus = Action::Ttl(kind, 1);
    let minus_rect = Rect::new(area.x + area.width.saturating_sub(17), area.y, 5, 1);
    let plus_rect = Rect::new(area.x + area.width.saturating_sub(9), area.y, 5, 1);
    for (rect, label, action) in [(minus_rect, "-", minus), (plus_rect, "+", plus)] {
        let hovered = app.hover.as_ref() == Some(&action);
        fill(
            frame,
            rect,
            if hovered {
                theme.color("surface1")
            } else {
                theme.color("mantle")
            },
        );
        frame.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.color("text"))),
            rect,
        );
        register(hits, rect, action);
    }
}

fn draw_commit_limit_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    register(hits, area, Action::SetSettingsRow(3));
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(3));
    if app.settings_row == 3 || hovered {
        fill(frame, area, theme.color("surface1"));
    }
    frame.render_widget(
        Paragraph::new("提交条数喵~").style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(area.x + 1, area.y, 16, 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{} 条", app.config.commit_limit))
            .style(Style::default().fg(theme.color("text"))),
        Rect::new(area.x + 17, area.y, 12, 1),
    );
    for (x, label, action) in [
        (area.width.saturating_sub(17), "-", Action::CommitLimit(-1)),
        (area.width.saturating_sub(9), "+", Action::CommitLimit(1)),
    ] {
        let rect = Rect::new(area.x + x, area.y, 5, 1);
        let hovered = app.hover.as_ref() == Some(&action);
        fill(
            frame,
            rect,
            if hovered {
                theme.color("surface1")
            } else {
                theme.color("mantle")
            },
        );
        frame.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.color("text"))),
            rect,
        );
        register(hits, rect, action);
    }
}

fn draw_default_page_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    let hovered = app.hover.as_ref() == Some(&Action::SetSettingsRow(2));
    if app.settings_row == 2 || hovered {
        fill(frame, area, theme.color("surface1"));
    }
    let page = Page::from_default_name(&app.config.default_page);
    frame.render_widget(
        Paragraph::new("默认页喵~").style(Style::default().fg(theme.color("subtext1"))),
        Rect::new(area.x + 1, area.y, 16, 1),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::HOME),
                Style::default().fg(theme.color("pink")),
            ),
            Span::styled(
                page.default_label(),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(area.x + 17, area.y, 18, 1),
    );
    frame.render_widget(
        Paragraph::new("h/l 换喵~")
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x, area.y, area.width.saturating_sub(1), 1),
    );
    register(hits, area, Action::SetSettingsRow(2));
}

#[allow(clippy::too_many_arguments)]
fn render_scrolled(
    frame: &mut Frame,
    area: Rect,
    mut lines: Vec<Line>,
    actions: Vec<(usize, Action)>,
    scroll: u16,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    hover: Option<&Action>,
) {
    if area.height == 0 {
        return;
    }
    for (line_index, action) in &actions {
        if hover == Some(action)
            && let Some(line) = lines.get_mut(*line_index)
        {
            line.style = if theme.transparent {
                line.style
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            } else {
                line.style
                    .bg(theme.color("surface0"))
                    .add_modifier(Modifier::BOLD)
            };
        }
    }
    frame.render_widget(Paragraph::new(Text::from(lines)).scroll((scroll, 0)), area);
    let scroll = scroll as usize;
    for (line_index, action) in actions {
        if line_index < scroll || line_index >= scroll + area.height as usize {
            continue;
        }
        let y = area.y + (line_index - scroll) as u16;
        let rect = Rect::new(area.x, y, area.width, 1);
        register(hits, rect, action);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_button(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    label: &str,
    action: Action,
    primary: bool,
) {
    let hovered = app.hover.as_ref() == Some(&action);
    let primary_hover = theme.color("sapphire");
    let secondary_hover = theme.color("surface1");
    let background = if theme.transparent {
        Color::Reset
    } else if primary {
        if hovered {
            primary_hover
        } else {
            theme.color("blue")
        }
    } else if hovered {
        secondary_hover
    } else {
        theme.color("surface0")
    };
    let foreground = if theme.transparent {
        if primary {
            if hovered {
                primary_hover
            } else {
                theme.color("blue")
            }
        } else if hovered {
            theme.color("text")
        } else {
            theme.color("subtext1")
        }
    } else if primary {
        theme.on_accent()
    } else if hovered {
        theme.color("text")
    } else {
        theme.color("subtext1")
    };
    fill(frame, rect, background);
    frame.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(Style::default().fg(foreground).add_modifier(Modifier::BOLD)),
        rect,
    );
    register(hits, rect, action);
}

#[allow(clippy::too_many_arguments)]
fn draw_stat_button(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
    icon: &str,
    label: &str,
    count: u64,
    tab: NetworkTab,
) {
    let action = Action::OpenNetworkTab(tab);
    let hovered = app.hover.as_ref() == Some(&action);
    fill(
        frame,
        rect,
        if hovered {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {icon} "),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                format!("{label} "),
                Style::default().fg(theme.color("subtext0")),
            ),
            Span::styled(
                format::human_count(count),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
        ])),
        rect,
    );
    register(hits, rect, action);
}

fn draw_center_message(frame: &mut Frame, theme: &Theme, area: Rect, title: &str, detail: &str) {
    let mut lines = vec![
        Line::from(Span::styled(
            title,
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            detail,
            Style::default().fg(theme.color("overlay0")),
        )),
    ];
    if area.height < 6 {
        lines.truncate(1);
    }
    let height = lines.len() as u16;
    let rect = Rect::new(
        area.x + 2,
        area.y + area.height.saturating_sub(height) / 2,
        area.width.saturating_sub(4),
        height.min(area.height),
    );
    frame.render_widget(
        Paragraph::new(Text::from(lines)).alignment(Alignment::Center),
        rect,
    );
}

fn draw_topics_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let Some(repo) = app.page_repo.clone() else {
        return;
    };
    let width = area.width.saturating_sub(12).min(64);
    let max_height = area.height.saturating_sub(4);
    let height = (repo.topics.len() as u16 + 7).clamp(8, 26).min(max_height);
    if width < 30 || height < 6 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    app.layout.overlay = rect;
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("mauve"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::SPARKLE, "全部话题喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width.saturating_sub(10), 1),
    );
    let close_width = 9u16;
    if inner.width > close_width + 2 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(
                inner.x + inner.width.saturating_sub(close_width),
                inner.y,
                close_width,
                1,
            ),
            "关掉喵~",
            Action::CloseOverlay,
            false,
        );
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} · {} 个话题喵~",
                repo.display_full_name(),
                repo.topics.len()
            ),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    if repo.topics.is_empty() {
        draw_center_message(
            frame,
            theme,
            Rect::new(
                inner.x,
                inner.y + 3,
                inner.width,
                inner.height.saturating_sub(4),
            ),
            "这个仓库还没有话题喵~",
            "去 GitHub 给仓库加几个话题嘛喵~",
        );
        app.topics_scroll = 0;
        app.topics_scroll_max = 0;
        return;
    }
    let list_top = inner.y + 3;
    let footer_y = inner.y + inner.height.saturating_sub(1);
    let rows = footer_y.saturating_sub(list_top).max(1) as usize;
    app.topics_scroll_max = repo.topics.len().saturating_sub(rows) as u16;
    app.topics_scroll = app.topics_scroll.min(app.topics_scroll_max);
    let start = app.topics_scroll as usize;
    let end = (start + rows).min(repo.topics.len());
    for (offset, topic) in repo.topics[start..end].iter().enumerate() {
        let label = format!("#{}", format::clean_text(topic));
        frame.render_widget(
            Paragraph::new(Line::from(repo_pill(
                theme,
                label.clone(),
                language_color(theme, &label),
            ))),
            Rect::new(inner.x, list_top + offset as u16, inner.width, 1),
        );
    }
    frame.render_widget(
        Paragraph::new(format!(
            "j/k 滚动 · PgUp/PgDn 翻页 · Esc 关闭喵~  {}/{}",
            end,
            repo.topics.len()
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, footer_y, inner.width, 1),
    );
}

fn language_overlay_progress(app: &App) -> f32 {
    (app.language_overlay_since.elapsed().as_millis() as f32 / LANGUAGE_OVERLAY_ANIM_MS)
        .clamp(0.0, 1.0)
}

/// 某个用户的星标仓库：整屏卡片，和仓库列表长得像但更放松喵~
fn draw_user_stars_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 34 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下星标仓库喵~",
        );
        return;
    }
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let login = app.user_stars_login.clone().unwrap_or_default();
    let title = format!(
        "{} @{} 的星标仓库喵~",
        icons::STAR,
        format::clean_text(&login)
    );
    let refresh = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::Refresh,
        false,
    );
    let count = app.user_stars.len();
    let visible = app.user_star_indices().len();
    let subtitle = if app.user_stars_filter.value.trim().is_empty() {
        format!(
            "{} 个公开星标仓库 · j/k 挑 · Enter 打开 · o 浏览器 · s 筛选喵~",
            count
        )
    } else {
        format!("{visible}/{count} 个 · 改关键词或 Esc 离开筛选喵~")
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&subtitle, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
        hits,
        &app.user_stars_filter,
        app.user_stars_filter_focus,
        app.hover.as_ref() == Some(&Action::FocusUserStarFilter),
        Action::FocusUserStarFilter,
        "按 s 或 / 搜星标仓库喵~",
    );
    let list = Rect::new(
        inner.x,
        inner.y + 4,
        inner.width,
        inner.height.saturating_sub(4),
    );
    app.layout.list = list;
    if app.user_stars_loading.as_deref() == Some(login.as_str()) && app.user_stars.is_empty() {
        draw_center_message(
            frame,
            theme,
            list,
            "人家正在翻星标仓库喵~...",
            "网络慢一点就再等一会儿哦喵~",
        );
        return;
    }
    let indices = app.user_star_indices();
    if app.user_stars.is_empty() {
        draw_center_message(
            frame,
            theme,
            list,
            "这个用户还没点过星星喵~",
            "或者星标都是私有的，人家看不到嘛喵~",
        );
        return;
    }
    if indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            list,
            "没找到星标仓库喵~",
            "按 s 改改关键词，Esc 离开筛选喵~",
        );
        return;
    }
    let viewport = (list.height / CARD_STEP).max(1) as usize;
    let selected = app
        .user_stars_selected
        .min(app.user_stars.len().saturating_sub(1));
    let selected_pos = indices.iter().position(|index| *index == selected).unwrap_or(0);
    let start = selected_pos
        .saturating_sub(viewport.saturating_sub(1))
        .min(indices.len().saturating_sub(viewport));
    let end = (start + viewport).min(indices.len());
    let hovered = app.hover.clone();
    for (offset, index) in indices[start..end].iter().copied().enumerate() {
        let card = Rect::new(
            list.x,
            list.y + offset as u16 * CARD_STEP,
            list.width.saturating_sub(1),
            CARD_HEIGHT,
        );
        if card.y + card.height > list.y + list.height {
            break;
        }
        let action = Action::SelectUserStar(index);
        let is_selected = index == selected;
        let is_hovered = hovered.as_ref() == Some(&action);
        let repo = &app.user_stars[index];
        let owner_action = Action::OpenProfile(repo.owner_name().to_string());
        let owner_hovered = hovered.as_ref() == Some(&owner_action);
        register(hits, card, action);
        draw_repo_card(
            frame,
            theme,
            card,
            repo,
            is_selected,
            is_hovered,
            owner_hovered,
            app.is_pinned(repo),
            app.config.language_icons,
            hits,
        );
    }
}

/// 仓库星标者名单：一排圆润的小卡片，谁偷偷点了星星一眼就能看到喵~
fn draw_stargazers_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下星标者名单喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和发行版详情同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let repo_name = app
        .stargazers_repo
        .as_ref()
        .map(|repo| repo.display_full_name())
        .unwrap_or_default();
    let title = format!(
        "{} {} 的星标者喵~",
        icons::STAR,
        format::clean_text(&repo_name)
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：星标者统计、筛选和小抄喵~ ───────────
    let accent = theme.color("yellow");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let count = app.stargazers.len();
    let visible = app.stargazer_indices().len();
    let pill_text = format!("{} {count} 位星标者", icons::STAR);
    let pill_width = format::text_width(&pill_text) + 2;
    let badge_budget = (hero_width as usize).saturating_sub(pill_width + 8).max(6);
    let mut heading = vec![Span::styled(
        format!(" {pill_text} "),
        Style::default()
            .bg(accent)
            .fg(theme.on_accent())
            .add_modifier(Modifier::BOLD),
    )];
    if let Some(user) = app.stargazers.get(app.stargazers_selected) {
        heading.push(Span::raw("  "));
        heading.push(release_badge(
            icons::USER,
            &format::truncate(&format!("@{}", format::clean_text(&user.login)), badge_budget),
            theme.color("peach"),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let mut stats = format!("{count} 位星标者");
    if visible != count {
        stats.push_str(&format!("  ·  {visible} 位匹配"));
    }
    if let Some(fetched) = app.stargazers_fetched_at {
        stats.push_str(&format!(
            "  ·  同步于 {}",
            format::relative_epoch(fetched, crate::cache::now_epoch())
        ));
    }
    if app.stargazers_loading.is_some() {
        stats.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    frame.render_widget(
        Paragraph::new(format::truncate(&stats, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );
    draw_filter_line(
        frame,
        theme,
        Rect::new(hero_x, hero.y + 3, hero_width, 1),
        hits,
        &app.stargazers_filter,
        app.stargazers_filter_focus,
        app.hover.as_ref() == Some(&Action::FocusStargazerFilter),
        Action::FocusStargazerFilter,
        "按 s 或 / 搜星标者喵~",
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑星标者  ·  Enter 看主页  ·  o 浏览器  ·  s 筛选  ·  r 刷新喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：星标者名单 + 星标者详情喵~ ──────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let detail_width = if content.width >= 94 {
        (content.width * 2 / 5).max(34)
    } else {
        0
    };
    let gap = if detail_width > 0 { 2 } else { 0 };
    let list_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(detail_width + gap),
        content.height,
    );
    app.layout.list = list_rect;
    draw_stargazer_list(frame, app, theme, list_rect, hits, &repo_name);
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_rect.width + gap,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_stargazer_detail(frame, app, theme, detail_rect, hits);
    }
}

fn draw_stargazer_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    repo_name: &str,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::STAR),
                Style::default().fg(theme.color("yellow")),
            ),
            Span::styled(
                "星标者名单喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 位喵~ ", app.stargazers.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if app.stargazers_loading.as_deref() == Some(repo_name) && app.stargazers.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "人家正在数星星喵~...",
            "网络慢一点就再等一会儿哦喵~",
        );
        return;
    }
    let indices = app.stargazer_indices();
    if app.stargazers.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "还没有人点星星喵~",
            "去 README 里撒点猫薄荷，吸引几个星标者嘛喵~",
        );
        return;
    }
    if indices.is_empty() {
        draw_center_message(
            frame,
            theme,
            body,
            "没找到星标者喵~",
            "按 s 改改关键词，Esc 离开筛选喵~",
        );
        return;
    }
    let viewport = (body.height / 2).max(1) as usize;
    let selected = app
        .stargazers_selected
        .min(app.stargazers.len().saturating_sub(1));
    let selected_pos = indices
        .iter()
        .position(|index| *index == selected)
        .unwrap_or(0);
    let start = selected_pos
        .saturating_sub(viewport.saturating_sub(1))
        .min(indices.len().saturating_sub(viewport));
    let end = (start + viewport).min(indices.len());
    let hovered = app.hover.clone();
    for (offset, index) in indices[start..end].iter().copied().enumerate() {
        let user = &app.stargazers[index];
        let item = Rect::new(body.x, body.y + offset as u16 * 2, body.width, 2);
        if item.y + 2 > body.y + body.height {
            break;
        }
        let action = Action::SelectStargazer(index);
        let is_selected = index == selected;
        let is_hovered = hovered.as_ref() == Some(&action);
        if is_selected || is_hovered {
            fill(
                frame,
                item,
                if is_selected {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
            fill(
                frame,
                Rect::new(item.x, item.y, 1, 2),
                theme.color(if is_selected { "yellow" } else { "surface2" }),
            );
        }
        let right = format!(
            "{} {} 关注者   {} {} 仓库 ",
            icons::USER,
            format::human_count(user.followers),
            icons::REPO,
            format::human_count(user.public_repos)
        );
        let right_width = format::text_width(&right) as u16;
        let name = format::clean_text(user.display_name());
        let name_suffix = if name != user.login {
            format!("  {name}")
        } else {
            String::new()
        };
        let head_width = item.width.saturating_sub(right_width + 4).max(8);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::USER),
                    Style::default().fg(theme.color("peach")),
                ),
                Span::styled(
                    format!("@{}", format::clean_text(&user.login)),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(name_suffix, Style::default().fg(theme.color("subtext0"))),
            ])),
            Rect::new(item.x + 2, item.y, head_width, 1),
        );
        frame.render_widget(
            Paragraph::new(right.clone())
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(item.x, item.y, item.width.saturating_sub(1), 1),
        );
        let bio = user
            .bio
            .as_deref()
            .map(format::clean_text)
            .map(|bio| bio.trim().to_string())
            .filter(|bio| !bio.is_empty())
            .unwrap_or_else(|| "（没有写简介喵~）".to_string());
        let tail = if user.created_at.is_empty() {
            String::new()
        } else {
            format!("加入于 {} ", format::relative_time(&user.created_at))
        };
        let tail_width = format::text_width(&tail) as u16;
        frame.render_widget(
            Paragraph::new(format::truncate(
                &bio,
                item.width.saturating_sub(tail_width + 4) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(item.x + 2, item.y + 1, item.width.saturating_sub(2), 1),
        );
        if !tail.is_empty() {
            frame.render_widget(
                Paragraph::new(tail)
                    .alignment(Alignment::Right)
                    .style(Style::default().fg(theme.color("overlay1"))),
                Rect::new(item.x, item.y + 1, item.width.saturating_sub(1), 1),
            );
        }
        register(hits, item, action);
    }
}

fn draw_stargazer_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "星标者详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if inner.width < 10 || inner.height < 4 {
        return;
    }
    let Some(user) = app.stargazers.get(app.stargazers_selected) else {
        draw_center_message(
            frame,
            theme,
            inner,
            "挑一位星标者看看喵~",
            "点左边名单，人家就把这位小伙伴摆在这里喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::USER),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                format::truncate(&format!("@{}", format::clean_text(&user.login)), inner.width as usize - 2),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let display = format::clean_text(user.display_name());
    let name_line = if display.is_empty() || display == user.login {
        "还没有填昵称喵~".to_string()
    } else {
        format::truncate(&display, inner.width as usize)
    };
    frame.render_widget(
        Paragraph::new(name_line).style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let joined = if user.created_at.is_empty() {
        "加入时间未知".to_string()
    } else {
        format!("加入于 {}", format::relative_time(&user.created_at))
    };
    let meta = format!(
        "{} {} 关注者  ·  {} {} 仓库  ·  {} {}",
        icons::USER,
        format::human_count(user.followers),
        icons::REPO,
        format::human_count(user.public_repos),
        icons::CLOCK,
        joined
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let bio = user
        .bio
        .as_deref()
        .map(format::clean_text)
        .map(|bio| bio.trim().to_string())
        .filter(|bio| !bio.is_empty())
        .unwrap_or_else(|| "（没有写简介喵~）".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(&bio, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay1"))),
        Rect::new(inner.x, inner.y + 4, inner.width, 1),
    );
    let mut button_x = inner.x;
    let mut y = inner.y + 6;
    let buttons = [
        (
            icons::label(icons::USER, "看主页喵~"),
            Action::OpenStargazerProfile,
            true,
        ),
        (
            icons::label(icons::EXTERNAL, "去 GitHub 喵~"),
            Action::OpenStargazerBrowser,
            false,
        ),
    ];
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if button_x + width > inner.x + inner.width {
            button_x = inner.x;
            y += 1;
            if y >= inner.y + inner.height {
                break;
            }
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, y, width, 1),
            &label,
            action,
            primary,
        );
        button_x += width + 1;
    }
    if y + 2 < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "Enter 看主页 · o 浏览器 · j/k 挑星标者 · s 筛选喵~",
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y + 2, inner.width, 1),
        );
    }
}

fn draw_repo_stats_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 48 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            area,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下总统计喵~",
        );
        return;
    }
    let repo = app.page_repo.clone().unwrap_or_default();
    let name = repo.display_full_name();

    // 顶栏：返回、标题、右边的小按钮喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let open_label = icons::label(icons::EXTERNAL, "主页喵~");
    let open_width = format::text_width(&open_label) as u16 + 4;
    if refresh_x > open_width + 2 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(refresh_x - open_width - 1, inner.y, open_width, 1),
            &open_label,
            Action::OpenCurrent,
            false,
        );
    }

    let title_x = inner.x + back_width + 2;
    let title_width = refresh_x.saturating_sub(title_x + open_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(
            &icons::label(icons::CHART, "仓库总统计喵~"),
            title_width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(title_x, inner.y, title_width, 1),
    );

    // 第二行：仓库名 + 小标签；第三行：简介喵~
    let visibility = if repo.private {
        (icons::LOCK, "私有", theme.color("peach"))
    } else {
        (icons::GLOBE, "公开", theme.color("green"))
    };
    let mut meta = vec![Span::styled(
        format!("{name}  "),
        Style::default()
            .fg(theme.color("mauve"))
            .add_modifier(Modifier::BOLD),
    )];
    meta.push(Span::styled(
        format!("{} {}  ", visibility.0, visibility.1),
        Style::default().fg(visibility.2),
    ));
    meta.push(Span::styled(
        format!(
            "{} {}  ",
            icons::CODE,
            language_text(repo.language_label(), app.config.language_icons)
        ),
        Style::default().fg(theme.color("sky")),
    ));
    meta.push(Span::styled(
        format!("{} {}  ", icons::BRANCH, repo.default_branch),
        Style::default().fg(theme.color("subtext0")),
    ));
    if repo.archived {
        meta.push(Span::styled(
            format!("{} 已归档  ", icons::ARCHIVE),
            Style::default().fg(theme.color("red")),
        ));
    }
    meta.push(Span::styled(
        format!(
            "{} {}",
            icons::CLOCK,
            format::relative_time(&repo.updated_at)
        ),
        Style::default().fg(theme.color("overlay0")),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(meta)),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let description = repo
        .description
        .as_deref()
        .map(format::clean_text)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "这个仓库还没有写简介喵~".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(&description, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    // 关键数字小卡片喵~
    let cards: [(&str, &str, String, Color); 6] = [
        (
            icons::STAR,
            "星标",
            format::human_count(repo.stargazers_count),
            theme.color("yellow"),
        ),
        (
            icons::FORK,
            "Fork",
            format::human_count(repo.forks_count),
            theme.color("mauve"),
        ),
        (
            icons::EYE,
            "关注",
            format::human_count(repo.watchers_count),
            theme.color("sky"),
        ),
        (
            icons::ISSUE,
            "开放议题",
            format::human_count(repo.open_issues_count),
            theme.color("peach"),
        ),
        (
            icons::DATABASE,
            "体积",
            format::format_size(repo.size.saturating_mul(1024)),
            theme.color("teal"),
        ),
        (
            icons::CODE,
            "语言",
            format!("{} 种", app.repo_languages.len()),
            theme.color("blue"),
        ),
    ];
    let per_row = if inner.width >= 104 {
        6
    } else if inner.width >= 70 {
        3
    } else {
        2
    };
    let card_height = 3_u16;
    let card_rows = cards.len().div_ceil(per_row) as u16;
    // 卡片让位给下面的面板：扣掉卡片后还得留 6 行给语言条喵~
    let show_cards = inner.height >= 4 + card_rows * card_height + 1 + 6;
    // 高度不够摆卡片时，退成一行紧凑的小抄，数字照样看得见喵~
    let show_strip = !show_cards && inner.height >= 4 + 1 + 6;
    let mut content_top = inner.y + 4;
    if show_strip {
        draw_stat_strip(
            frame,
            Rect::new(inner.x, inner.y + 4, inner.width, 1),
            &cards,
        );
        content_top = inner.y + 6;
    }
    if show_cards {
        let gap = 1_u16;
        let card_width = (inner.width.saturating_sub(gap * (per_row as u16 - 1))) / per_row as u16;
        for (index, (icon, label, value, color)) in cards.iter().enumerate() {
            let row = index / per_row;
            let column = index % per_row;
            let x = inner.x + column as u16 * (card_width + gap);
            let y = inner.y + 4 + row as u16 * card_height;
            if y + card_height > inner.y + inner.height {
                break;
            }
            draw_stat_card(
                frame,
                theme,
                Rect::new(x, y, card_width, card_height),
                icon,
                *color,
                value,
                label,
            );
        }
        content_top = inner.y + 4 + card_rows * card_height + 1;
    }

    let content_bottom = inner.y + inner.height;
    if content_top >= content_bottom {
        return;
    }
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        content_bottom - content_top,
    );
    if content.width >= 80 && content.height >= 8 {
        let left_width = content.width * 54 / 100;
        let gap = 2;
        draw_repo_language_panel(
            frame,
            app,
            theme,
            Rect::new(content.x, content.y, left_width, content.height),
        );
        draw_repo_fact_panel(
            frame,
            app,
            theme,
            Rect::new(
                content.x + left_width + gap,
                content.y,
                content.width.saturating_sub(left_width + gap),
                content.height,
            ),
            &repo,
        );
    } else {
        draw_repo_language_panel(frame, app, theme, content);
    }
}

/// 窄终端用的一行小抄：图标 + 数字依次排开，放不下就截断喵~
fn draw_stat_strip(frame: &mut Frame, area: Rect, cards: &[(&str, &str, String, Color)]) {
    if area.width == 0 {
        return;
    }
    let mut spans = Vec::new();
    let mut used = 0_usize;
    let total = area.width as usize;
    for (icon, _, value, color) in cards {
        let text = format!("{icon} {value}");
        let width = format::text_width(&text);
        if used + width + 2 > total {
            break;
        }
        if used > 0 {
            spans.push(Span::styled("  ", Style::default()));
        }
        spans.push(Span::styled(text, Style::default().fg(*color)));
        used += width + 2;
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_stat_card(
    frame: &mut Frame,
    theme: &Theme,
    rect: Rect,
    icon: &str,
    color: Color,
    value: &str,
    label: &str,
) {
    if rect.width < 8 || rect.height < 3 {
        return;
    }
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        rect,
    );
    let inner_width = rect.width.saturating_sub(4) as usize;
    let icon_width = format::text_width(icon) + 1;
    let value = format::truncate(value, inner_width.saturating_sub(icon_width).max(1));
    let value_width = format::text_width(&value);
    let label_width = format::text_width(label);
    let mut spans = vec![
        Span::styled(format!("{icon} "), Style::default().fg(color)),
        Span::styled(
            value,
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if value_width + label_width + 4 <= inner_width {
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(rect.x + 2, rect.y + 1, rect.width.saturating_sub(4), 1),
    );
}

fn draw_repo_language_panel(frame: &mut Frame, app: &mut App, theme: &Theme, area: Rect) {
    if area.height < 4 || area.width < 20 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        area,
    );
    let total: u64 = app
        .repo_languages
        .iter()
        .map(|language| language.bytes)
        .sum();
    let busy = app.repo_languages_loading.is_some();
    let note = if busy {
        format!(
            "{} 正在读语言数据喵~...",
            format::spinner(app.started_at.elapsed().as_millis() as u64 / 120)
        )
    } else {
        format!(
            "{} 种 · {}",
            app.repo_languages.len(),
            format::format_size(total)
        )
    };
    // 标题在左、小账本在右，两边各占一半，谁也不挤谁喵~
    let title_width = area.width.saturating_sub(4) / 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &icons::label(icons::CODE, "语言占比喵~"),
            title_width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 2, area.y + 1, title_width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &note,
            area.width.saturating_sub(title_width + 4) as usize,
        ))
        .alignment(Alignment::Right)
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            area.x + 2 + title_width,
            area.y + 1,
            area.width.saturating_sub(title_width + 4),
            1,
        ),
    );
    let list = Rect::new(
        area.x + 2,
        area.y + 3,
        area.width.saturating_sub(4),
        area.height.saturating_sub(4),
    );
    app.repo_language_viewport = list.height as usize;
    if app.repo_languages.is_empty() {
        let (title, hint) = if busy {
            ("语言还没到喵~", "等一下下，人家正在问 GitHub 喵~")
        } else {
            ("没有语言数据喵~", "按 r 再读一次嘛喵~")
        };
        draw_center_message(frame, theme, list, title, hint);
        return;
    }
    let max_offset = app
        .repo_languages
        .len()
        .saturating_sub(app.repo_language_viewport.max(1));
    app.repo_language_offset = app.repo_language_offset.min(max_offset);
    for (row, language) in app
        .repo_languages
        .iter()
        .skip(app.repo_language_offset)
        .take(list.height as usize)
        .enumerate()
    {
        let row_rect = Rect::new(list.x, list.y + row as u16, list.width, 1);
        let percent = if total == 0 {
            0.0
        } else {
            language.bytes as f64 * 100.0 / total as f64
        };
        let value = format!("{percent:>5.1}% · {}", format::format_size(language.bytes));
        let label = language_text(&language.name, app.config.language_icons);
        let icon = if app.config.language_icons && icons::language(&language.name).is_some() {
            ""
        } else {
            icons::CODE
        };
        draw_metric_bar(
            frame,
            theme,
            row_rect,
            &label,
            percent as f32 / 100.0,
            &value,
            language_color(theme, &language.name),
            icon,
        );
    }
}

fn draw_repo_fact_panel(frame: &mut Frame, app: &App, theme: &Theme, area: Rect, repo: &Repo) {
    if area.height < 4 || area.width < 20 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        area,
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::BOOK, "仓库档案喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), 1),
    );
    let license = repo
        .license
        .as_ref()
        .and_then(|license| {
            license
                .spdx_id
                .clone()
                .filter(|id| !id.is_empty() && id != "NOASSERTION")
                .or_else(|| Some(license.name.clone()))
        })
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "未标注喵~".to_string());
    let rows: [(&str, &str, String, Color); 6] = [
        (
            if repo.private {
                icons::LOCK
            } else {
                icons::GLOBE
            },
            "可见性",
            if repo.private {
                "私有".to_string()
            } else {
                "公开".to_string()
            },
            if repo.private {
                theme.color("peach")
            } else {
                theme.color("green")
            },
        ),
        (
            icons::BRANCH,
            "默认分支",
            if repo.default_branch.is_empty() {
                "未知喵~".to_string()
            } else {
                repo.default_branch.clone()
            },
            theme.color("blue"),
        ),
        (icons::LICENSE, "许可证", license, theme.color("yellow")),
        (
            icons::CLOCK,
            "创建",
            format::relative_time(&repo.created_at),
            theme.color("teal"),
        ),
        (
            icons::CLOCK,
            "更新",
            format::relative_time(&repo.updated_at),
            theme.color("subtext0"),
        ),
        (
            icons::COMMIT,
            "推送",
            repo.pushed_at
                .as_deref()
                .map(format::relative_time)
                .unwrap_or_else(|| "还不知道喵~".to_string()),
            theme.color("subtext0"),
        ),
    ];
    let mut y = area.y + 3;
    let bottom = area.y + area.height;
    let label_width = 11_u16.min(area.width.saturating_sub(6) / 2).max(6);
    for (icon, label, value, color) in rows {
        if y >= bottom || y + 1 >= bottom {
            break;
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{icon} "), Style::default().fg(color)),
                Span::styled(label, Style::default().fg(theme.color("overlay0"))),
            ])),
            Rect::new(area.x + 2, y, label_width, 1),
        );
        frame.render_widget(
            Paragraph::new(format::truncate(
                &value,
                area.width.saturating_sub(label_width + 4) as usize,
            ))
            .style(Style::default().fg(theme.color("text"))),
            Rect::new(
                area.x + 2 + label_width,
                y,
                area.width.saturating_sub(label_width + 4),
                1,
            ),
        );
        y += 1;
    }

    let mut block_y = y + 1;
    if !repo.topics.is_empty() && block_y + 1 < bottom {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::TAG),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format!("主题 {} 个", repo.topics.len()),
                    Style::default().fg(theme.color("overlay0")),
                ),
            ])),
            Rect::new(area.x + 2, block_y, area.width.saturating_sub(4), 1),
        );
        draw_topic_chips(
            frame,
            theme,
            Rect::new(area.x + 2, block_y + 1, area.width.saturating_sub(4), 1),
            &repo.topics,
        );
        block_y += 2;
    }

    // 还有地方的话，摆一条 GitHub 同款语言色带喵~
    if block_y + 2 < bottom && !app.repo_languages.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::PALETTE),
                    Style::default().fg(theme.color("sapphire")),
                ),
                Span::styled("语言色带喵~", Style::default().fg(theme.color("overlay0"))),
            ])),
            Rect::new(area.x + 2, block_y, area.width.saturating_sub(4), 1),
        );
        draw_language_strip(
            frame,
            app,
            theme,
            Rect::new(area.x + 2, block_y + 1, area.width.saturating_sub(4), 1),
        );
    }
}

/// 主题小标签一行排开，放不下就收手喵~
fn draw_topic_chips(frame: &mut Frame, theme: &Theme, area: Rect, topics: &[String]) {
    let mut x = area.x;
    for topic in topics.iter().take(12) {
        let chip = format!("#{topic}");
        let width = format::text_width(&chip) as u16 + 2;
        if x + width > area.x + area.width || area.height == 0 {
            break;
        }
        let rect = Rect::new(x, area.y, width, 1);
        fill(frame, rect, theme.color("surface0"));
        frame.render_widget(
            Paragraph::new(format!(" {chip}")).style(Style::default().fg(theme.color("lavender"))),
            rect,
        );
        x += width + 1;
    }
}

/// 按字节占比铺一条彩色色带，就是 GitHub 仓库页那条小彩带喵~
fn draw_language_strip(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    if area.width < 8 || area.height == 0 {
        return;
    }
    let total: u64 = app
        .repo_languages
        .iter()
        .map(|language| language.bytes)
        .sum();
    if total == 0 {
        return;
    }
    let width = area.width as usize;
    let mut used = 0_usize;
    let last = app.repo_languages.len().saturating_sub(1);
    for (index, language) in app.repo_languages.iter().enumerate() {
        if used >= width {
            break;
        }
        let share = (language.bytes as f64 / total as f64 * width as f64).round() as usize;
        let mut segment = if language.bytes == 0 { 0 } else { share.max(1) };
        if index == last {
            segment = width - used;
        }
        segment = segment.min(width - used);
        if segment > 0 {
            fill(
                frame,
                Rect::new(area.x + used as u16, area.y, segment as u16, 1),
                language_color(theme, &language.name),
            );
        }
        used += segment;
    }
}

fn draw_new_issue_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(8).min(78);
    let height = area.height.saturating_sub(6).min(20);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    app.layout.overlay = rect;
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::COMMENT, "新建议题喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width.saturating_sub(24), 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&app.issue_repo_label(), 30))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("blue"))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("Tab 换栏   Ctrl+S 提交   Esc 关闭喵~")
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let title_y = inner.y + 3;
    let title_hover = app.hover.as_ref() == Some(&Action::FocusNewIssue(false));
    if !app.new_issue_body_focus || title_hover {
        fill(
            frame,
            Rect::new(inner.x, title_y, inner.width, 1),
            if app.new_issue_body_focus {
                theme.color("surface1")
            } else {
                theme.color("surface0")
            },
        );
    }
    frame.render_widget(
        Paragraph::new("标题喵~").style(Style::default().fg(if app.new_issue_body_focus {
            theme.color("overlay0")
        } else {
            theme.color("blue")
        })),
        Rect::new(inner.x + 1, title_y, 8, 1),
    );
    let value_width = inner.width.saturating_sub(10);
    let (visible, cursor) = if app.new_issue_title.is_empty() {
        (
            format::truncate("给议题起个标题喵~", value_width.saturating_sub(1) as usize),
            0,
        )
    } else {
        format::visible_text(
            &app.new_issue_title.value,
            app.new_issue_title.cursor,
            value_width as usize,
        )
    };
    frame.render_widget(
        Paragraph::new(visible).style(Style::default().fg(if app.new_issue_title.is_empty() {
            theme.color("overlay0")
        } else {
            theme.color("text")
        })),
        Rect::new(inner.x + 9, title_y, value_width, 1),
    );
    if !app.new_issue_body_focus && !app.new_issue_saving {
        frame.set_cursor_position(ratatui::layout::Position::new(
            (inner.x + 9 + cursor).min(inner.x + 8 + value_width),
            title_y,
        ));
    }
    register(
        hits,
        Rect::new(inner.x, title_y, inner.width, 1),
        Action::FocusNewIssue(false),
    );

    let body_label_y = title_y + 2;
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let error_y = buttons_y.saturating_sub(1);
    frame.render_widget(
        Paragraph::new("正文喵~（可留空）").style(Style::default().fg(
            if app.new_issue_body_focus {
                theme.color("blue")
            } else {
                theme.color("overlay0")
            },
        )),
        Rect::new(inner.x, body_label_y, inner.width, 1),
    );
    let body_outer = Rect::new(
        inner.x,
        body_label_y + 1,
        inner.width,
        error_y.saturating_sub(body_label_y + 1),
    );
    let body_focused = app.new_issue_body_focus;
    let body_hover = app.hover.as_ref() == Some(&Action::FocusNewIssue(true));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if body_focused {
            theme.color("blue")
        } else if body_hover {
            theme.color("surface2")
        } else {
            theme.color("surface1")
        }));
    let body_inner = block.inner(body_outer);
    frame.render_widget(block, body_outer);
    let width = body_inner.width.max(1) as usize;
    let height = body_inner.height as usize;
    let (all_lines, cursor_row, cursor_column) =
        format::multiline_layout(&app.new_issue_body.value, app.new_issue_body.cursor, width);
    let start = if body_focused {
        cursor_row.saturating_sub(height.saturating_sub(1))
    } else {
        0
    };
    let lines: Vec<Line> = if app.new_issue_body.is_empty() {
        vec![Line::from(Span::styled(
            "写点正文喵~",
            Style::default().fg(theme.color("overlay0")),
        ))]
    } else {
        all_lines
            .iter()
            .skip(start)
            .take(height)
            .map(|line| {
                Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(theme.color("text")),
                ))
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), body_inner);
    if body_focused && !app.new_issue_saving && height > 0 {
        let row = cursor_row.saturating_sub(start).min(height - 1);
        let column = cursor_column.min(width.saturating_sub(1));
        frame.set_cursor_position(ratatui::layout::Position::new(
            body_inner.x + column as u16,
            body_inner.y + row as u16,
        ));
    }
    register(hits, body_outer, Action::FocusNewIssue(true));

    if let Some(error) = app.new_issue_error.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, error_y, inner.width, 1),
        );
    }
    let cancel = icons::label(icons::BACK, "取消喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let submit = if app.new_issue_saving {
        format!(
            "{} 提交中喵~",
            format::spinner(app.started_at.elapsed().as_millis() as u64 / 120)
        )
    } else {
        icons::label(icons::COMMENT, "提交议题喵~")
    };
    let submit_width = format::text_width(&submit) as u16 + 6;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(submit_width),
            buttons_y,
            submit_width,
            1,
        ),
        &submit,
        Action::SubmitNewIssue,
        true,
    );
}

fn squash_title_label(value: &str) -> &'static str {
    match value {
        "" => "默认喵~",
        "COMMIT_OR_PR_TITLE" => "提交或 PR 标题喵~",
        _ => "PR 标题喵~",
    }
}

fn squash_message_label(value: &str) -> &'static str {
    match value {
        "" => "默认喵~",
        "PR_BODY" => "PR 正文喵~",
        "BLANK" => "空白喵~",
        _ => "提交信息喵~",
    }
}

fn merge_title_label(value: &str) -> &'static str {
    match value {
        "" => "默认喵~",
        "MERGE_MESSAGE" => "合并信息喵~",
        _ => "PR 标题喵~",
    }
}

fn merge_message_label(value: &str) -> &'static str {
    match value {
        "" => "默认喵~",
        "PR_TITLE" => "PR 标题喵~",
        "BLANK" => "空白喵~",
        _ => "PR 正文喵~",
    }
}

fn draw_repo_edit_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let Some(edit) = app.repo_edit.clone() else {
        return;
    };
    let width = area.width.saturating_sub(12).min(72);
    let height = area.height.saturating_sub(8).min(22);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    app.layout.overlay = rect;
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::COGS, "改改自己的仓库喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width.saturating_sub(12), 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 只会改你自己的仓库喵~", edit.full_name),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let labels = [
        "名称",
        "简介",
        "主页",
        "主题",
        "默认分支",
        "可见性",
        "归档",
        "议题",
        "讨论",
        "Wiki",
        "项目",
        "模板",
        "允许 Fork",
        "压缩合并",
        "合并提交",
        "变基合并",
        "自动合并",
        "删分支",
        "更新分支",
        "签名提交",
        "Squash 标题",
        "Squash 内容",
        "合并标题",
        "合并内容",
        "Squash 默认",
    ];
    let visible = inner.height.saturating_sub(7).max(1) as usize;
    let offset = edit.row.saturating_sub(visible.saturating_sub(1));
    let mut y = inner.y + 3;
    for (row, label) in labels.iter().enumerate().skip(offset).take(visible) {
        let active = edit.row == row;
        let editing = active && edit.editing;
        if active {
            fill(
                frame,
                Rect::new(inner.x, y, inner.width, 1),
                theme.color("surface0"),
            );
        }
        frame.render_widget(
            Paragraph::new(format!("{label}喵~")).style(if active {
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.color("subtext0"))
            }),
            Rect::new(inner.x + 1, y, 13, 1),
        );
        let value_x = inner.x + 14;
        let value_width = inner.width.saturating_sub(14);
        let toggle = |on: bool| format!("{}喵~", if on { "开启" } else { "关闭" });
        let (value, cursor) = match row {
            0 => visible_input(&edit.name, editing, value_width),
            1 => visible_input(&edit.description, editing, value_width),
            2 => visible_input(&edit.homepage, editing, value_width),
            3 => visible_input(&edit.topics, editing, value_width),
            4 => visible_input(&edit.default_branch, editing, value_width),
            5 => (
                if edit.private {
                    "私有 · 只有自己能看到喵~".to_string()
                } else {
                    "公开 · 大家都看得到喵~".to_string()
                },
                0,
            ),
            6 => (
                if edit.archived {
                    "已归档 · 只读状态喵~".to_string()
                } else {
                    "正常 · 还能继续折腾喵~".to_string()
                },
                0,
            ),
            7 => (toggle(edit.has_issues), 0),
            8 => (toggle(edit.has_discussions), 0),
            9 => (toggle(edit.has_wiki), 0),
            10 => (toggle(edit.has_projects), 0),
            11 => (toggle(edit.is_template), 0),
            12 => (toggle(edit.allow_forking), 0),
            13 => (toggle(edit.allow_squash_merge), 0),
            14 => (toggle(edit.allow_merge_commit), 0),
            15 => (toggle(edit.allow_rebase_merge), 0),
            16 => (toggle(edit.allow_auto_merge), 0),
            17 => (toggle(edit.delete_branch_on_merge), 0),
            18 => (toggle(edit.allow_update_branch), 0),
            19 => (toggle(edit.web_commit_signoff_required), 0),
            20 => (
                squash_title_label(&edit.squash_merge_commit_title).to_string(),
                0,
            ),
            21 => (
                squash_message_label(&edit.squash_merge_commit_message).to_string(),
                0,
            ),
            22 => (merge_title_label(&edit.merge_commit_title).to_string(), 0),
            23 => (
                merge_message_label(&edit.merge_commit_message).to_string(),
                0,
            ),
            _ => (toggle(edit.use_squash_pr_title_as_default), 0),
        };
        let empty = match row {
            0 => edit.name.is_empty(),
            1 => edit.description.is_empty(),
            2 => edit.homepage.is_empty(),
            3 => edit.topics.is_empty(),
            4 => edit.default_branch.is_empty(),
            _ => false,
        };
        let placeholder = match row {
            0 => "仓库名不能空喵~",
            1 => "还没写简介喵~",
            2 => "没有主页喵~",
            3 => "还没有主题喵~",
            4 => "默认分支不能空喵~",
            _ => "",
        };
        let shown = if empty {
            placeholder.to_string()
        } else {
            value
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&shown, value_width as usize)).style(if empty {
                Style::default().fg(theme.color("overlay0"))
            } else {
                Style::default().fg(theme.color("text"))
            }),
            Rect::new(value_x, y, value_width, 1),
        );
        if editing {
            let cursor_x = if empty {
                value_x
            } else {
                value_x.saturating_add(cursor.min(value_width.saturating_sub(1)))
            };
            frame.set_cursor_position(Position::new(cursor_x, y));
        }
        register(
            hits,
            Rect::new(inner.x, y, inner.width, 1),
            Action::EditRepoRow(row),
        );
        y += 1;
    }

    if let Some(error) = edit.error.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, y + 1, inner.width, 1),
        );
    }

    let actions_y = inner.y + inner.height.saturating_sub(2);
    let save_label = if edit.saving {
        format!("{} 保存中喵~", app.spinner())
    } else {
        icons::label(icons::SAVE, "保存喵~")
    };
    let save_width = format::text_width(&save_label) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, actions_y, save_width, 1),
        &save_label,
        Action::SaveRepoEdit,
        true,
    );
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x + save_width + 2, actions_y, 12, 1),
        "取消喵~",
        Action::CloseOverlay,
        false,
    );
    if actions_y > inner.y + 2 {
        let hint = if edit.editing {
            "输入中：Enter 完成并下一项   Esc 结束编辑   Ctrl+S 保存喵~"
        } else {
            "j/k 选   Enter 编辑/切换   Ctrl+S 保存   Esc 关掉喵~"
        };
        frame.render_widget(
            Paragraph::new(hint)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, actions_y - 2, inner.width, 1),
        );
    }
}

fn draw_delete_release_asset_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        66,
        12,
        &icons::label(icons::TRASH, "删除发行版附件喵~"),
    );
    app.layout.overlay = rect;
    let Some(asset) = app.release_asset_delete.clone() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选附件喵~",
            "关掉小窗口再挑一个嘛喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::DOWNLOAD, asset.name),
            inner.width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format!(
            "{} · 被下载 {} 次喵~",
            format::format_size(asset.size),
            asset.download_count
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("会从 GitHub 发行版里删掉这个附件，不能撤销喵！")
            .style(Style::default().fg(theme.color("peach"))),
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
    );
    if let Some(error) = app.release_asset_error.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, inner.y + 6, inner.width, 1),
        );
    }
    let bottom = inner.y + inner.height.saturating_sub(1);
    let confirm = if app.release_asset_deleting {
        format!("{} 正在删除喵~", app.spinner())
    } else {
        icons::label(icons::TRASH, "确认删除喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, bottom, confirm_width, 1),
        &confirm,
        Action::ConfirmDeleteReleaseAsset,
        true,
    );
    let cancel = "取消喵~";
    let cancel_width = format::text_width(cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x + confirm_width + 1, bottom, cancel_width, 1),
        cancel,
        Action::CloseOverlay,
        false,
    );
}

fn draw_publish_release_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let Some(draft) = app.release_draft.clone() else {
        return;
    };
    let editing = draft.editing();
    let panel_title = icons::label(
        icons::TAG,
        if editing {
            "编辑发行版喵~"
        } else {
            "发布个人发行版喵~"
        },
    );
    let (rect, inner) = overlay_panel(frame, theme, area, 88, 26, &panel_title);
    app.layout.overlay = rect;
    let subtitle = if editing {
        format!(
            "{} · 改完 Ctrl+S 保存 · Space 标记删附件 · Esc 关闭喵~",
            draft.repo.display_full_name()
        )
    } else {
        format!(
            "{} · 只对自己的仓库有效 · Tab 换栏 · Ctrl+S 发布 · Esc 关闭喵~",
            draft.repo.display_full_name()
        )
    };
    frame.render_widget(
        Paragraph::new(subtitle).style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let tag_rect = Rect::new(inner.x, inner.y + 3, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        tag_rect,
        "标签喵~",
        &draft.tag,
        draft.field == ReleaseField::Tag,
        "v1.0.7（必填）",
    );
    register(hits, tag_rect, Action::FocusReleaseField(ReleaseField::Tag));
    let title_rect = Rect::new(inner.x, inner.y + 4, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        title_rect,
        "标题喵~",
        &draft.title,
        draft.field == ReleaseField::Title,
        "留空就用标签喵~",
    );
    register(
        hits,
        title_rect,
        Action::FocusReleaseField(ReleaseField::Title),
    );
    if !editing {
        let target_rect = Rect::new(inner.x, inner.y + 5, inner.width, 1);
        draw_overlay_input(
            frame,
            theme,
            target_rect,
            "目标喵~",
            &draft.target,
            draft.field == ReleaseField::Target,
            "分支或提交，留空用默认分支喵~",
        );
        register(
            hits,
            target_rect,
            Action::FocusReleaseField(ReleaseField::Target),
        );
    }
    let assets_y = if editing { 5 } else { 6 };
    let assets_rect = Rect::new(inner.x, inner.y + assets_y, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        assets_rect,
        "附件喵~",
        &draft.assets,
        draft.field == ReleaseField::Assets,
        if editing {
            "追加本地文件，逗号分隔喵~"
        } else {
            "本地文件路径，逗号分隔喵~"
        },
    );
    register(
        hits,
        assets_rect,
        Action::FocusReleaseField(ReleaseField::Assets),
    );

    let mut x = inner.x;
    let mut chips = vec![
        (ReleaseField::Draft, "草稿", draft.draft),
        (ReleaseField::Prerelease, "预发布", draft.prerelease),
        (ReleaseField::Latest, "标记最新", draft.latest),
    ];
    if !editing {
        chips.insert(
            2,
            (
                ReleaseField::GenerateNotes,
                "自动说明",
                draft.generate_notes,
            ),
        );
    }
    let chips_y = if editing { 6 } else { 7 };
    for (field, label, enabled) in chips {
        let text = format!("{} {label}", if enabled { "[x]" } else { "[ ]" });
        let width = (format::text_width(&text) as u16 + 3).min(inner.width);
        if x + width > inner.x + inner.width {
            break;
        }
        let chip = Rect::new(x, inner.y + chips_y, width, 1);
        let hovered = app.hover.as_ref() == Some(&Action::ToggleReleaseField(field));
        fill(
            frame,
            chip,
            if hovered {
                theme.color("surface1")
            } else if enabled {
                theme.color("surface0")
            } else {
                theme.color("mantle")
            },
        );
        frame.render_widget(
            Paragraph::new(format!(" {text} ")).style(Style::default().fg(if enabled {
                theme.color("green")
            } else {
                theme.color("subtext0")
            })),
            chip,
        );
        register(hits, chip, Action::ToggleReleaseField(field));
        x += width + 1;
    }

    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let error_y = buttons_y.saturating_sub(1);
    let notes_y = inner.y + if editing { 7 } else { 8 };
    let notes_area = Rect::new(
        inner.x,
        notes_y,
        inner.width,
        error_y.saturating_sub(notes_y).max(1),
    );
    let existing_width = if editing && inner.width >= 50 {
        (inner.width / 3).clamp(24, 32)
    } else {
        0
    };
    let notes_outer = if existing_width > 0 {
        Rect::new(
            notes_area.x,
            notes_area.y,
            notes_area.width.saturating_sub(existing_width + 2),
            notes_area.height,
        )
    } else {
        notes_area
    };
    let existing_outer = if existing_width > 0 {
        Some(Rect::new(
            notes_area.x + notes_area.width.saturating_sub(existing_width),
            notes_area.y,
            existing_width,
            notes_area.height,
        ))
    } else {
        None
    };
    let notes_focused = draft.field == ReleaseField::Notes;
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if notes_focused {
            theme.color("blue")
        } else {
            theme.color("surface1")
        }));
    let body = block.inner(notes_outer);
    frame.render_widget(block, notes_outer);
    if body.height > 0 {
        let width = body.width.max(1) as usize;
        let height = body.height as usize;
        let (lines, cursor_row, cursor_column) =
            format::multiline_layout(&draft.notes.value, draft.notes.cursor, width);
        let start = if notes_focused {
            cursor_row.saturating_sub(height.saturating_sub(1))
        } else {
            0
        };
        let visible: Vec<Line> = if draft.notes.is_empty() {
            vec![Line::from(Span::styled(
                if editing {
                    "发行说明喵~ 支持 Markdown，Enter 换行喵~"
                } else {
                    "发行说明喵~ 留空就自动生成，Enter 换行喵~"
                },
                Style::default().fg(theme.color("overlay0")),
            ))]
        } else {
            lines
                .iter()
                .skip(start)
                .take(height)
                .map(|line| {
                    Line::from(Span::styled(
                        line.clone(),
                        Style::default().fg(theme.color("text")),
                    ))
                })
                .collect()
        };
        frame.render_widget(Paragraph::new(visible), body);
        if notes_focused && !draft.publishing {
            let row = cursor_row.saturating_sub(start).min(height - 1);
            let column = cursor_column.min(width.saturating_sub(1));
            frame.set_cursor_position(Position::new(body.x + column as u16, body.y + row as u16));
        }
    }
    register(
        hits,
        notes_outer,
        Action::FocusReleaseField(ReleaseField::Notes),
    );
    if let Some(existing_outer) = existing_outer {
        draw_release_existing_assets(frame, app, theme, existing_outer, hits, &draft);
    }

    if let Some(error) = draft.error.as_deref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, error_y, inner.width, 1),
        );
    } else if draft.confirming {
        let pending_assets = draft
            .assets
            .value
            .split(',')
            .filter(|part| !part.trim().is_empty())
            .count();
        let extras = if editing && (pending_assets > 0 || !draft.deleted_assets.is_empty()) {
            format!(
                "（新附件 {pending_assets}，删附件 {}）",
                draft.deleted_assets.len()
            )
        } else {
            String::new()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!(
                    "要{} {} {}{extras} 吗？Enter 确认，Esc 取消喵~",
                    if editing { "保存" } else { "发布" },
                    draft.repo.display_full_name(),
                    draft.tag.value.trim()
                ),
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("peach"))),
            Rect::new(inner.x, error_y, inner.width, 1),
        );
    }

    let cancel = icons::label(icons::BACK, "取消喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    if !editing {
        let clear = icons::label(icons::TRASH, "清空喵~");
        let clear_width = format::text_width(&clear) as u16 + 4;
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x + cancel_width + 1, buttons_y, clear_width, 1),
            &clear,
            Action::ClearReleaseDraft,
            false,
        );
    }
    let publish = if draft.publishing {
        format!(
            "{} {}中...",
            app.spinner(),
            if editing { "保存" } else { "发布" }
        )
    } else if draft.confirming {
        icons::label(
            icons::CHECK,
            if editing {
                "确认保存喵~"
            } else {
                "确认发布喵~"
            },
        )
    } else {
        icons::label(icons::CHECK, if editing { "保存喵~" } else { "发布喵~" })
    };
    let publish_width = format::text_width(&publish) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(publish_width),
            buttons_y,
            publish_width,
            1,
        ),
        &publish,
        if draft.confirming {
            Action::ConfirmRelease
        } else {
            Action::SubmitRelease
        },
        true,
    );
}

fn draw_release_existing_assets(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    draft: &ReleaseDraft,
) {
    let focused = draft.field == ReleaseField::ExistingAssets;
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if focused {
            theme.color("blue")
        } else {
            theme.color("surface1")
        }));
    let body = block.inner(area);
    frame.render_widget(block, area);
    if body.height == 0 {
        return;
    }
    let deleted = draft.deleted_assets.len();
    frame.render_widget(
        Paragraph::new(icons::label(icons::ARCHIVE, "现有附件喵~")).style(
            Style::default()
                .fg(theme.color("overlay0"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(body.x + 1, body.y, body.width.saturating_sub(12), 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{} 个 · 删 {deleted}", draft.existing_assets.len()))
            .alignment(Alignment::Right)
            .style(Style::default().fg(if deleted > 0 {
                theme.color("red")
            } else {
                theme.color("overlay0")
            })),
        Rect::new(body.x, body.y, body.width.saturating_sub(1), 1),
    );
    if draft.existing_assets.is_empty() {
        frame.render_widget(
            Paragraph::new("还没有附件喵~").style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x + 1, body.y + 1, body.width.saturating_sub(2), 1),
        );
        return;
    }
    if body.height < 2 {
        return;
    }
    let viewport = body.height.saturating_sub(1) as usize;
    let selected = draft.asset_selected.min(draft.existing_assets.len() - 1);
    let start = list_window_offset(selected, draft.existing_assets.len(), viewport);
    let end = (start + viewport).min(draft.existing_assets.len());
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + 1 + offset as u16;
        let rect = Rect::new(body.x, y, body.width, 1);
        let action = Action::ToggleReleaseEditAsset(index);
        let hovered = app.hover.as_ref() == Some(&action);
        if index == selected || hovered {
            fill(frame, rect, theme.color("surface0"));
        }
        if index == selected {
            fill(frame, Rect::new(rect.x, rect.y, 1, 1), theme.color("blue"));
        }
        let asset = &draft.existing_assets[index];
        let marked = draft.existing_asset_deleted(index);
        let name_width = body.width.saturating_sub(6) as usize;
        let mut style = Style::default().fg(if marked {
            theme.color("red")
        } else {
            theme.color("text")
        });
        if marked {
            style = style.add_modifier(Modifier::CROSSED_OUT);
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    if marked { "[x] " } else { "[ ] " },
                    Style::default().fg(if marked {
                        theme.color("red")
                    } else {
                        theme.color("overlay0")
                    }),
                ),
                Span::styled(format::truncate(&asset.name, name_width), style),
            ])),
            Rect::new(rect.x + 1, y, rect.width.saturating_sub(1), 1),
        );
        register(hits, rect, action);
    }
}

fn draw_languages_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    progress: f32,
) {
    let choices = app.language_choices();
    let base_width = area.width.saturating_sub(12).min(58);
    let base_height = area.height.saturating_sub(8).clamp(10, 24);
    let scale = progress.clamp(0.0, 1.0);
    let width = (base_width as f32 * scale).round() as u16;
    let height = (base_height as f32 * scale).round() as u16;
    if width < 8 || height < 4 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    app.layout.overlay = rect;
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::CODE, "挑一个语言喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width.saturating_sub(10), 1),
    );
    let close = Rect::new(inner.x + inner.width.saturating_sub(9), inner.y, 9, 1);
    draw_button(
        frame,
        app,
        theme,
        hits,
        close,
        "关掉喵~",
        Action::CloseOverlay,
        false,
    );
    frame.render_widget(
        Paragraph::new(format!("一共 {} 项，人家都给你列出来啦喵~", choices.len()))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let list = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(4),
    );
    app.language_viewport = list.height as usize;
    let max_offset = choices.len().saturating_sub(app.language_viewport.max(1));
    app.language_offset = app.language_offset.min(max_offset);
    for (row, (value, label, count)) in choices
        .iter()
        .skip(app.language_offset)
        .take(app.language_viewport)
        .enumerate()
    {
        let index = app.language_offset + row;
        let rect = Rect::new(list.x, list.y + row as u16, list.width, 1);
        let active = value.as_deref() == app.language_filter.as_deref();
        let selected = index == app.language_selected;
        if active || selected {
            fill(
                frame,
                rect,
                if active {
                    theme.color("surface1")
                } else {
                    theme.color("surface0")
                },
            );
        }
        if active {
            fill(frame, Rect::new(rect.x, rect.y, 1, 1), theme.color("blue"));
        }
        let display = language_text(label, app.config.language_icons);
        frame.render_widget(
            Paragraph::new(format!(
                "{} {}",
                if active { icons::CHECK } else { icons::SQUARE },
                display
            ))
            .style(if active {
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.color("subtext1"))
            }),
            Rect::new(rect.x + 1, rect.y, rect.width.saturating_sub(10), 1),
        );
        frame.render_widget(
            Paragraph::new(count.to_string())
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(rect.x, rect.y, rect.width.saturating_sub(2), 1),
        );
        register(hits, rect, Action::Language(value.clone()));
    }
    frame.render_widget(
        Paragraph::new("j/k 挑选   Enter 决定   Esc 关掉喵~")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(1),
            inner.width,
            1,
        ),
    );
}

fn draw_palette(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    _hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(12).clamp(36, 70);
    let height = area.height.saturating_sub(6).clamp(9, 19);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 3,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("mauve"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    let items = app.palette_filtered();
    app.palette_selected = app.palette_selected.min(items.len().saturating_sub(1));
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::COMMAND),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "命令面板喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("   共 {} 条", items.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let field = Rect::new(inner.x, inner.y + 2, inner.width, 1);
    fill(frame, field, theme.color("surface0"));
    let (visible, cursor) = visible_input(&app.palette_input, true, inner.width.saturating_sub(3));
    let text = if app.palette_input.is_empty() {
        Span::styled(
            "输入命令或页面名喵~",
            Style::default().fg(theme.color("overlay0")),
        )
    } else {
        Span::styled(visible, Style::default().fg(theme.color("text")))
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::SEARCH),
                Style::default().fg(theme.color("mauve")),
            ),
            text,
        ])),
        field,
    );
    frame.set_cursor_position(Position::new(
        field.x + 2 + cursor.min(inner.width.saturating_sub(3)),
        field.y,
    ));

    let list = Rect::new(
        inner.x,
        inner.y + 4,
        inner.width,
        inner.height.saturating_sub(5),
    );
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new("没有匹配的命令喵~换个词试试嘛")
                .style(Style::default().fg(theme.color("overlay0"))),
            list,
        );
    } else {
        let capacity = list.height as usize;
        let offset = app
            .palette_selected
            .saturating_sub(capacity.saturating_sub(1));
        for (slot, item) in items.iter().enumerate().skip(offset).take(capacity) {
            let index = slot;
            let y = list.y + (index - offset) as u16;
            let row = Rect::new(list.x, y, list.width, 1);
            let selected = index == app.palette_selected;
            if selected {
                fill(frame, row, theme.color("surface1"));
                fill(frame, Rect::new(row.x, row.y, 1, 1), theme.color("mauve"));
            }
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        format!(" {} ", icons::SPARKLE),
                        Style::default().fg(if selected {
                            theme.color("mauve")
                        } else {
                            theme.color("overlay0")
                        }),
                    ),
                    Span::styled(
                        item.label.clone(),
                        Style::default()
                            .fg(if selected {
                                theme.color("text")
                            } else {
                                theme.color("subtext1")
                            })
                            .add_modifier(if selected {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                    ),
                ])),
                row,
            );
            if row.width > 34 {
                frame.render_widget(
                    Paragraph::new(format::truncate(
                        &item.hint,
                        row.width.saturating_sub(30) as usize,
                    ))
                    .alignment(Alignment::Right)
                    .style(Style::default().fg(theme.color("overlay0"))),
                    row,
                );
            }
        }
    }
    frame.render_widget(
        Paragraph::new("↑↓ 挑   Enter 执行   Esc 关闭喵~")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(1),
            inner.width,
            1,
        ),
    );
    app.layout.overlay = rect;
}

fn draw_theme_studio(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(16).clamp(36, 62);
    let height = (app.themes.len() as u16 + 8)
        .min(area.height.saturating_sub(4))
        .max(9);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 3,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("sapphire"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::THEME),
                Style::default().fg(theme.color("sapphire")),
            ),
            Span::styled(
                "主题工作室喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "   Enter 应用喵~",
                Style::default().fg(theme.color("overlay0")),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("挑一套喜欢的配色，改完记得保存设置喵~")
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );

    let list = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(4),
    );
    let capacity = list.height as usize;
    let offset = app
        .theme_selected
        .saturating_sub(capacity.saturating_sub(1));
    for (slot, name) in app.themes.iter().enumerate().skip(offset).take(capacity) {
        let y = list.y + (slot - offset) as u16;
        let row = Rect::new(list.x, y, list.width, 1);
        let selected = slot == app.theme_selected;
        let active = *name == app.theme.flavor;
        let preview = Theme::load(&app.paths, name);
        if selected {
            fill(frame, row, theme.color("surface0"));
        }
        if selected || active {
            fill(
                frame,
                Rect::new(row.x, row.y, 1, 1),
                if active {
                    theme.color("green")
                } else {
                    theme.color("sapphire")
                },
            );
        }
        let mark = if active { icons::CHECK } else { " " };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!(" {mark} {} ", icons::PALETTE),
                    Style::default().fg(if active {
                        theme.color("green")
                    } else {
                        theme.color("overlay0")
                    }),
                ),
                Span::styled(
                    format::truncate(preview.display_name(), 18),
                    Style::default()
                        .fg(if selected {
                            theme.color("text")
                        } else {
                            theme.color("subtext1")
                        })
                        .add_modifier(if selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
                Span::styled(
                    format!("  {name}"),
                    Style::default().fg(theme.color("overlay0")),
                ),
            ])),
            row,
        );
        let swatch_width = 6_u16;
        if row.width > swatch_width + 12 {
            let mut swatches = Vec::new();
            for key in ["blue", "mauve", "green", "peach", "text"] {
                swatches.push(Span::styled("■ ", Style::default().fg(preview.color(key))));
            }
            swatches.push(Span::styled(
                if active { "已启用" } else { "" },
                Style::default().fg(theme.color("green")),
            ));
            frame.render_widget(
                Paragraph::new(Line::from(swatches)).alignment(Alignment::Right),
                Rect::new(
                    row.x + row.width.saturating_sub(18),
                    row.y,
                    row.width.saturating_sub(row.width.saturating_sub(18)),
                    1,
                ),
            );
        }
        register(hits, row, Action::SetTheme(name.clone()));
    }
    frame.render_widget(
        Paragraph::new("↑↓ 挑   Enter 应用   Esc 关闭喵~")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(1),
            inner.width,
            1,
        ),
    );
    app.layout.overlay = rect;
}

/// 每个帮助分类分一个颜色，左边像彩虹一样排开喵~
fn help_section_color(theme: &Theme, index: usize) -> Color {
    let palette = [
        theme.color("mauve"),
        theme.color("lavender"),
        theme.color("blue"),
        theme.color("sapphire"),
        theme.color("yellow"),
        theme.color("peach"),
        theme.color("green"),
        theme.color("teal"),
        theme.color("pink"),
        theme.color("rosewater"),
        theme.color("sky"),
    ];
    palette[index % palette.len()]
}

fn help_spans_width(spans: &[Span]) -> usize {
    spans
        .iter()
        .map(|span| format::text_width(&span.content))
        .sum()
}

fn draw_help(frame: &mut Frame, app: &mut App, theme: &Theme, area: Rect, hits: &mut Vec<HitBox>) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    // 帮助页占满整个内容区，用发行版详情同款圆角卡片布局喵~
    frame.render_widget(Clear, area);
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 56 || inner.height < 10 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下分类帮助喵~",
        );
        return;
    }

    // ── 顶栏：标题 + 关掉按钮喵~ ───────────────────────────
    let close_label = "关掉喵~";
    let close_width = format::text_width(close_label) as u16 + 4;
    let close_x = inner.x + inner.width.saturating_sub(close_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(close_x, inner.y, close_width, 1),
        close_label,
        Action::CloseOverlay,
        false,
    );
    let title_width = close_x.saturating_sub(inner.x + 2);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::SPARKLE),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "帮助喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：标题、副标题、统计和快捷键提示喵~ ────
    let total_items: usize = HELP_SECTIONS.iter().map(|section| section.items.len()).sum();
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 4);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("mauve"))),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);
    let stats_spans = vec![
        Span::styled(
            format!("{}", HELP_SECTIONS.len()),
            Style::default()
                .fg(theme.color("mauve"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" 分类 · ", Style::default().fg(theme.color("overlay0"))),
        Span::styled(
            format!("{total_items}"),
            Style::default()
                .fg(theme.color("green"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" 条小抄", Style::default().fg(theme.color("overlay0"))),
    ];
    let stats_width = help_spans_width(&stats_spans);
    let mut heading = vec![
        Span::styled(
            format!("{} ", icons::SPARKLE),
            Style::default().fg(theme.color("mauve")),
        ),
        Span::styled(
            "人家能帮你做什么喵~",
            Style::default()
                .fg(theme.color("lavender"))
                .add_modifier(Modifier::BOLD),
        ),
    ];
    let heading_width = help_spans_width(&heading);
    let subtitle_budget = (hero_width as usize).saturating_sub(heading_width + stats_width + 4);
    if subtitle_budget >= 8 {
        heading.push(Span::raw("  "));
        heading.push(Span::styled(
            format::truncate("随手翻翻，总有能帮上忙的小键喵~", subtitle_budget),
            Style::default().fg(theme.color("overlay0")),
        ));
    }
    let pad = (hero_width as usize).saturating_sub(help_spans_width(&heading) + stats_width);
    heading.push(Span::raw(" ".repeat(pad)));
    heading.extend(stats_spans);
    frame.render_widget(
        Paragraph::new(Line::from(heading)),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );
    let hint = format!(
        "{} 左边挑分类，右边翻小抄；点分类也能换喵~",
        icons::INFO
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&hint, hero_width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    // ── 左右圆角面板：分类喵~ + 小抄喵~ ────────────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        app.layout.overlay = area;
        return;
    }
    let sidebar_width = (content.width / 4).clamp(16, 24);
    let left = Rect::new(content.x, content.y, sidebar_width, content.height);
    let right = Rect::new(
        content.x + sidebar_width + 2,
        content.y,
        content.width.saturating_sub(sidebar_width + 2),
        content.height,
    );

    let categories_block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::BOOK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "分类喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} 个 ", HELP_SECTIONS.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    frame.render_widget(categories_block.clone(), left);
    let categories_inner = categories_block.inner(left);
    if categories_inner.height >= 2 {
        let footer_y = categories_inner.y + categories_inner.height - 1;
        let list_area = Rect::new(
            categories_inner.x,
            categories_inner.y,
            categories_inner.width,
            categories_inner.height - 1,
        );
        draw_help_categories(frame, app, theme, list_area, hits);
        frame.render_widget(
            Paragraph::new(format::truncate(
                "点分类也能换喵~",
                categories_inner.width as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(categories_inner.x, footer_y, categories_inner.width, 1),
        );
    } else {
        draw_help_categories(frame, app, theme, categories_inner, hits);
    }

    if right.width >= 16 && right.height >= 3 {
        let index = app.help_category.min(HELP_SECTIONS.len().saturating_sub(1));
        let section = &HELP_SECTIONS[index];
        let color = help_section_color(theme, index);
        let count_part = format!(" {} 条 · ", section.items.len());
        let prefix_width = 3 + format::text_width(section.title);
        let hint_budget = (right.width as usize)
            .saturating_sub(prefix_width + format::text_width(&count_part) + 4);
        let mut section_title = vec![
            Span::styled(format!(" {} ", section.icon), Style::default().fg(color)),
            Span::styled(
                section.title.to_string(),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(count_part, Style::default().fg(theme.color("overlay0"))),
        ];
        if hint_budget >= 4 {
            section_title.push(Span::styled(
                format::truncate(section.hint, hint_budget),
                Style::default().fg(theme.color("overlay0")),
            ));
            section_title.push(Span::raw(" "));
        }
        let items_block = Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1")))
            .title(Line::from(section_title));
        frame.render_widget(items_block.clone(), right);
        let items_inner = items_block.inner(right);
        if items_inner.height >= 2 {
            let footer_y = items_inner.y + items_inner.height - 1;
            let items_area = Rect::new(
                items_inner.x,
                items_inner.y,
                items_inner.width,
                items_inner.height - 1,
            );
            draw_help_items(frame, app, theme, items_area);
            frame.render_widget(
                Paragraph::new(format::truncate(
                    "下载、克隆、本地操作都在 9 键后台任务页跑喵~",
                    items_inner.width as usize,
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(items_inner.x, footer_y, items_inner.width, 1),
            );
        } else {
            draw_help_items(frame, app, theme, items_inner);
        }
    }

    app.layout.overlay = area;
}

fn draw_help_categories(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 10 || area.height == 0 {
        return;
    }
    let selected = app.help_category.min(HELP_SECTIONS.len().saturating_sub(1));
    // 空间够的话分类之间隔一行，看起来软乎乎的喵~
    let step: u16 = if area.height as usize >= HELP_SECTIONS.len() * 2 {
        2
    } else {
        1
    };
    let visible = (area.height / step) as usize;
    let start = list_window_offset(selected, HELP_SECTIONS.len(), visible.max(1));
    for (row, index) in (start..HELP_SECTIONS.len()).enumerate() {
        let y = area.y + row as u16 * step;
        if y >= area.y + area.height {
            break;
        }
        let section = &HELP_SECTIONS[index];
        let color = help_section_color(theme, index);
        let action = Action::SetHelpCategory(index);
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(area.x, y, area.width, 1);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
            fill(frame, Rect::new(rect.x, y, 1, 1), color);
        } else if hovered {
            fill(frame, rect, theme.color("mantle"));
        }
        let (title_color, title_weight) = if index == selected {
            (color, Modifier::BOLD)
        } else {
            (theme.color("subtext1"), Modifier::empty())
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("  {} ", section.icon), Style::default().fg(color)),
                Span::styled(
                    format::truncate(section.title, area.width.saturating_sub(6) as usize),
                    Style::default()
                        .fg(title_color)
                        .add_modifier(title_weight),
                ),
            ])),
            rect,
        );
        register(hits, rect, action);
    }
}

fn draw_help_items(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    if area.width < 20 || area.height < 1 {
        return;
    }
    let index = app.help_category.min(HELP_SECTIONS.len().saturating_sub(1));
    let section = &HELP_SECTIONS[index];
    let color = help_section_color(theme, index);

    let gap: u16 = 3;
    let column_width = area.width.saturating_sub(gap) / 2;
    let per_column = section.items.len().div_ceil(2).max(1);
    // 条目也隔行留空，别挤成一坨喵~
    let step: u16 = if area.height as usize >= per_column * 2 {
        2
    } else {
        1
    };
    let rows = (area.height / step) as usize;
    for (item_index, (key, description)) in section.items.iter().enumerate() {
        let column = item_index / per_column;
        let row = item_index % per_column;
        if column >= 2 || row >= rows {
            continue;
        }
        let x = area.x + column as u16 * (column_width + gap);
        let y = area.y + row as u16 * step;
        let column_items = &section.items[column * per_column
            ..((column + 1) * per_column).min(section.items.len())];
        let key_width = column_items
            .iter()
            .map(|(item_key, _)| format::text_width(item_key))
            .max()
            .unwrap_or(1)
            .min(column_width.saturating_sub(12) as usize)
            .max(1);
        // 隔行一条浅浅的底色，条目就不会飘在虚空里喵~
        if row % 2 == 1 {
            fill(
                frame,
                Rect::new(x, y, column_width, 1),
                theme.color("mantle"),
            );
        }
        let key_span = format!(" {key:<key_width$} ");
        let key_span_width = format::text_width(&key_span) as u16;
        frame.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                key_span,
                Style::default()
                    .fg(color)
                    .bg(theme.color("surface1"))
                    .add_modifier(Modifier::BOLD),
            )])),
            Rect::new(x, y, key_span_width.min(column_width), 1),
        );
        let detail_x = x + key_span_width.min(column_width) + 1;
        let detail_width = (x + column_width).saturating_sub(detail_x);
        if detail_width > 2 {
            frame.render_widget(
                Paragraph::new(format::truncate(description, detail_width as usize))
                    .style(Style::default().fg(theme.color("subtext1"))),
                Rect::new(detail_x, y, detail_width, 1),
            );
        }
    }
}

fn draw_issue_thread_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 32 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下议题详情喵~",
        );
        return;
    }
    let Some(issue) = app.issue_open.clone() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有议题喵~",
            "先回议题列表挑一个嘛喵~",
        );
        return;
    };

    // ── 顶栏：返回、标题、刷新喵~ ───────────────────────────
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::Refresh,
        false,
    );
    let title = format!(
        "{} #{} {} · {}",
        icons::ISSUE,
        issue.number,
        issue.kind_label(),
        app.issue_repo_label()
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // ── Hero 圆角卡片：状态、标题、作者和操作按钮喵~ ──────────
    let (state_icon, color) = issue_status_icon(&issue);
    let accent = theme.color(color);
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent)),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let pill_text = format!("{state_icon} {}", issue.state_label());
    let pill_width = format::text_width(&pill_text) + 2;
    let title_budget = (hero_width as usize).saturating_sub(pill_width + 4).max(8);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {pill_text} "),
                Style::default()
                    .bg(accent)
                    .fg(theme.on_accent())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                format::truncate(&format::clean_text(&issue.title), title_budget),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let author = issue.author();
    let subtitle = format!(
        "{} {}  ·  {} {}  ·  {} {} 条评论{}",
        icons::USER,
        if author.is_empty() { "未知" } else { author },
        icons::CLOCK,
        format::relative_time(&issue.created_at),
        icons::COMMENT,
        issue.comments,
        if app.issue_detail_loading.is_some() {
            format!("  ·  {} 刷新中", app.spinner())
        } else {
            String::new()
        }
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&subtitle, hero_width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    // 第三行：开关 / 合并 / 浏览器按钮喵~
    let mut button_x = hero_x;
    let state_label = if issue.state == "open" {
        icons::label(icons::X_CIRCLE, "关闭喵~")
    } else {
        icons::label(icons::CHECK_CIRCLE, "重新打开喵~")
    };
    let state_width = format::text_width(&state_label) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(button_x, hero.y + 3, state_width, 1),
        &state_label,
        Action::ToggleIssueState,
        false,
    );
    button_x += state_width + 1;
    if issue.is_pull_request() {
        let merge = icons::label(icons::PULL, "合并喵~");
        let merge_width = format::text_width(&merge) as u16 + 4;
        if button_x + merge_width <= hero_x + hero_width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(button_x, hero.y + 3, merge_width, 1),
                &merge,
                Action::MergePull,
                true,
            );
            button_x += merge_width + 1;
        }
    }
    let browser = icons::label(icons::EXTERNAL, "浏览器喵~");
    let browser_width = format::text_width(&browser) as u16 + 4;
    if button_x + browser_width <= hero_x + hero_width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(button_x, hero.y + 3, browser_width, 1),
            &browser,
            Action::OpenExternal(issue.html_url.clone()),
            false,
        );
    }
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 滚正文  ·  PgUp/PgDn 翻页  ·  c 评论  ·  x 开关  ·  M 合并  ·  o 浏览器喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 正文圆角面板 + 右侧细节面板 + 底部评论框喵~ ──────────
    let composer_height = if app.issue_comment_focus { 5 } else { 1 };
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top + composer_height + 1),
    );
    if content.height < 3 {
        return;
    }
    let side_width = if content.width >= 100 {
        (content.width / 3).max(28)
    } else {
        0
    };
    let gap = if side_width > 0 { 2 } else { 0 };
    let thread_rect = Rect::new(
        content.x,
        content.y,
        content.width.saturating_sub(side_width + gap),
        content.height,
    );
    app.layout.list = thread_rect;
    draw_issue_thread(frame, app, theme, thread_rect, &issue);
    if side_width > 0 {
        let side_rect = Rect::new(
            content.x + thread_rect.width + gap,
            content.y,
            side_width,
            content.height,
        );
        app.layout.detail = side_rect;
        draw_issue_side(frame, app, theme, side_rect, &issue);
    }

    let composer_y = inner.y + inner.height.saturating_sub(composer_height);
    draw_issue_composer(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, composer_y, inner.width, composer_height),
    );
}

fn draw_issue_thread(frame: &mut Frame, app: &mut App, theme: &Theme, area: Rect, issue: &Issue) {
    if area.width < 12 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    // 正文住进圆角面板里，和发行版详情的说明卡一个模样喵~
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::BOOK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "正文与评论喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let body = block.inner(area);
    let body = Rect::new(
        body.x + 1,
        body.y,
        body.width.saturating_sub(2),
        body.height,
    );
    let width = body.width.max(8) as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(
            format!("{} ", icons::COMMENT),
            Style::default().fg(theme.color("blue")),
        ),
        Span::styled(
            format!(
                "{} 的正文喵~",
                if issue.author().is_empty() {
                    "未知"
                } else {
                    issue.author()
                }
            ),
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.extend(markdown_lines(issue.body_text(), width, theme));
    lines.extend(issue_timeline_lines(
        &app.issue_timeline,
        app.issue_timeline_loading,
        width,
        theme,
    ));
    if app.issue_comments.is_empty() {
        lines.push(Line::from(""));
        let note = if app.issue_comments_loading.is_some() {
            format!("{} 人家正在翻评论喵~...", app.spinner())
        } else {
            "还没有人评论喵~".to_string()
        };
        lines.push(Line::from(Span::styled(
            note,
            Style::default().fg(theme.color("overlay0")),
        )));
    } else {
        for (index, comment) in app.issue_comments.iter().enumerate() {
            lines.push(Line::from(""));
            lines.push(horizontal_rule(width, theme));
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::COMMENT),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format!(
                        "{} · 第 {} 条评论喵~",
                        if comment.author().is_empty() {
                            "未知"
                        } else {
                            comment.author()
                        },
                        index + 1
                    ),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" · {}", format::relative_time(&comment.created_at)),
                    Style::default().fg(theme.color("overlay0")),
                ),
            ]));
            lines.extend(markdown_lines(comment.body_text(), width, theme));
        }
    }
    app.issue_scroll_max = lines.len().saturating_sub(body.height as usize) as u16;
    app.issue_scroll = app.issue_scroll.min(app.issue_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.issue_scroll, 0)),
        body,
    );
}

fn issue_ref_label(issue: &Issue) -> String {
    let url = issue.html_url.trim_end_matches('/');
    let path = url.strip_prefix("https://github.com/").unwrap_or(url);
    let mut parts = path.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    if owner.is_empty() || repo.is_empty() {
        format!("#{}", issue.number)
    } else {
        format!("{owner}/{repo}#{}", issue.number)
    }
}

fn issue_timeline_lines(
    events: &[IssueTimelineEvent],
    loading: Option<u64>,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    if events.is_empty() && loading.is_none() {
        return Vec::new();
    }
    let mut lines = vec![
        Line::from(""),
        horizontal_rule(width, theme),
        Line::from(vec![
            Span::styled(
                format!("{} ", icons::NETWORK),
                Style::default().fg(theme.color("lavender")),
            ),
            Span::styled(
                "时间线喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" · {} 条", events.len()),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]),
    ];
    if events.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("{} 人家还在翻引用记录喵~...", icons::INFO),
            Style::default().fg(theme.color("overlay0")),
        )));
        return lines;
    }
    for event in events {
        let actor = event.actor_login();
        let label = event
            .label
            .as_ref()
            .map(|label| format::clean_text(&label.name))
            .unwrap_or_default();
        let assignee = event
            .assignee
            .as_ref()
            .map(|user| user.login.clone())
            .unwrap_or_default();
        let reviewer = event
            .requested_reviewer
            .as_ref()
            .map(|user| user.login.clone())
            .unwrap_or_default();
        let milestone = event
            .milestone
            .as_ref()
            .map(|milestone| format::clean_text(&milestone.title))
            .unwrap_or_default();
        let sha = event
            .commit_id
            .as_deref()
            .map(|sha| sha.get(..7).unwrap_or(sha))
            .unwrap_or("");
        let (icon, color, text) = match event.event.as_str() {
            "cross-referenced" => (icons::NETWORK, "lavender", "引用了这个议题喵~".to_string()),
            "referenced" if !sha.is_empty() => (
                icons::COMMIT,
                "yellow",
                format!("在提交 {sha} 里提到了这个议题喵~"),
            ),
            "referenced" => (icons::COMMIT, "yellow", "提到了这个议题喵~".to_string()),
            "closed" => (icons::X_CIRCLE, "red", "关闭了这个议题喵~".to_string()),
            "reopened" => (
                icons::CHECK_CIRCLE,
                "green",
                "重新打开了这个议题喵~".to_string(),
            ),
            "merged" => (icons::CHECK_CIRCLE, "blue", "合并了这个请求喵~".to_string()),
            "assigned" if !assignee.is_empty() => (
                icons::USER,
                "green",
                format!("把议题指派给 @{assignee} 喵~"),
            ),
            "unassigned" if !assignee.is_empty() => (
                icons::USER,
                "overlay0",
                format!("取消了对 @{assignee} 的指派喵~"),
            ),
            "labeled" if !label.is_empty() => {
                (icons::TAG, "peach", format!("加了标签「{label}」喵~"))
            }
            "unlabeled" if !label.is_empty() => {
                (icons::TAG, "overlay0", format!("移除了标签「{label}」喵~"))
            }
            "milestoned" if !milestone.is_empty() => (
                icons::CLOCK,
                "yellow",
                format!("放进了里程碑「{milestone}」喵~"),
            ),
            "demilestoned" if !milestone.is_empty() => (
                icons::CLOCK,
                "overlay0",
                format!("移出了里程碑「{milestone}」喵~"),
            ),
            "renamed" => {
                let rename = event.rename.as_ref();
                let from = rename
                    .map(|rename| format::clean_text(&rename.from))
                    .unwrap_or_default();
                let to = rename
                    .map(|rename| format::clean_text(&rename.to))
                    .unwrap_or_default();
                (
                    icons::COMMENT,
                    "blue",
                    format!("把标题从「{from}」改成「{to}」喵~"),
                )
            }
            "review_requested" if !reviewer.is_empty() => {
                (icons::EYE, "sky", format!("请求 @{reviewer} 审查喵~"))
            }
            "review_request_removed" if !reviewer.is_empty() => (
                icons::EYE,
                "overlay0",
                format!("取消了 @{reviewer} 的审查请求喵~"),
            ),
            "committed" if !sha.is_empty() => {
                (icons::COMMIT, "yellow", format!("推送了提交 {sha} 喵~"))
            }
            "connected" => (
                icons::PULL,
                "blue",
                "关联了另一个议题或合并请求喵~".to_string(),
            ),
            "disconnected" => (
                icons::PULL,
                "overlay0",
                "取消关联了另一个议题或合并请求喵~".to_string(),
            ),
            "pinned" => (icons::PIN, "mauve", "把这个议题置顶了喵~".to_string()),
            "unpinned" => (icons::PIN, "overlay0", "取消置顶这个议题喵~".to_string()),
            "locked" => (icons::LOCK, "red", "锁定了这个议题喵~".to_string()),
            "unlocked" => (icons::LOCK, "green", "解锁了这个议题喵~".to_string()),
            "marked_as_duplicate" => (icons::COPY, "yellow", "把这个议题标成重复喵~".to_string()),
            "unmarked_as_duplicate" => (icons::COPY, "overlay0", "取消重复标记喵~".to_string()),
            "commented" | "" => continue,
            other => (icons::INFO, "overlay0", format!("{other} 喵~")),
        };
        let mut spans = vec![Span::styled(
            format!("{icon} "),
            Style::default().fg(theme.color(color)),
        )];
        if !actor.is_empty() {
            spans.push(Span::styled(
                format!("@{actor} "),
                Style::default().fg(theme.color("subtext1")),
            ));
        }
        spans.push(Span::styled(
            text,
            Style::default().fg(theme.color("subtext0")),
        ));
        if !event.created_at.is_empty() {
            spans.push(Span::styled(
                format!(" · {}", format::relative_time(&event.created_at)),
                Style::default().fg(theme.color("overlay0")),
            ));
        }
        lines.push(Line::from(spans));
        if event.event == "cross-referenced"
            && let Some(source) = event
                .source
                .as_ref()
                .and_then(|source| source.issue.as_ref())
        {
            lines.push(Line::from(vec![
                Span::raw("   "),
                Span::styled(
                    format!(
                        "{} · {} · {}",
                        issue_ref_label(source),
                        source.kind_label(),
                        source.state_label()
                    ),
                    Style::default().fg(theme.color("blue")),
                ),
            ]));
            let title = format::clean_text(&source.title);
            for line in format::wrap_text(&title, width.saturating_sub(5).max(8), 2) {
                lines.push(Line::from(vec![
                    Span::raw("   "),
                    Span::styled(line, Style::default().fg(theme.color("subtext1"))),
                ]));
            }
        }
    }
    lines
}

fn draw_issue_side(frame: &mut Frame, app: &mut App, theme: &Theme, area: Rect, issue: &Issue) {
    if area.width < 10 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                "细节喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let mut rows: Vec<(String, Color)> = Vec::new();
    rows.push((format!("{} 状态喵~", icons::INFO), theme.color("overlay0")));
    rows.push((
        format!(
            "{} · {}",
            issue.state_label(),
            if issue.is_pull_request() {
                "合并请求"
            } else {
                "议题"
            }
        ),
        theme.color(issue_status_icon(issue).1),
    ));
    if issue.is_pull_request() {
        rows.push((
            if issue.is_merged() {
                "已合并喵~".to_string()
            } else {
                "还没合并喵~".to_string()
            },
            theme.color("subtext0"),
        ));
    }
    rows.push((String::new(), theme.color("base")));
    rows.push((format!("{} 标签喵~", icons::TAG), theme.color("overlay0")));
    if issue.labels.is_empty() {
        rows.push(("没有标签喵~".to_string(), theme.color("overlay0")));
    } else {
        for label in issue.labels.iter().take(6) {
            rows.push((
                format!("· {}", format::clean_text(&label.name)),
                issue_label_color(theme, &label.color),
            ));
        }
    }
    rows.push((String::new(), theme.color("base")));
    rows.push((format!("{} 指派喵~", icons::USER), theme.color("overlay0")));
    if issue.assignees.is_empty() {
        rows.push(("还没指派喵~".to_string(), theme.color("overlay0")));
    } else {
        for assignee in issue.assignees.iter().take(4) {
            rows.push((format!("@{}", assignee.login), theme.color("green")));
        }
    }
    if let Some(milestone) = issue.milestone.as_ref() {
        rows.push((String::new(), theme.color("base")));
        rows.push((
            format!("{} 里程碑喵~", icons::CLOCK),
            theme.color("overlay0"),
        ));
        rows.push((format::clean_text(&milestone.title), theme.color("yellow")));
    }
    let references = app
        .issue_timeline
        .iter()
        .filter(|event| matches!(event.event.as_str(), "cross-referenced" | "referenced"))
        .count();
    if references > 0 {
        rows.push((String::new(), theme.color("base")));
        rows.push((
            format!("{} 引用喵~", icons::NETWORK),
            theme.color("overlay0"),
        ));
        rows.push((
            format!("{references} 处提到这个议题喵~"),
            theme.color("lavender"),
        ));
    }
    rows.push((String::new(), theme.color("base")));
    rows.push((
        format!("{} 评论喵~", icons::COMMENT),
        theme.color("overlay0"),
    ));
    rows.push((
        format!(
            "{} 条 · {} 个文件改动",
            issue.comments,
            app.issue_pr_files.len()
        ),
        theme.color("subtext0"),
    ));
    if issue.is_pull_request() && !app.issue_pr_files.is_empty() {
        rows.push((String::new(), theme.color("base")));
        rows.push((
            format!("{} 改动文件喵~", icons::CODE),
            theme.color("overlay0"),
        ));
        for file in app.issue_pr_files.iter().take(10) {
            rows.push((
                format!(
                    "{} +{} -{}",
                    format::truncate(&file.filename, inner.width.saturating_sub(10) as usize),
                    file.additions,
                    file.deletions
                ),
                theme.color("subtext0"),
            ));
        }
        if app.issue_pr_files.len() > 10 {
            rows.push((
                format!("还有 {} 个喵~", app.issue_pr_files.len() - 10),
                theme.color("overlay0"),
            ));
        }
    }
    for (index, (text, color)) in rows.iter().take(inner.height as usize).enumerate() {
        frame.render_widget(
            Paragraph::new(format::truncate(text, inner.width as usize))
                .style(Style::default().fg(*color)),
            Rect::new(inner.x, inner.y + index as u16, inner.width, 1),
        );
    }
}

fn draw_issue_composer(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    if area.height == 0 || area.width < 12 {
        return;
    }
    if !app.issue_comment_focus {
        let hint = format!(
            "{} 按 c 写评论喵~  Ctrl+S 发送  Esc 返回喵~",
            icons::COMMENT
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&hint, area.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(area.x, area.y, area.width, 1),
        );
        register(hits, area, Action::FocusIssueComment);
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.color("blue")));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width.max(1) as usize;
    let height = inner.height as usize;
    let (lines, cursor_row, cursor_column) = format::multiline_layout(
        &app.issue_comment_input.value,
        app.issue_comment_input.cursor,
        width,
    );
    let start = cursor_row.saturating_sub(height.saturating_sub(1));
    let visible: Vec<Line> = if app.issue_comment_input.is_empty() {
        vec![Line::from(Span::styled(
            "写点评论喵~ Ctrl+S 发送",
            Style::default().fg(theme.color("overlay0")),
        ))]
    } else {
        lines
            .iter()
            .skip(start)
            .take(height)
            .map(|line| {
                Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(theme.color("text")),
                ))
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(visible), inner);
    if !app.issue_comment_saving && height > 0 {
        let row = cursor_row.saturating_sub(start).min(height - 1);
        let column = cursor_column.min(width.saturating_sub(1));
        frame.set_cursor_position(Position::new(inner.x + column as u16, inner.y + row as u16));
    }
    register(hits, inner, Action::FocusIssueComment);
    let submit = if app.issue_comment_saving {
        format!("{} 发送中...", app.spinner())
    } else {
        icons::label(icons::COMMENT, "发送喵~")
    };
    let submit_width = format::text_width(&submit) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            area.x + area.width.saturating_sub(submit_width + 1),
            area.y + area.height.saturating_sub(1),
            submit_width,
            1,
        ),
        &submit,
        Action::SubmitIssueComment,
        true,
    );
}

fn draw_local_clone_summary(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 10 || inner.height < 10 {
        return;
    }
    frame.render_widget(
        Paragraph::new(icons::label(icons::FOLDER_OPEN, "本地小账本喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(app.local_clones.len().to_string()).style(
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("个仓库在专用目录里喵~").style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
    let clean = app
        .local_clones
        .iter()
        .filter(|clone| clone.dirty == 0)
        .count();
    let dirty = app
        .local_clones
        .iter()
        .filter(|clone| clone.dirty > 0)
        .count();
    let behind = app
        .local_clones
        .iter()
        .filter(|clone| clone.behind > 0)
        .count();
    let checked = app
        .local_clones
        .iter()
        .filter(|clone| clone.checked)
        .count();
    let stats = [
        (format!("{} 干净喵~", clean), theme.color("green")),
        (format!("{} 有改动喵~", dirty), theme.color("peach")),
        (format!("{} 待拉取喵~", behind), theme.color("blue")),
        (format!("{} 已检查喵~", checked), theme.color("overlay0")),
    ];
    let mut y = inner.y + 5;
    for (text, color) in stats {
        frame.render_widget(
            Paragraph::new(text).style(Style::default().fg(color)),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    y += 1;
    if y < inner.y + inner.height {
        frame.render_widget(
            Paragraph::new(icons::label(icons::FOLDER_OPEN, "目录喵~"))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
        for line in format::wrap_text(
            &format::display_path(&app.config.expanded_local_clone_dir()),
            inner.width as usize,
            3,
        ) {
            if y >= inner.y + inner.height {
                break;
            }
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }
    let tips_y = inner.y + inner.height.saturating_sub(4);
    if tips_y > y {
        let tips = [
            "n 克隆 · Enter 进入",
            "p Pull · u 检查更新",
            "b 分支 · y 复制路径 · O 浏览器",
        ];
        for (index, line) in tips.into_iter().enumerate() {
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(inner.x, tips_y + index as u16, inner.width, 1),
            );
        }
    }
}

fn draw_backlog_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    frame.render_widget(Clear, area);
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 12 || inner.width < 36 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下后台任务页喵~",
        );
        return;
    }

    // 顶栏：返回、标题、刷新，和提交页同款喵~
    let back_label = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back_label) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    let back_hover = app.hover.as_ref() == Some(&Action::Back);
    frame.render_widget(
        Paragraph::new(back_label).style(if back_hover {
            Style::default().fg(theme.color("blue"))
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        back_rect,
    );
    register(hits, back_rect, Action::Back);

    let refresh_label = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh_label) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh_label,
        Action::Refresh,
        false,
    );
    let title_width = refresh_x.saturating_sub(inner.x + back_width + 2);
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} 后台任务喵~", icons::TERMINAL),
            title_width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    let active = app.download_jobs.len();
    let clone_count = app
        .download_history
        .iter()
        .filter(|item| item.is_clone())
        .count();
    let file_count = app.download_history.len().saturating_sub(clone_count);
    let total: u64 = app
        .download_history
        .iter()
        .filter(|item| !item.is_clone())
        .map(|item| item.size)
        .sum();
    let missing = app
        .download_history
        .iter()
        .filter(|item| !std::path::Path::new(&item.path).exists())
        .count();

    // ── Hero 圆角卡片：总览、快捷操作和小抄喵~ ──────────
    let accent = theme.color("mauve");
    let hero = Rect::new(inner.x, inner.y + 1, inner.width, 6);
    fill(frame, hero, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(accent))
            .title(Line::from(Span::styled(
                format!(" {} 后台概览喵~ ", icons::TERMINAL),
                Style::default()
                    .fg(accent)
                    .add_modifier(Modifier::BOLD),
            )))
            .title_top(
                Line::from(Span::styled(
                    " 9 / Esc 返回喵~ ",
                    Style::default().fg(theme.color("overlay0")),
                ))
                .right_aligned(),
            ),
        hero,
    );
    let hero_x = hero.x + 2;
    let hero_width = hero.width.saturating_sub(4);

    let pill_text = format!("{} {active} 个在跑", icons::TERMINAL);
    let pill_width = format::text_width(&pill_text) + 2;
    let summary_budget = (hero_width as usize).saturating_sub(pill_width + 2).max(6);
    let pill_bg = if active > 0 {
        theme.color("peach")
    } else {
        theme.color("surface2")
    };
    let pill_fg = if active > 0 {
        theme.on_accent()
    } else {
        theme.color("subtext0")
    };
    let summary = if let Some(job) = app.download_jobs.first() {
        let progress = job
            .total
            .filter(|total| *total > 0)
            .map(|total| {
                let percent = (job.received.saturating_mul(100) / total).min(100);
                format!(" · {percent}%")
            })
            .unwrap_or_default();
        let extra = active.saturating_sub(1);
        let queue = if extra > 0 {
            format!(" · 还有 {extra} 个排队")
        } else {
            String::new()
        };
        format!(
            "{} {} · {}{progress}{queue}",
            app.spinner(),
            job.kind.label(),
            job.label
        )
    } else {
        "现在没有在跑的任务喵~ 下载和克隆会自己跑到这里来~".to_string()
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {pill_text} "),
                Style::default()
                    .bg(pill_bg)
                    .fg(pill_fg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                format::truncate(&summary, summary_budget),
                Style::default()
                    .fg(if active > 0 {
                        theme.color("text")
                    } else {
                        theme.color("subtext0")
                    })
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(hero_x, hero.y + 1, hero_width, 1),
    );

    let mut stats = vec![
        Span::styled(
            format!("{} 条历史", app.download_history.len()),
            Style::default().fg(theme.color("subtext0")),
        ),
        Span::styled("  ·  ", Style::default().fg(theme.color("surface2"))),
        Span::styled(
            format!("{clone_count} 个克隆"),
            Style::default().fg(theme.color("mauve")),
        ),
        Span::styled("  ·  ", Style::default().fg(theme.color("surface2"))),
        Span::styled(
            format!("{file_count} 个文件"),
            Style::default().fg(theme.color("subtext0")),
        ),
        Span::styled("  ·  ", Style::default().fg(theme.color("surface2"))),
        Span::styled(
            format!("总大小 {}", format::format_size(total)),
            Style::default().fg(theme.color("green")),
        ),
    ];
    if missing > 0 {
        stats.push(Span::styled(
            "  ·  ",
            Style::default().fg(theme.color("surface2")),
        ));
        stats.push(Span::styled(
            format!("{} {missing} 个找不到", icons::WARNING),
            Style::default().fg(theme.color("red")),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(stats)),
        Rect::new(hero_x, hero.y + 2, hero_width, 1),
    );

    let buttons = [
        (
            format!("{} 进入目录", icons::FOLDER_OPEN),
            Action::OpenDownloadFile,
            true,
        ),
        (
            format!("{} 外部打开", icons::EXTERNAL),
            Action::OpenDownloadLocation,
            false,
        ),
        (
            format!("{} 下载目录", icons::DOWNLOAD),
            Action::OpenDownloadDir,
            false,
        ),
        (
            format!("{} 复制路径", icons::COPY),
            Action::CopyDownloadPath,
            false,
        ),
        (
            format!("{} 清空历史", icons::TRASH),
            Action::ClearDownloadHistory,
            false,
        ),
    ];
    let mut x = hero_x;
    for (label, action, primary) in buttons {
        let width = format::text_width(&label) as u16 + 4;
        if x + width > hero_x + hero_width {
            break;
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, hero.y + 3, width, 1),
            &label,
            action,
            primary,
        );
        x += width + 1;
    }

    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!(
                "{} j/k 挑历史 · Enter 退出并 cd 到目录 · o 外部打开 · d 下载目录 · y 复制路径 · x 清空喵~",
                icons::INFO
            ),
            hero_width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(hero_x, hero.y + 4, hero_width, 1),
    );

    // ── 左右圆角面板：下载历史 + 记录详情喵~ ─────────────
    let content_top = hero.y + hero.height + 1;
    let content = Rect::new(
        inner.x,
        content_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(content_top),
    );
    if content.height < 4 {
        return;
    }
    let history_rect = if active > 0 && content.height >= 10 {
        let available = content.height.saturating_sub(6);
        let ideal = (active.min(6) as u16) * 2 + if active > 6 { 3 } else { 2 };
        let jobs_height = ideal.min(available).max(4);
        let panels = Layout::vertical([Constraint::Length(jobs_height), Constraint::Min(5)])
            .spacing(1)
            .split(content);
        draw_active_downloads(frame, app, theme, panels[0]);
        panels[1]
    } else {
        content
    };
    draw_backlog_history(frame, app, theme, history_rect, hits);
}

fn draw_backlog_history(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    content: Rect,
    hits: &mut Vec<HitBox>,
) {
    if content.width < 16 || content.height < 3 {
        return;
    }
    let card_title = Line::from(vec![
        Span::styled(
            format!(" {} ", icons::DOWNLOAD),
            Style::default().fg(theme.color("mauve")),
        ),
        Span::styled(
            "最近下载喵~",
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {} 条喵~ ", app.download_history.len()),
            Style::default().fg(theme.color("overlay0")),
        ),
    ]);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(card_title.clone())
        .title_top(
            Line::from(Span::styled(
                " Enter 进入目录喵~ ",
                Style::default().fg(theme.color("overlay0")),
            ))
            .right_aligned(),
        );

    if app.download_history.is_empty() {
        app.download_history_selected = 0;
        fill(frame, content, theme.color("mantle"));
        frame.render_widget(block.clone(), content);
        let inner = block.inner(content);
        let body = Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            inner.height,
        );
        app.layout.list = body;
        app.layout.detail = Rect::default();
        let hint = if app.download_jobs.is_empty() {
            "去发行版详情或标签页下载文件、克隆仓库，人家都会记住喵~"
        } else {
            "正在下载的文件完成之后，就会乖乖记到这里啦喵~"
        };
        draw_center_message(frame, theme, body, "还没有下载记录喵~", hint);
        return;
    }

    let detail_width = if content.width >= 104 && content.height >= 10 {
        42
    } else if content.width >= 88 && content.height >= 10 {
        34
    } else {
        0
    };
    let list_width = if detail_width > 0 {
        content.width.saturating_sub(detail_width + 2)
    } else {
        content.width
    };
    let list_rect = Rect::new(content.x, content.y, list_width, content.height);
    fill(frame, list_rect, theme.color("mantle"));
    frame.render_widget(block.clone(), list_rect);
    let card_inner = block.inner(list_rect);
    let list = Rect::new(
        card_inner.x + 1,
        card_inner.y,
        card_inner.width.saturating_sub(2),
        card_inner.height,
    );
    app.layout.list = list;
    if detail_width > 0 {
        let detail_rect = Rect::new(
            content.x + list_width + 2,
            content.y,
            detail_width,
            content.height,
        );
        app.layout.detail = detail_rect;
        draw_download_detail(frame, app, theme, detail_rect);
    } else {
        app.layout.detail = Rect::default();
    }

    let viewport = (list.height / 3).max(1) as usize;
    let selected = app
        .download_history_selected
        .min(app.download_history.len() - 1);
    app.download_history_selected = selected;
    let start = list_window_offset(selected, app.download_history.len(), viewport);
    let end = (start + viewport).min(app.download_history.len());
    let now = crate::cache::now_epoch();
    for (offset, index) in (start..end).enumerate() {
        let y = list.y + offset as u16 * 3;
        if y + 3 > list.y + list.height {
            break;
        }
        let record = &app.download_history[index];
        let exists = std::path::Path::new(&record.path).exists();
        let action = Action::SelectDownload(index);
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(list.x, y, list.width, 3);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
        } else if hovered {
            fill(frame, rect, theme.color("surface1"));
        }
        if index == selected {
            fill(
                frame,
                Rect::new(rect.x, rect.y, 1, rect.height),
                theme.color("mauve"),
            );
        }
        let clone = record.is_clone();
        let (icon, icon_color) = if !exists {
            (icons::WARNING, theme.color("red"))
        } else if clone {
            (icons::FOLDER_OPEN, theme.color("mauve"))
        } else {
            (icons::CHECK, theme.color("green"))
        };
        let size_text = if clone {
            "克隆".to_string()
        } else {
            format::format_size(record.size)
        };
        let mut title = vec![
            Span::styled(format!("{icon} "), Style::default().fg(icon_color)),
            Span::styled(
                format::truncate(&record.label, list.width.saturating_sub(40) as usize),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                if clone { " 克隆 " } else { " 文件 " },
                Style::default()
                    .bg(if clone {
                        theme.color("mauve")
                    } else {
                        theme.color("surface1")
                    })
                    .fg(if clone {
                        theme.on_accent()
                    } else {
                        theme.color("subtext0")
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
        ];
        title.push(Span::styled(
            format!(
                "{}  {}",
                size_text,
                format::relative_epoch(record.at, now)
            ),
            Style::default().fg(theme.color("overlay0")),
        ));
        frame.render_widget(
            Paragraph::new(Line::from(title)),
            Rect::new(list.x + 2, y, list.width.saturating_sub(2), 1),
        );
        let source = if record.source.trim().is_empty() {
            "来源未知"
        } else {
            record.source.as_str()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!("来源 {source}  ·  {}", format::timestamp_label(record.at)),
                list.width.saturating_sub(4) as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(list.x + 2, y + 1, list.width.saturating_sub(2), 1),
        );
        let path = format::display_path(std::path::Path::new(&record.path));
        let path = if !exists {
            if clone {
                format!("{path}  ·  仓库目录不见啦")
            } else {
                format!("{path}  ·  文件不见啦")
            }
        } else {
            path
        };
        frame.render_widget(
            Paragraph::new(format::truncate(
                &path,
                list.width.saturating_sub(4) as usize,
            ))
            .style(Style::default().fg(if exists {
                theme.color("subtext0")
            } else {
                theme.color("red")
            })),
            Rect::new(list.x + 2, y + 2, list.width.saturating_sub(2), 1),
        );
        register(hits, rect, action);
    }
}

fn draw_active_downloads(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    if area.width < 24 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    let active = app.download_jobs.len();
    let downloads = app
        .download_jobs
        .iter()
        .filter(|job| job.kind == TaskKind::Download)
        .count();
    let clones = app
        .download_jobs
        .iter()
        .filter(|job| job.kind == TaskKind::Clone)
        .count();
    let locals = active.saturating_sub(downloads + clones);
    let mut notes = Vec::new();
    if downloads > 0 {
        notes.push(format!("下载 {downloads}"));
    }
    if clones > 0 {
        notes.push(format!("克隆 {clones}"));
    }
    if locals > 0 {
        notes.push(format!("本地 {locals}"));
    }
    let mut block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(if active > 0 {
            theme.color("peach")
        } else {
            theme.color("surface1")
        }))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::TERMINAL),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(
                "进行中喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {active} 个喵~ "),
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    if !notes.is_empty() {
        block = block.title_top(
            Line::from(Span::styled(
                format!(" {} · 后台并行喵~ ", notes.join(" · ")),
                Style::default().fg(theme.color("overlay0")),
            ))
            .right_aligned(),
        );
    }
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let body = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    if body.width < 12 || body.height == 0 {
        return;
    }
    if active == 0 {
        frame.render_widget(
            Paragraph::new("现在没有在跑的任务喵~ 下载或克隆的时候会自己跑到这里来~")
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    let rows = body.height as usize;
    let mut shown = (rows / 2).min(active);
    let mut extra = active.saturating_sub(shown);
    if extra > 0 && rows <= shown * 2 && shown > 1 {
        shown -= 1;
        extra = active.saturating_sub(shown);
    }
    for (index, job) in app.download_jobs.iter().take(shown).enumerate() {
        draw_active_download_row(
            frame,
            app,
            theme,
            job,
            Rect::new(body.x, body.y + index as u16 * 2, body.width, 2),
        );
    }
    if extra > 0 {
        let note_y = body.y + shown as u16 * 2;
        if note_y < body.y + body.height {
            frame.render_widget(
                Paragraph::new(format!("还有 {extra} 个任务在后台排队喵~"))
                    .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(body.x, note_y, body.width, 1),
            );
        }
    }
}

fn draw_active_download_row(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    job: &DownloadJob,
    area: Rect,
) {
    let width = area.width as usize;
    if width < 12 {
        return;
    }
    let percent = job
        .total
        .filter(|total| *total > 0)
        .map(|total| (job.received.saturating_mul(100) / total).min(100));
    let size = match job.total {
        Some(total) => format!(
            "{} / {}",
            format::format_size(job.received),
            format::format_size(total)
        ),
        None => format::format_size(job.received),
    };
    let tail = match percent {
        Some(value) => format!("{value}%  {size}"),
        None => format!("{size}  ·  进行中喵~"),
    };
    let tail_width = format::text_width(&tail) as u16;
    let (kind_icon, kind_color) = match job.kind {
        TaskKind::Download => (icons::DOWNLOAD, theme.color("mauve")),
        TaskKind::Clone => (icons::REPO, theme.color("blue")),
        TaskKind::Local => (icons::TERMINAL, theme.color("green")),
    };
    let badge = format!("[{}]", job.kind.label());
    let badge_width = format::text_width(&badge) as usize;
    let label_width = (area.width as usize)
        .saturating_sub(tail_width as usize + badge_width + 7)
        .max(4);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", app.spinner()),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled(format!("{kind_icon} "), Style::default().fg(kind_color)),
            Span::styled(badge, Style::default().fg(kind_color)),
            Span::styled(
                format!(" {}", format::truncate(&job.label, label_width)),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(area.x, area.y, area.width, 1),
    );
    frame.render_widget(
        Paragraph::new(tail)
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x, area.y, area.width, 1),
    );

    let bar_color = match job.kind {
        TaskKind::Download => theme.color("mauve"),
        TaskKind::Clone => theme.color("blue"),
        TaskKind::Local => theme.color("green"),
    };
    let bar = (width.saturating_sub(12) / 2).clamp(8, 32);
    let mut spans = Vec::new();
    match percent {
        Some(value) => {
            let filled = bar * value as usize / 100;
            spans.push(Span::styled(
                "█".repeat(filled),
                Style::default().fg(bar_color),
            ));
            spans.push(Span::styled(
                "░".repeat(bar.saturating_sub(filled)),
                Style::default().fg(theme.color("surface2")),
            ));
        }
        None => {
            // 不知道总大小的时候，让人家的小光块跑来跑去喵~
            let phase = (job.started_at.elapsed().as_millis() / 110) as usize % (bar + 8);
            let start = phase.saturating_sub(8).min(bar);
            let chunk = (bar / 4).max(2);
            let end = (start + chunk).min(bar);
            spans.push(Span::styled(
                "░".repeat(start),
                Style::default().fg(theme.color("surface2")),
            ));
            spans.push(Span::styled(
                "█".repeat(end.saturating_sub(start)),
                Style::default().fg(bar_color),
            ));
            spans.push(Span::styled(
                "░".repeat(bar.saturating_sub(end)),
                Style::default().fg(theme.color("surface2")),
            ));
        }
    }
    let source = if !job.detail.trim().is_empty() {
        job.detail.as_str()
    } else if !job.source.trim().is_empty() {
        job.source.as_str()
    } else {
        "来源未知"
    };
    let note = format!("  {source} · {} 秒", job.started_at.elapsed().as_secs());
    spans.push(Span::styled(
        format::truncate(&note, width.saturating_sub(bar + 2)),
        Style::default().fg(theme.color("overlay0")),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(area.x, area.y + 1, area.width, 1),
    );
}

fn draw_download_detail(frame: &mut Frame, app: &App, theme: &Theme, area: Rect) {
    if area.width < 20 || area.height < 4 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme.color("surface1")))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::INFO),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "记录详情喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let inner = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let width = inner.width as usize;
    if width < 8 || inner.height == 0 {
        return;
    }
    let Some(record) = app.selected_download() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "还没有挑记录喵~",
            "点左边任意一条记录，人家把详情摆在这里喵~",
        );
        return;
    };
    let exists = std::path::Path::new(&record.path).exists();
    let mut lines: Vec<Line> = Vec::new();
    let push = |lines: &mut Vec<Line>, text: &str, style: Style| {
        for part in format::wrap_text(text, width, 4) {
            lines.push(Line::from(Span::styled(part, style)));
        }
    };
    push(
        &mut lines,
        &record.label,
        Style::default()
            .fg(theme.color("text"))
            .add_modifier(Modifier::BOLD),
    );
    lines.push(Line::from(Span::styled(
        "─".repeat(width),
        Style::default().fg(theme.color("surface1")),
    )));
    lines.push(Line::default());
    push(
        &mut lines,
        &format!(
            "来源喵~ {}",
            if record.source.trim().is_empty() {
                "未知"
            } else {
                record.source.as_str()
            }
        ),
        Style::default().fg(theme.color("subtext0")),
    );
    push(
        &mut lines,
        &format!(
            "时间喵~ {}（{}）",
            format::timestamp_label(record.at),
            format::relative_epoch(record.at, crate::cache::now_epoch())
        ),
        Style::default().fg(theme.color("subtext0")),
    );
    let clone = record.is_clone();
    push(
        &mut lines,
        &format!(
            "类型喵~ {}",
            if clone {
                "克隆的仓库"
            } else {
                "下载的文件"
            }
        ),
        Style::default().fg(if clone {
            theme.color("mauve")
        } else {
            theme.color("subtext0")
        }),
    );
    push(
        &mut lines,
        &if clone {
            "大小喵~ 克隆目录不数大小喵~".to_string()
        } else {
            format!("大小喵~ {}", format::format_size(record.size))
        },
        Style::default().fg(theme.color("subtext0")),
    );
    push(
        &mut lines,
        match (clone, exists) {
            (true, true) => "状态喵~ 仓库目录还在喵~",
            (true, false) => "状态喵~ 仓库目录不见啦，可能被删了喵~",
            (false, true) => "状态喵~ 文件还在喵~",
            (false, false) => "状态喵~ 文件不见啦，可能被搬走了喵~",
        },
        Style::default().fg(if exists {
            theme.color("green")
        } else {
            theme.color("red")
        }),
    );
    lines.push(Line::default());
    push(
        &mut lines,
        &format!(
            "路径喵~ {}",
            format::display_path(std::path::Path::new(&record.path))
        ),
        Style::default().fg(theme.color("subtext0")),
    );
    if !record.url.trim().is_empty() {
        lines.push(Line::default());
        push(
            &mut lines,
            &format!("链接喵~ {}", record.url),
            Style::default().fg(theme.color("overlay0")),
        );
    }
    let target_path = std::path::Path::new(&record.path);
    let target_dir = if clone || target_path.is_dir() {
        target_path.to_path_buf()
    } else {
        target_path
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| target_path.to_path_buf())
    };
    lines.push(Line::default());
    push(
        &mut lines,
        &format!("进入喵~ {}", format::display_path(&target_dir)),
        Style::default().fg(theme.color("mauve")),
    );
    if lines.len() + 1 < inner.height as usize {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            Span::styled(
                " Enter ",
                Style::default()
                    .bg(theme.color("mauve"))
                    .fg(theme.on_accent())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " 退出终端并 cd 到目录喵~",
                Style::default().fg(theme.color("overlay0")),
            ),
        ]));
    }
    lines.truncate(inner.height as usize);
    frame.render_widget(
        Paragraph::new(Text::from(lines)),
        Rect::new(inner.x, inner.y, inner.width, inner.height),
    );
}

fn draw_local_clones_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let summary_width = if area.width >= 118 { 24 } else { 0 };
    let columns =
        Layout::horizontal([Constraint::Length(summary_width), Constraint::Min(34)]).split(area);
    if summary_width > 0 {
        draw_local_clone_summary(frame, app, theme, columns[0]);
    }
    let main = columns[1];
    let inner = Rect::new(
        main.x + 2,
        main.y + 1,
        main.width.saturating_sub(4),
        main.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 34 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下本地克隆页喵~",
        );
        return;
    }

    draw_page_title(
        frame,
        app,
        theme,
        inner,
        &icons::label(icons::FOLDER_OPEN, "本地克隆喵~"),
        "clone 到专用目录的仓库，Pull / 检查更新都在这喵~",
        "刷新一下喵~",
        Action::RefreshLocalClones,
        hits,
    );
    let clean = app
        .local_clones
        .iter()
        .filter(|clone| clone.dirty == 0)
        .count();
    let dirty = app
        .local_clones
        .iter()
        .filter(|clone| clone.dirty > 0)
        .count();
    let behind = app
        .local_clones
        .iter()
        .filter(|clone| clone.behind > 0)
        .count();
    let checked = app
        .local_clones
        .iter()
        .filter(|clone| clone.checked)
        .count();
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} 个仓库", app.local_clones.len()),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   ·   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(
                format!("{} 干净", clean),
                Style::default().fg(theme.color("green")),
            ),
            Span::styled("   ·   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(
                format!("{} 有改动", dirty),
                Style::default().fg(theme.color("peach")),
            ),
            Span::styled("   ·   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(
                format!("{} 待拉取", behind),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled("   ·   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(
                format!("{} 已检查", checked),
                Style::default().fg(theme.color("overlay0")),
            ),
        ])),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );

    let clone_label = icons::label(icons::DOWNLOAD_DIR, "克隆喵~");
    let clone_width = format::text_width(&clone_label) as u16 + 4;
    let root_label = icons::label(icons::FOLDER_OPEN, "根目录喵~");
    let root_width = format::text_width(&root_label) as u16 + 4;
    let edit_label = "编辑目录喵~";
    let edit_width = format::text_width(edit_label) as u16 + 4;
    let mut x = inner.x;
    for (label, width, action, primary) in [
        (clone_label, clone_width, Action::StartLocalClone, true),
        (root_label, root_width, Action::OpenLocalClonesDir, false),
        (
            edit_label.to_string(),
            edit_width,
            Action::StartLocalCloneDirEdit,
            false,
        ),
    ] {
        if x + width > inner.x + inner.width {
            break;
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, inner.y + 3, width, 1),
            &label,
            action,
            primary,
        );
        x += width + 1;
    }

    if app.editing_local_clone_dir {
        let label = icons::label(icons::FOLDER_OPEN, "目录喵~ ");
        let label_width = format::text_width(&label) as u16;
        frame.render_widget(
            Paragraph::new(label).style(Style::default().fg(theme.color("blue"))),
            Rect::new(inner.x, inner.y + 4, label_width, 1),
        );
        let input_x = inner.x + label_width + 1;
        let input_width = inner.width.saturating_sub(label_width + 1);
        let (visible, cursor_column) = visible_input(&app.local_clone_dir_input, true, input_width);
        frame.render_widget(
            Paragraph::new(visible).style(Style::default().fg(theme.color("text"))),
            Rect::new(input_x, inner.y + 4, input_width, 1),
        );
        let x = input_x.saturating_add(cursor_column.min(input_width.saturating_sub(1)));
        frame.set_cursor_position(Position::new(x, inner.y + 4));
    } else {
        let path_label = format!(
            "{} 目录喵~  {}",
            icons::FOLDER_OPEN,
            format::display_path(&app.config.expanded_local_clone_dir())
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&path_label, inner.width as usize))
                .style(Style::default().fg(theme.color("subtext0"))),
            Rect::new(inner.x, inner.y + 4, inner.width, 1),
        );
    }

    let detail_width = if inner.height >= 22 && inner.width >= 104 {
        38
    } else if inner.height >= 22 && inner.width >= 86 {
        33
    } else {
        0
    };
    let action_rows = if detail_width == 0 { 2 } else { 0 };
    let content_bottom = inner.y + inner.height.saturating_sub(action_rows);
    let content = Rect::new(
        inner.x,
        inner.y + 6,
        inner.width,
        content_bottom.saturating_sub(inner.y + 6),
    );
    if content.height < CARD_HEIGHT {
        return;
    }
    let columns =
        Layout::horizontal([Constraint::Min(30), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    draw_local_clone_list(frame, app, theme, columns[0], hits);
    if detail_width > 0 {
        app.layout.detail = columns[1];
        draw_local_clone_detail(frame, app, theme, columns[1], hits);
    } else {
        app.layout.detail = Rect::default();
        draw_local_narrow_actions(
            frame,
            app,
            theme,
            hits,
            Rect::new(
                inner.x,
                inner.y + inner.height.saturating_sub(2),
                inner.width,
                2,
            ),
        );
    }
}

fn draw_local_narrow_actions(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
) {
    let first = [
        (
            icons::label(icons::PLAY, "进入喵~"),
            Action::EnterLocalClone,
            true,
        ),
        (
            icons::label(icons::DOWNLOAD, "Pull 喵~"),
            Action::PullLocalClone,
            false,
        ),
        (
            icons::label(icons::REFRESH, "检查更新喵~"),
            Action::CheckLocalClone,
            false,
        ),
        (
            icons::label(icons::BRANCH, "分支喵~"),
            Action::OpenLocalCloneBranches,
            false,
        ),
    ];
    let mut x = area.x;
    for (label, action, primary) in first {
        let width = format::text_width(&label) as u16 + 4;
        if x + width > area.x + area.width {
            break;
        }
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, area.y, width, 1),
            &label,
            action,
            primary,
        );
        x += width + 1;
    }
    let dir_label = icons::label(icons::FOLDER_OPEN, "目录喵~");
    let dir_width = format::text_width(&dir_label) as u16 + 4;
    if area.x + dir_width <= area.x + area.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(area.x, area.y + 1, dir_width, 1),
            &dir_label,
            Action::OpenLocalCloneDir,
            false,
        );
    }
    let delete_label = icons::label(icons::TRASH, "删除喵~");
    let delete_width = format::text_width(&delete_label) as u16 + 4;
    let delete_rect = Rect::new(area.x + dir_width + 1, area.y + 1, delete_width, 1);
    if delete_rect.x + delete_rect.width <= area.x + area.width {
        draw_local_delete_button(frame, app, theme, hits, delete_rect);
    }
}

fn draw_local_delete_button(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    rect: Rect,
) {
    let hovered = app.hover.as_ref() == Some(&Action::DeleteLocalClone);
    fill(
        frame,
        rect,
        if hovered {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::TRASH, "删除喵~"))
            .alignment(Alignment::Center)
            .style(
                Style::default()
                    .fg(if hovered {
                        theme.color("red")
                    } else {
                        theme.color("peach")
                    })
                    .add_modifier(Modifier::BOLD),
            ),
        rect,
    );
    register(hits, rect, Action::DeleteLocalClone);
}

fn draw_local_clone_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < CARD_HEIGHT {
        return;
    }
    fill(frame, area, theme.color("base"));
    frame.render_widget(
        Paragraph::new(icons::label(icons::FOLDER_OPEN, "本地仓库喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x, area.y, area.width.saturating_sub(12), 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{} 个喵~", app.local_clones.len()))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x, area.y, area.width, 1),
    );
    fill(
        frame,
        Rect::new(area.x, area.y + 1, area.width, 1),
        theme.color("surface0"),
    );
    let body = Rect::new(
        area.x,
        area.y + 2,
        area.width.saturating_sub(1),
        area.height.saturating_sub(2),
    );
    if app.local_clones.is_empty() {
        let (title, detail) = if app.local_clone_loading {
            ("人家正在找本地克隆喵~...", "第一次扫描要一小会儿喵~")
        } else {
            (
                "还没有本地克隆喵~",
                "按 n 或点「克隆」把仓库放进专用目录嘛喵~",
            )
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }
    let viewport = (body.height / CARD_STEP).max(1) as usize;
    let selected = app.local_clone_selected.min(app.local_clones.len() - 1);
    let start = list_window_offset(selected, app.local_clones.len(), viewport);
    let end = (start + viewport).min(app.local_clones.len());
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16 * CARD_STEP;
        if y + CARD_HEIGHT > body.y + body.height {
            break;
        }
        let clone = &app.local_clones[index];
        let action = Action::SelectLocalClone(index);
        let hovered = app.hover.as_ref() == Some(&action);
        let rect = Rect::new(body.x, y, body.width, CARD_HEIGHT);
        draw_local_clone_card(frame, theme, rect, clone, index == selected, hovered);
        register(hits, rect, action);
    }
    if app.local_clones.len() > viewport {
        let scroll_rect = Rect::new(
            area.x + area.width.saturating_sub(1),
            body.y,
            1,
            body.height,
        );
        for y in 0..scroll_rect.height {
            frame.render_widget(
                Paragraph::new("|").style(Style::default().fg(theme.color("surface0"))),
                Rect::new(scroll_rect.x, scroll_rect.y + y, 1, 1),
            );
        }
        let ratio = viewport as f32 / app.local_clones.len() as f32;
        let thumb_height = (body.height as f32 * ratio).max(1.0) as u16;
        let max_offset = app.local_clones.len().saturating_sub(viewport).max(1);
        let offset = (start as f32 / max_offset as f32
            * (body.height.saturating_sub(thumb_height)) as f32) as u16;
        for y in 0..thumb_height {
            frame.render_widget(
                Paragraph::new("|").style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(scroll_rect.x, scroll_rect.y + offset + y, 1, 1),
            );
        }
    }
}

fn draw_local_clone_card(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    clone: &crate::local::LocalClone,
    selected: bool,
    hovered: bool,
) {
    let bg = if selected || hovered {
        theme.color("surface0")
    } else {
        theme.color("mantle")
    };
    fill(frame, area, bg);
    if selected {
        fill(
            frame,
            Rect::new(area.x, area.y, 1, area.height),
            theme.color("blue"),
        );
    } else if hovered {
        fill(
            frame,
            Rect::new(area.x, area.y, 1, area.height),
            theme.color("surface2"),
        );
    }
    let left = area.x + 2;
    let width = area.width.saturating_sub(4);
    let (badge, badge_color) = if clone.behind > 0 {
        (
            format!("{} 落后 {} 个", icons::DOWNLOAD, clone.behind),
            theme.color("blue"),
        )
    } else if clone.ahead > 0 {
        (
            format!("{} 领先 {} 个", icons::COMMIT, clone.ahead),
            theme.color("green"),
        )
    } else {
        (format!("{} 同步喵~", icons::CHECK), theme.color("overlay0"))
    };
    let badge_width = format::text_width(&badge) as u16 + 1;
    let title_width = width.saturating_sub(badge_width);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::FOLDER_OPEN),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                format::truncate(&clone.name, title_width.saturating_sub(2) as usize),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "  {}",
                    format::truncate(
                        clone.full_name.as_deref().unwrap_or(""),
                        title_width.saturating_sub(format::text_width(&clone.name) as u16 + 2)
                            as usize
                    )
                ),
                Style::default().fg(theme.color("overlay0")),
            ),
        ])),
        Rect::new(left, area.y, title_width, 1),
    );
    frame.render_widget(
        Paragraph::new(badge)
            .alignment(Alignment::Right)
            .style(Style::default().fg(badge_color)),
        Rect::new(left, area.y, width, 1),
    );

    let path = format!(
        "{} {}",
        icons::FOLDER_OPEN,
        format::display_path(&clone.path)
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&path, width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(left, area.y + 1, width, 1),
    );

    let branch = if clone.branch.is_empty() {
        "HEAD"
    } else {
        clone.branch.as_str()
    };
    let dirty = if clone.dirty == 0 {
        format!("{} 干净喵~", icons::CHECK)
    } else {
        format!("{} {} 个改动", icons::WARNING, clone.dirty)
    };
    let checked = if clone.checked {
        format!("{} 已检查", icons::CHECK_CIRCLE)
    } else {
        format!("{} 未检查", icons::CLOCK)
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} {}", icons::BRANCH, branch),
                Style::default().fg(theme.color("lavender")),
            ),
            Span::styled("   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(
                dirty,
                Style::default().fg(if clone.dirty == 0 {
                    theme.color("green")
                } else {
                    theme.color("peach")
                }),
            ),
            Span::styled("   ", Style::default().fg(theme.color("overlay0"))),
            Span::styled(checked, Style::default().fg(theme.color("overlay0"))),
        ])),
        Rect::new(left, area.y + 2, width, 1),
    );

    let remote = clone
        .full_name
        .clone()
        .or_else(|| (!clone.remote.is_empty()).then(|| clone.remote.clone()))
        .unwrap_or_else(|| "没有 GitHub 远端喵~".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::GLOBE, remote),
            width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(left, area.y + 3, width, 1),
    );
}

fn draw_local_clone_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 12 || inner.height < 8 {
        return;
    }
    let Some(clone) = app.selected_local_clone() else {
        draw_center_message(
            frame,
            theme,
            area,
            "挑一个本地克隆看看喵~",
            "右边会显示路径、分支和更新状态喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(icons::label(icons::FOLDER_OPEN, "本地小档案喵~"))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::REPO),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                format::truncate(&clone.name, inner.width.saturating_sub(2) as usize),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let remote = clone
        .full_name
        .clone()
        .or_else(|| (!clone.remote.is_empty()).then(|| clone.remote.clone()))
        .unwrap_or_else(|| "没有 GitHub 远端喵~".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::GLOBE, remote),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let mut y = inner.y + 4;
    let facts = [
        (
            "路径喵~",
            format::display_path(&clone.path),
            theme.color("subtext0"),
        ),
        (
            "分支喵~",
            if clone.branch.is_empty() {
                "HEAD".to_string()
            } else {
                clone.branch.clone()
            },
            theme.color("lavender"),
        ),
        (
            "上游喵~",
            if clone.upstream.is_empty() {
                "没有上游喵~".to_string()
            } else {
                clone.upstream.clone()
            },
            theme.color("overlay0"),
        ),
        (
            "状态喵~",
            if clone.dirty == 0 {
                "干净喵~".to_string()
            } else {
                format!("{} 个改动喵~", clone.dirty)
            },
            if clone.dirty == 0 {
                theme.color("green")
            } else {
                theme.color("peach")
            },
        ),
        (
            "同步喵~",
            match (clone.ahead, clone.behind) {
                (0, 0) => "和远端一样喵~".to_string(),
                (ahead, 0) => format!("领先 {ahead} 个提交喵~"),
                (0, behind) => format!("落后 {behind} 个提交喵~"),
                (ahead, behind) => format!("领先 {ahead} · 落后 {behind} 喵~"),
            },
            if clone.behind > 0 {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        ),
        (
            "检查喵~",
            if clone.checked {
                "已经检查过喵~".to_string()
            } else {
                "还没检查喵~".to_string()
            },
            theme.color("overlay0"),
        ),
    ];
    for (label, value, color) in facts {
        let label_width = format::text_width(label) as u16 + 1;
        let value_width = inner.width.saturating_sub(label_width);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{label} "),
                    Style::default().fg(theme.color("blue")),
                ),
                Span::styled(
                    format::truncate(&value, value_width as usize),
                    Style::default().fg(color),
                ),
            ])),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    let action_room = 7u16;
    let file_budget = (inner.y + inner.height)
        .saturating_sub(y + action_room)
        .min(5) as usize;
    if file_budget > 0 && !clone.files.is_empty() {
        for file in clone.files.iter().take(file_budget) {
            let color = if file.untracked() {
                theme.color("overlay0")
            } else if file.index == 'D' || file.worktree == 'D' {
                theme.color("red")
            } else {
                theme.color("peach")
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        format!("{} ", file.status_label()),
                        Style::default().fg(color),
                    ),
                    Span::styled(
                        format::truncate(&file.path, inner.width.saturating_sub(8) as usize),
                        Style::default().fg(theme.color("subtext0")),
                    ),
                ])),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
        if clone.files.len() > file_budget && y < inner.y + inner.height - action_room {
            frame.render_widget(
                Paragraph::new(format!(
                    "… 还有 {} 个改动喵~",
                    clone.files.len() - file_budget
                ))
                .style(Style::default().fg(theme.color("overlay0"))),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }
    if y < inner.y + inner.height {
        // 细线分隔就够啦，整条填色会被当成按钮喵~
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "─".repeat(inner.width as usize),
                Style::default().fg(theme.color("surface1")),
            ))),
            Rect::new(inner.x, y, inner.width, 1),
        );
        y += 1;
    }
    let enter = icons::label(icons::PLAY, "进入仓库页喵~");
    if y < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, inner.width, 1),
            &enter,
            Action::EnterLocalClone,
            true,
        );
        y += 1;
    }
    let check = icons::label(icons::REFRESH, "检查更新喵~");
    if y < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, inner.width, 1),
            &check,
            Action::CheckLocalClone,
            false,
        );
        y += 1;
    }
    let branch = icons::label(icons::BRANCH, "切换分支喵~");
    if y < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, inner.width, 1),
            &branch,
            Action::OpenLocalCloneBranches,
            false,
        );
        y += 1;
    }
    let pull = icons::label(icons::DOWNLOAD, "Pull喵~");
    let pull_width = format::text_width(&pull) as u16 + 4;
    let dir = icons::label(icons::FOLDER_OPEN, "目录喵~");
    let dir_width = format::text_width(&dir) as u16 + 4;
    if y < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, pull_width.min(inner.width), 1),
            &pull,
            Action::PullLocalClone,
            false,
        );
        if pull_width + 1 + dir_width <= inner.width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(inner.x + pull_width + 1, y, dir_width, 1),
                &dir,
                Action::OpenLocalCloneDir,
                false,
            );
        }
        y += 1;
    }
    let copy = icons::label(icons::COPY, "复制路径喵~");
    let copy_width = format::text_width(&copy) as u16 + 4;
    let remote = icons::label(icons::GLOBE, "浏览器喵~");
    let remote_width = format::text_width(&remote) as u16 + 4;
    if y < inner.y + inner.height {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, copy_width.min(inner.width), 1),
            &copy,
            Action::CopyLocalClonePath,
            false,
        );
        if copy_width + 1 + remote_width <= inner.width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(inner.x + copy_width + 1, y, remote_width, 1),
                &remote,
                Action::OpenLocalCloneRemote,
                false,
            );
        }
        y += 1;
    }
    if y < inner.y + inner.height {
        draw_local_delete_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(inner.x, y, inner.width, 1),
        );
    }
}

fn draw_local_clone_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        72,
        14,
        &icons::label(icons::FOLDER_OPEN, "克隆到本地喵~"),
    );
    app.layout.overlay = rect;
    frame.render_widget(
        Paragraph::new("填 owner/name 或 GitHub 链接，人家会放到本地克隆专用目录喵~")
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let input_rect = Rect::new(inner.x, inner.y + 3, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        input_rect,
        "仓库喵~",
        &app.local_clone_input,
        true,
        "owner/name 或 https://github.com/owner/name",
    );
    let directory = app.config.expanded_local_clone_dir();
    let target = local::parse_repo_ref(&app.local_clone_input.value)
        .ok()
        .map(|(_, name)| directory.join(name));
    let target_line = match target {
        Some(path) => format!(
            "{} 会放到 {} 喵~",
            icons::DOWNLOAD_DIR,
            format::display_path(&path)
        ),
        None => format!(
            "{} 本地克隆目录：{} 喵~",
            icons::FOLDER_OPEN,
            format::display_path(&directory)
        ),
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&target_line, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(format::truncate(
            "和普通克隆分开，同名目录会停下来，不会覆盖喵~",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 6, inner.width, 1),
    );
    if let Some(error) = app.local_clone_error.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, inner.y + 8, inner.width, 1),
        );
    }
    let bottom = inner.y + inner.height.saturating_sub(1);
    let cancel = icons::label(icons::BACK, "取消喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, bottom, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let confirm = if app.local_clone_busy.is_some() {
        format!("{} 正在克隆喵~", app.spinner())
    } else {
        icons::label(icons::DOWNLOAD, "开始克隆喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(confirm_width),
            bottom,
            confirm_width,
            1,
        ),
        &confirm,
        Action::ConfirmLocalClone,
        true,
    );
}

fn draw_local_branch_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        62,
        20,
        &icons::label(icons::BRANCH, "切换分支喵~"),
    );
    app.layout.overlay = rect;
    let Some(clone) = app.selected_local_clone() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选本地克隆喵~",
            "先挑一个克隆再换分支嘛喵~",
        );
        return;
    };
    frame.render_widget(
        Paragraph::new(format!(
            "{} · 现在在 {} 喵~",
            format::truncate(&clone.name, inner.width.saturating_sub(14) as usize),
            format::truncate(&clone.branch, 12)
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let list_y = inner.y + 3;
    let list_height = inner.height.saturating_sub(5).max(1) as usize;
    if app.local_clone_branch_loading {
        draw_center_message(
            frame,
            theme,
            Rect::new(inner.x, list_y, inner.width, list_height as u16),
            &format!("{} 正在翻分支喵~...", app.spinner()),
            "本地分支很快就好喵~",
        );
        return;
    }
    if app.local_clone_branches.is_empty() {
        draw_center_message(
            frame,
            theme,
            Rect::new(inner.x, list_y, inner.width, list_height as u16),
            "没有本地分支喵~",
            "这个仓库还没有分支，先提交一次嘛喵~",
        );
        return;
    }
    let selected = app
        .local_clone_branch_selected
        .min(app.local_clone_branches.len() - 1);
    let start = selected.saturating_sub(list_height.saturating_sub(1));
    let end = (start + list_height).min(app.local_clone_branches.len());
    for (offset, (index, branch)) in app
        .local_clone_branches
        .iter()
        .enumerate()
        .skip(start)
        .take(end - start)
        .enumerate()
    {
        let row = Rect::new(inner.x, list_y + offset as u16, inner.width, 1);
        let current = branch == &clone.branch;
        if index == selected {
            fill(frame, row, theme.color("surface0"));
        }
        let marker = if current { "●" } else { "○" };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{marker} "),
                    Style::default().fg(if current {
                        theme.color("green")
                    } else {
                        theme.color("overlay0")
                    }),
                ),
                Span::styled(
                    format::truncate(branch, inner.width.saturating_sub(5) as usize),
                    Style::default().fg(if index == selected {
                        theme.color("blue")
                    } else {
                        theme.color("subtext0")
                    }),
                ),
                Span::styled(
                    if current { "  当前喵~" } else { "" },
                    Style::default().fg(theme.color("overlay0")),
                ),
            ])),
            row,
        );
        register(hits, row, Action::SelectLocalBranch(index));
    }
    frame.render_widget(
        Paragraph::new("j/k 挑   Enter 切换   r 重读   Esc 关闭喵~")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(
            inner.x,
            inner.y + inner.height.saturating_sub(1),
            inner.width,
            1,
        ),
    );
}

fn draw_delete_local_clone_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let width = area.width.saturating_sub(14).min(62);
    let height = area.height.saturating_sub(10).min(12);
    if width < 34 || height < 9 {
        return;
    }
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("red"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(icons::label(icons::TRASH, "删除本地克隆喵~")).style(
            Style::default()
                .fg(theme.color("red"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let Some(clone) = app.local_clone_delete.as_ref() else {
        draw_center_message(
            frame,
            theme,
            inner,
            "没有选克隆喵~",
            "关掉这个小窗口再挑一个嘛喵~",
        );
        app.layout.overlay = rect;
        return;
    };
    let mut y = inner.y + 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("{} {}", icons::FOLDER_OPEN, clone.name),
            inner.width as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format::display_path(&clone.path),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 2;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "会把整个目录从磁盘删掉，不能撤销喵！",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("peach"))),
        Rect::new(inner.x, y, inner.width, 1),
    );
    y += 1;
    frame.render_widget(
        Paragraph::new(format::truncate(
            "确定要删掉这个本地克隆吗喵？",
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("red"))),
        Rect::new(inner.x, y, inner.width, 1),
    );

    let bottom = inner.y + inner.height.saturating_sub(1);
    let mut x = inner.x;
    let confirm = if app.local_clone_busy.is_some() {
        format!("{} 正在删除喵~", app.spinner())
    } else {
        icons::label(icons::TRASH, "确认删除喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    if x + confirm_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, confirm_width, 1),
            &confirm,
            Action::ConfirmDeleteLocalClone,
            true,
        );
        x += confirm_width + 1;
    }
    let cancel = "取消喵~";
    let cancel_width = format::text_width(cancel) as u16 + 4;
    if x + cancel_width <= inner.x + inner.width {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(x, bottom, cancel_width, 1),
            cancel,
            Action::CloseOverlay,
            false,
        );
    }
    app.layout.overlay = rect;
}

fn draw_gists_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 34 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下 Gist 工作台喵~",
        );
        return;
    }
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let title = format!("{} Gist 工作台喵~  {} 个", icons::CODE, app.gists.len());
    let title_width = inner.width.saturating_sub(back_width + 2 + 26);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );
    let refresh = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::RefreshGists,
        false,
    );
    let new_label = icons::label(icons::COMMENT, "新建喵~");
    let new_width = format::text_width(&new_label) as u16 + 4;
    let new_x = refresh_x.saturating_sub(new_width + 1);
    if new_x > inner.x + back_width + 12 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(new_x, inner.y, new_width, 1),
            &new_label,
            Action::StartNewGist,
            true,
        );
    }
    frame.render_widget(
        Paragraph::new("自己的代码片段喵~ n 新建 · Tab 换文件 · D 删除 · y 复制地址喵~")
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let content = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(3),
    );
    if content.height < 3 {
        return;
    }
    let detail_width = if content.width >= 96 {
        content.width * 3 / 5
    } else {
        0
    };
    let columns =
        Layout::horizontal([Constraint::Min(30), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    draw_gist_list(frame, app, theme, columns[0], hits);
    if detail_width > 0 {
        app.layout.detail = columns[1];
        draw_gist_detail(frame, app, theme, columns[1], hits);
    }
}

fn draw_gist_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Paragraph::new(icons::label(icons::CODE, "片段列表喵~")).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1),
    );
    fill(
        frame,
        Rect::new(area.x, area.y + 1, area.width, 1),
        theme.color("surface0"),
    );
    let body = Rect::new(
        area.x + 1,
        area.y + 2,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    if app.gists.is_empty() {
        let (title, detail) = if app.gists_loading {
            ("人家正在搬 Gist 喵~...", "第一次同步要等一小会儿喵~")
        } else if let Some(error) = app.gist_error.as_deref() {
            ("Gist 没取到喵~", error)
        } else {
            ("还没有 Gist 喵~", "按 n 建一个小片段嘛喵~")
        };
        draw_center_message(frame, theme, body, title, detail);
        return;
    }
    let rows = (body.height / 2).max(1) as usize;
    let selected = app.gist_selected.min(app.gists.len() - 1);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(app.gists.len());
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16 * 2;
        if y + 1 >= body.y + body.height {
            break;
        }
        let gist = &app.gists[index];
        let rect = Rect::new(body.x, y, body.width, 2);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
        }
        let icon = if gist.public {
            icons::GLOBE
        } else {
            icons::LOCK
        };
        let title = Line::from(vec![
            Span::styled(
                format!("{icon} "),
                Style::default().fg(theme.color(if gist.public { "green" } else { "peach" })),
            ),
            Span::styled(
                format::truncate(
                    &format::clean_text(gist.description_text()),
                    body.width.saturating_sub(3) as usize,
                ),
                Style::default().fg(theme.color("text")),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(title),
            Rect::new(body.x + 1, y, body.width.saturating_sub(1), 1),
        );
        let files = gist.file_names();
        let meta = format!(
            "   {} · {} 个文件 · {}{}",
            gist.visibility(),
            files.len(),
            format::relative_time(&gist.updated_at),
            gist.primary_file()
                .map(|file| format!(" · {}", format::truncate(&file.filename, 24)))
                .unwrap_or_default()
        );
        frame.render_widget(
            Paragraph::new(format::truncate(&meta, body.width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(body.x + 1, y + 1, body.width.saturating_sub(1), 1),
        );
        register(hits, rect, Action::SelectGist(index));
    }
}

fn draw_gist_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.width < 12 || inner.height < 4 {
        return;
    }
    let Some(gist) = app.gist_detail.clone().or_else(|| app.selected_gist()) else {
        draw_center_message(
            frame,
            theme,
            area,
            "挑一个 Gist 看看喵~",
            "右边会显示文件内容喵~",
        );
        return;
    };
    if app.gist_detail_loading.is_some() {
        frame.render_widget(
            Paragraph::new(format!("{} 人家正在读文件内容喵~...", app.spinner()))
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );
    } else {
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format::clean_text(gist.description_text()),
                inner.width.saturating_sub(22) as usize,
            ))
            .style(
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(inner.x, inner.y, inner.width.saturating_sub(22), 1),
        );
    }
    let open = icons::label(icons::EXTERNAL, "打开喵~");
    let open_width = format::text_width(&open) as u16 + 4;
    let open_x = inner.x + inner.width.saturating_sub(open_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(open_x, inner.y, open_width, 1),
        &open,
        Action::OpenExternal(gist.html_url.clone()),
        false,
    );
    let copy = icons::label(icons::COPY, "复制喵~");
    let copy_width = format::text_width(&copy) as u16 + 4;
    let copy_x = open_x.saturating_sub(copy_width + 1);
    if copy_x > inner.x + 12 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(copy_x, inner.y, copy_width, 1),
            &copy,
            Action::CopyGistUrl,
            false,
        );
    }
    if copy_x > inner.x + 20 {
        let delete = icons::label(icons::TRASH, "删除喵~");
        let delete_width = format::text_width(&delete) as u16 + 4;
        let delete_x = copy_x.saturating_sub(delete_width + 1);
        if delete_x > inner.x + 12 {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(delete_x, inner.y, delete_width, 1),
                &delete,
                Action::DeleteGist,
                false,
            );
        }
    }
    let files = app.gist_file_names();
    let mut x = inner.x;
    for (index, name) in files.iter().enumerate() {
        let label = format!("{} {}", icons::FILE, format::truncate(name, 20));
        let width = format::text_width(&label) as u16 + 3;
        if x + width > inner.x + inner.width {
            break;
        }
        let rect = Rect::new(x, inner.y + 1, width, 1);
        let active = index == app.gist_file_selected;
        fill(
            frame,
            rect,
            if active {
                theme.color("surface1")
            } else {
                theme.color("base")
            },
        );
        frame.render_widget(
            Paragraph::new(format!(" {label}")).style(if active {
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.color("subtext0"))
            }),
            rect,
        );
        register(hits, rect, Action::SelectGistFile(index));
        x += width + 1;
    }
    let meta = format!(
        "{} · {} · {} 个文件 · {}",
        gist.visibility(),
        gist.owner
            .as_ref()
            .map(|owner| owner.login.as_str())
            .filter(|login| !login.is_empty())
            .unwrap_or("自己"),
        files.len(),
        format::relative_time(&gist.updated_at)
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let body = Rect::new(
        inner.x,
        inner.y + 3,
        inner.width,
        inner.height.saturating_sub(3),
    );
    if body.height < 2 {
        return;
    }
    let Some(file) = app.current_gist_file() else {
        draw_center_message(
            frame,
            theme,
            body,
            "这个 Gist 没有文件喵~",
            "等详情加载完再看看嘛喵~",
        );
        return;
    };
    let is_markdown = file.filename.to_ascii_lowercase().ends_with(".md")
        || file.filename.to_ascii_lowercase().ends_with(".markdown");
    let lines: Vec<Line> = if is_markdown {
        markdown_lines(
            file.content.as_deref().unwrap_or(""),
            body.width as usize,
            theme,
        )
    } else {
        let width = body.width.saturating_sub(6).max(8) as usize;
        let lang = file
            .filename
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        file.content
            .as_deref()
            .unwrap_or("（内容被 GitHub 截断了，按 o 去网页看喵~）")
            .lines()
            .enumerate()
            .map(|(index, line)| {
                let mut spans = vec![Span::styled(
                    format!("{:>4} ", index + 1),
                    Style::default().fg(theme.color("overlay0")),
                )];
                for (text, style) in code_segments(line, &lang, theme) {
                    spans.push(Span::styled(format::truncate(&text, width), style));
                }
                Line::from(spans)
            })
            .collect()
    };
    app.gist_scroll_max = lines.len().saturating_sub(body.height as usize) as u16;
    app.gist_scroll = app.gist_scroll.min(app.gist_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.gist_scroll, 0)),
        body,
    );
    if file.truncated {
        frame.render_widget(
            Paragraph::new("内容被截断了，按 o 去网页看完整版喵~")
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(
                body.x,
                body.y + body.height.saturating_sub(1),
                body.width,
                1,
            ),
        );
    }
}

fn draw_compare_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 40 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下分支对比喵~",
        );
        return;
    }
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let repo = app
        .compare_repo
        .as_ref()
        .map(Repo::display_full_name)
        .unwrap_or_else(|| "还没有选仓库".to_string());
    let title = format!("{} 分支对比喵~  {repo}", icons::BRANCH);
    frame.render_widget(
        Paragraph::new(format::truncate(
            &title,
            inner.width.saturating_sub(back_width + 30) as usize,
        ))
        .style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(
            inner.x + back_width + 2,
            inner.y,
            inner.width.saturating_sub(back_width + 2),
            1,
        ),
    );
    let refresh = icons::label(icons::REFRESH, "对比喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::RefreshCompare,
        false,
    );
    let pr = icons::label(icons::PULL, "建 PR 喵~");
    let pr_width = format::text_width(&pr) as u16 + 4;
    let pr_x = refresh_x.saturating_sub(pr_width + 1);
    if pr_x > inner.x + back_width + 14 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(pr_x, inner.y, pr_width, 1),
            &pr,
            Action::StartNewPull,
            true,
        );
    }
    let chip_y = inner.y + 2;
    draw_compare_side_chip(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, chip_y, 28.min(inner.width), 1),
        CompareSide::Base,
        &app.compare_base,
    );
    let head_x = inner.x + 30;
    if head_x + 20 < inner.x + inner.width {
        draw_compare_side_chip(
            frame,
            app,
            theme,
            hits,
            Rect::new(head_x, chip_y, 28.min(inner.width.saturating_sub(30)), 1),
            CompareSide::Head,
            &app.compare_head,
        );
    }
    let view_label = format!(
        "{} {}喵~",
        icons::CODE,
        match app.compare_view {
            CompareView::Commits => "看文件",
            CompareView::Files => "看提交",
        }
    );
    let view_width = format::text_width(&view_label) as u16 + 4;
    let view_x = inner.x + inner.width.saturating_sub(view_width);
    if view_x > inner.x + 34 {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(view_x, inner.y + 2, view_width, 1),
            &view_label,
            Action::ToggleCompareView,
            false,
        );
    }
    let summary = if let Some(result) = app.compare_result.as_ref() {
        format!(
            "领先 {} · 落后 {} · {} 个提交 · {} 个文件 · {} 喵~",
            result.ahead_by,
            result.behind_by,
            result.total_commits,
            result.files.len(),
            if result.status == "identical" {
                "两个分支一样"
            } else {
                "有差异"
            }
        )
    } else if app.compare_loading {
        format!("{} 人家正在比较喵~...", app.spinner())
    } else {
        "按 Enter 或 r 开始对比喵~".to_string()
    };
    frame.render_widget(
        Paragraph::new(format::truncate(&summary, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    if let Some(url) = app.pull_created.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(
                &format!("{} 刚建好的 PR：{url}", icons::CHECK),
                inner.width as usize,
            ))
            .style(Style::default().fg(theme.color("green"))),
            Rect::new(inner.x, inner.y + 3, inner.width, 1),
        );
    }
    if let Some(error) = app.compare_error.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, inner.y + 3, inner.width, 1),
        );
    }
    let content_y = inner.y + 4;
    let content = Rect::new(
        inner.x,
        content_y,
        inner.width,
        inner.height.saturating_sub(content_y - inner.y),
    );
    if content.height < 4 {
        return;
    }
    let Some(result) = app.compare_result.clone() else {
        draw_center_message(
            frame,
            theme,
            content,
            "还没有对比结果喵~",
            "按 b 选 base / head，再按 Enter 对比喵~",
        );
        return;
    };
    let detail_width = if content.width >= 90 {
        content.width / 2
    } else {
        0
    };
    let columns =
        Layout::horizontal([Constraint::Min(30), Constraint::Length(detail_width)]).split(content);
    app.layout.list = columns[0];
    if detail_width > 0 {
        app.layout.detail = columns[1];
    }
    draw_compare_list(frame, app, theme, columns[0], hits, &result);
    if detail_width > 0 {
        draw_compare_detail(frame, app, theme, columns[1], &result);
    }
}

fn draw_compare_side_chip(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    hits: &mut Vec<HitBox>,
    area: Rect,
    side: CompareSide,
    branch: &str,
) {
    if area.width < 8 {
        return;
    }
    let active = app.compare_focus == side;
    let label = format!(
        "{} {}: {}",
        if active { icons::CHEVRON_RIGHT } else { " " },
        match side {
            CompareSide::Base => "base",
            CompareSide::Head => "head",
        },
        if branch.is_empty() {
            "选分支"
        } else {
            branch
        }
    );
    fill(
        frame,
        area,
        if active {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&label, area.width as usize)).style(if active {
            Style::default()
                .fg(theme.color("blue"))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.color("subtext0"))
        }),
        area,
    );
    register(hits, area, Action::PickCompareBranch(side));
}

fn draw_compare_list(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
    result: &crate::model::CompareResult,
) {
    if area.width < 8 || area.height < 3 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    let (title, count) = match app.compare_view {
        CompareView::Commits => (icons::label(icons::COMMIT, "提交喵~"), result.commits.len()),
        CompareView::Files => (icons::label(icons::FILE, "文件喵~"), result.files.len()),
    };
    frame.render_widget(
        Paragraph::new(title).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(12), 1),
    );
    frame.render_widget(
        Paragraph::new(format!("{count} 条 · v 切换喵~"))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1),
    );
    fill(
        frame,
        Rect::new(area.x, area.y + 1, area.width, 1),
        theme.color("surface0"),
    );
    let body = Rect::new(
        area.x + 1,
        area.y + 2,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    let count = match app.compare_view {
        CompareView::Commits => result.commits.len(),
        CompareView::Files => result.files.len(),
    };
    if count == 0 {
        draw_center_message(
            frame,
            theme,
            body,
            "这里没有东西喵~",
            "换一对分支，或者按 v 看看另一边喵~",
        );
        return;
    }
    let rows = body.height.max(1) as usize;
    let selected = app.compare_selected.min(count - 1);
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(count);
    for (offset, index) in (start..end).enumerate() {
        let y = body.y + offset as u16;
        let rect = Rect::new(body.x, y, body.width, 1);
        if index == selected {
            fill(frame, rect, theme.color("surface0"));
        }
        match app.compare_view {
            CompareView::Commits => {
                let commit = &result.commits[index];
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            format!("{} ", icons::COMMIT),
                            Style::default().fg(theme.color("blue")),
                        ),
                        Span::styled(
                            format!("{} ", commit.short_sha()),
                            Style::default().fg(theme.color("mauve")),
                        ),
                        Span::styled(
                            format::truncate(
                                &format::clean_text(commit.summary()),
                                body.width.saturating_sub(12) as usize,
                            ),
                            Style::default().fg(theme.color("text")),
                        ),
                    ])),
                    rect,
                );
            }
            CompareView::Files => {
                let file = &result.files[index];
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            format!("{} ", icons::FILE),
                            Style::default().fg(theme.color("blue")),
                        ),
                        Span::styled(
                            format::truncate(
                                &file.filename,
                                body.width.saturating_sub(16) as usize,
                            ),
                            Style::default().fg(theme.color("text")),
                        ),
                        Span::styled(
                            format!(" +{} ", file.additions),
                            Style::default().fg(theme.color("green")),
                        ),
                        Span::styled(
                            format!("-{}", file.deletions),
                            Style::default().fg(theme.color("red")),
                        ),
                    ])),
                    rect,
                );
            }
        }
        register(hits, rect, Action::SelectCompareRow(index));
    }
}

fn draw_compare_detail(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    result: &crate::model::CompareResult,
) {
    fill(frame, area, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.color("surface0"))),
        area,
    );
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 2 || inner.width < 8 {
        return;
    }
    let mut lines: Vec<Line> = Vec::new();
    match app.compare_view {
        CompareView::Commits => {
            let Some(commit) = result.commits.get(app.compare_selected) else {
                return;
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "{} {} · {}",
                    icons::COMMIT,
                    commit.short_sha(),
                    commit.author_name()
                ),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                format::relative_time(commit.date()),
                Style::default().fg(theme.color("overlay0")),
            )));
            lines.push(Line::from(""));
            for line in commit.commit.message.lines() {
                for wrapped in
                    format::wrap_text(&format::clean_text(line), inner.width as usize, 20)
                {
                    lines.push(Line::from(Span::styled(
                        wrapped,
                        Style::default().fg(theme.color("text")),
                    )));
                }
            }
        }
        CompareView::Files => {
            let Some(file) = result.files.get(app.compare_selected) else {
                return;
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "{} {} · +{} -{}",
                    icons::FILE,
                    format::truncate(&file.filename, inner.width.saturating_sub(16) as usize),
                    file.additions,
                    file.deletions
                ),
                Style::default()
                    .fg(theme.color("blue"))
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                format!("状态：{}喵~", file.status),
                Style::default().fg(theme.color("overlay0")),
            )));
            lines.push(Line::from(""));
            match file.patch.as_deref().filter(|patch| !patch.is_empty()) {
                Some(patch) => {
                    for line in patch.lines() {
                        let color = if line.starts_with("+++") || line.starts_with("---") {
                            theme.color("overlay0")
                        } else if line.starts_with('+') {
                            theme.color("green")
                        } else if line.starts_with('-') {
                            theme.color("red")
                        } else if line.starts_with("@@") {
                            theme.color("blue")
                        } else {
                            theme.color("subtext0")
                        };
                        lines.push(Line::from(Span::styled(
                            format::truncate(line, inner.width as usize),
                            Style::default().fg(color),
                        )));
                    }
                }
                None => lines.push(Line::from(Span::styled(
                    "这个文件没有可显示的 diff 喵~",
                    Style::default().fg(theme.color("overlay0")),
                ))),
            }
        }
    }
    app.compare_scroll_max = lines.len().saturating_sub(inner.height as usize) as u16;
    app.compare_scroll = app.compare_scroll.min(app.compare_scroll_max);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).scroll((app.compare_scroll, 0)),
        inner,
    );
}

/// 文件预览缓存：内容、宽度、换行和主题都没变就不重新解析喵~
fn ensure_file_render_cache(
    app: &mut App,
    theme: &Theme,
    width: usize,
    markdown: bool,
) {
    let Some(file) = app.file_view.as_ref() else {
        return;
    };
    let content_len = file.content.len();
    let fresh = app.file_render_cache.as_ref().is_some_and(|cache| {
        cache.path == file.path
            && cache.sha == file.sha
            && cache.content_len == content_len
            && cache.wrap == app.file_wrap
            && cache.width == width
            && cache.markdown == markdown
            && cache.flavor == theme.flavor
    });
    if fresh {
        return;
    }
    // 只有真的需要重算时才把文件内容搬出来，平时一帧都不复制喵~
    let path = file.path.clone();
    let sha = file.sha.clone();
    let name = file.name.clone();
    let line_count = file.line_count();
    let content = file.content.clone();
    let mut widest = 0usize;
    let lines: Vec<Line<'static>> = if markdown {
        markdown_lines(&content, width.max(20), theme)
    } else {
        let number_width = line_count.to_string().len().max(3);
        let lang = name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut lines = Vec::new();
        for (index, source) in content.lines().enumerate() {
            let prefix = format!("{:>width$} ", index + 1, width = number_width);
            widest = widest.max(format::text_width(source));
            if app.file_wrap {
                let segments = code_segments(source, &lang, theme);
                let wrapped = prefixed_lines(
                    &[Span::styled(
                        prefix,
                        Style::default().fg(theme.color("overlay0")),
                    )],
                    &segments,
                    width,
                    usize::MAX,
                );
                lines.extend(wrapped);
            } else {
                let mut spans = vec![Span::styled(
                    prefix,
                    Style::default().fg(theme.color("overlay0")),
                )];
                for (text, style) in code_segments(source, &lang, theme) {
                    spans.push(Span::styled(text, style));
                }
                lines.push(Line::from(spans));
            }
        }
        if content.is_empty() {
            lines.push(Line::from(Span::styled(
                "（空文件喵~）",
                Style::default().fg(theme.color("overlay0")),
            )));
        }
        lines
    };
    app.file_render_cache = Some(crate::app::FileRenderCache {
        path,
        sha,
        content_len,
        line_count,
        wrap: app.file_wrap,
        width,
        markdown,
        flavor: theme.flavor.clone(),
        lines,
        widest,
        search: String::new(),
        search_matches: Vec::new(),
        highlighted: Vec::new(),
    });
}

fn draw_file_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 8 || inner.width < 30 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下文件预览喵~",
        );
        return;
    }
    let markdown = app.file_markdown && app.file_path_is_markdown();
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let title = format!(
        "{} {}{}喵~",
        file_icon(&app.file_path),
        format::truncate(
            &app.file_path,
            inner.width.saturating_sub(back_width + 30) as usize
        ),
        if markdown { " · 渲染" } else { "" }
    );
    frame.render_widget(
        Paragraph::new(title).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(
            inner.x + back_width + 2,
            inner.y,
            inner.width.saturating_sub(back_width + 2),
            1,
        ),
    );
    let refresh = icons::label(icons::REFRESH, "重读喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::Refresh,
        false,
    );
    let browser = icons::label(icons::EXTERNAL, "浏览器喵~");
    let browser_width = format::text_width(&browser) as u16 + 4;
    let browser_x = refresh_x.saturating_sub(browser_width + 1);
    if browser_x > inner.x + back_width + 20
        && let Some(url) = app
            .file_view
            .as_ref()
            .map(|file| file.html_url.clone())
            .filter(|url| !url.is_empty())
    {
        draw_button(
            frame,
            app,
            theme,
            hits,
            Rect::new(browser_x, inner.y, browser_width, 1),
            &browser,
            Action::OpenExternal(url),
            false,
        );
    }
    let meta = format!(
        "{} 分支 · {} · {} 行{}",
        icons::BRANCH,
        app.file_branch,
        app.file_view
            .as_ref()
            .map(|file| file.line_count())
            .unwrap_or(0),
        app.file_view
            .as_ref()
            .map(|file| format!(" · {}", format::format_size(file.size)))
            .unwrap_or_default()
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&meta, inner.width as usize))
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let tools_y = inner.y + 2;
    let mut chips = vec![(
        if markdown {
            "渲染：开喵~"
        } else {
            "渲染：关喵~"
        },
        Action::ToggleFileMarkdown,
        markdown,
    )];
    if markdown {
        chips.push(("搜正文喵~", Action::FocusFileMdSearch, false));
        if !app.file_md_search.value.trim().is_empty() {
            chips.push(("上一处喵~", Action::FileMdPrevMatch, false));
            chips.push(("下一处喵~", Action::FileMdNextMatch, false));
        }
    } else {
        chips.push((
            if app.file_wrap {
                "换行：开喵~"
            } else {
                "换行：关喵~"
            },
            Action::ToggleFileWrap,
            app.file_wrap,
        ));
    }
    chips.push(("复制路径喵~", Action::CopyFilePath, false));
    chips.push(("下载喵~", Action::DownloadFile, false));
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, tools_y, inner.width, 1),
        &icons::label(icons::CODE, "工具喵~"),
        &chips,
    );
    let body = Rect::new(
        inner.x,
        inner.y + 4,
        inner.width,
        inner.height.saturating_sub(4),
    );
    if body.height < 2 {
        return;
    }
    if app.file_loading.is_some() {
        frame.render_widget(
            Paragraph::new(format!("{} 人家正在读文件喵~...", app.spinner()))
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    if app.file_view.is_none() {
        draw_center_message(
            frame,
            theme,
            body,
            "文件还没读出来喵~",
            app.file_error
                .as_deref()
                .unwrap_or("按 r 再读一次，或者按 o 去浏览器喵~"),
        );
        return;
    }
    if markdown {
        draw_markdown_file_view(frame, app, theme, body, hits);
        return;
    }

    // 源码模式：缓存住高亮结果，只把当前可见的几行拿出来画喵~
    ensure_file_render_cache(app, theme, body.width as usize, false);
    let line_count = app
        .file_render_cache
        .as_ref()
        .map(|cache| cache.line_count)
        .unwrap_or(0);
    let number_width = line_count.to_string().len().max(3) as u16;
    let code_width = body.width.saturating_sub(number_width + 2).max(8) as usize;
    let (total, widest) = app
        .file_render_cache
        .as_ref()
        .map(|cache| (cache.lines.len(), cache.widest))
        .unwrap_or((0, 0));
    app.file_scroll_max = total.saturating_sub(body.height as usize) as u16;
    app.file_scroll = app.file_scroll.min(app.file_scroll_max);
    app.file_h_max = widest.saturating_sub(code_width).min(u16::MAX as usize) as u16;
    app.file_h_scroll = app.file_h_scroll.min(app.file_h_max);
    let start = app.file_scroll as usize;
    let visible: Vec<Line<'static>> = app
        .file_render_cache
        .as_ref()
        .map(|cache| {
            cache
                .lines
                .iter()
                .skip(start)
                .take(body.height as usize)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    frame.render_widget(Paragraph::new(Text::from(visible)), body);
    if !app.file_wrap && app.file_h_max > 0 {
        frame.render_widget(
            Paragraph::new(format!(
                "h/l 横向滚动 · {}%",
                (app.file_h_scroll as u32 * 100) / (app.file_h_max as u32).max(1)
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(
                body.x,
                body.y + body.height.saturating_sub(1),
                body.width,
                1,
            ),
        );
    }
}

/// Markdown 阅读模式：搜索行 + 圆角阅读卡片，正文命中词会亮起来喵~
/// markdown 搜索高亮也只算一次，换关键词才重来喵~
fn update_markdown_search_cache(cache: &mut crate::app::FileRenderCache, query: &str, theme: &Theme) {
    if cache.search == query {
        return;
    }
    cache.search = query.to_string();
    cache.search_matches.clear();
    cache.highlighted.clear();
    if query.is_empty() {
        return;
    }
    let needle = query.to_lowercase();
    cache.search_matches = cache
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
                .to_lowercase()
                .contains(&needle)
        })
        .map(|(index, _)| index as u16)
        .collect();
    cache.highlighted = cache
        .lines
        .iter()
        .cloned()
        .map(|line| highlight_search_line(line, query, theme))
        .collect();
}

fn draw_markdown_file_view(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    body: Rect,
    hits: &mut Vec<HitBox>,
) {
    let query = app.file_md_search.value.trim().to_string();
    let label = if query.is_empty() {
        String::new()
    } else if app.file_md_matches.is_empty() {
        "没有匹配喵~".to_string()
    } else {
        format!(
            "第 {}/{} 处 · n/N 跳喵~",
            app.file_md_match_index + 1,
            app.file_md_matches.len()
        )
    };
    let label_width = format::text_width(&label) as u16;
    let search_width = body.width.saturating_sub(label_width + if label.is_empty() { 0 } else { 2 });
    draw_filter_line(
        frame,
        theme,
        Rect::new(body.x, body.y, search_width, 1),
        hits,
        &app.file_md_search,
        app.file_md_search_focus,
        app.hover.as_ref() == Some(&Action::FocusFileMdSearch),
        Action::FocusFileMdSearch,
        "按 / 搜正文喵~",
    );
    if !label.is_empty() {
        frame.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Right)
                .style(Style::default().fg(if app.file_md_matches.is_empty() {
                    theme.color("peach")
                } else {
                    theme.color("yellow")
                })),
            Rect::new(body.x, body.y, body.width, 1),
        );
    }
    let card = Rect::new(
        body.x,
        body.y + 2,
        body.width,
        body.height.saturating_sub(2),
    );
    if card.height < 4 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(if app.file_md_search_focus {
            theme.color("mauve")
        } else {
            theme.color("surface1")
        }))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::BOOK),
                Style::default().fg(theme.color("mauve")),
            ),
            Span::styled(
                "Markdown 阅读喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), card);
    let inner = block.inner(card);
    let text_rect = Rect::new(
        inner.x + 2,
        inner.y,
        inner.width.saturating_sub(4),
        inner.height.saturating_sub(1),
    );
    if text_rect.width < 10 || text_rect.height == 0 {
        return;
    }
    app.file_md_width = text_rect.width as usize;
    app.file_md_viewport = text_rect.height as usize;

    ensure_file_render_cache(app, theme, text_rect.width as usize, true);
    let matches = app
        .file_render_cache
        .as_mut()
        .map(|cache| {
            update_markdown_search_cache(cache, &query, theme);
            cache.search_matches.clone()
        })
        .unwrap_or_default();
    app.file_md_matches = matches;
    if app.file_md_match_index >= app.file_md_matches.len() {
        app.file_md_match_index = 0;
    }
    let total = app
        .file_render_cache
        .as_ref()
        .map(|cache| cache.lines.len())
        .unwrap_or(0);
    app.file_scroll_max = total.saturating_sub(text_rect.height as usize) as u16;
    app.file_scroll = app.file_scroll.min(app.file_scroll_max);
    let start = app.file_scroll as usize;
    let visible: Vec<Line<'static>> = app
        .file_render_cache
        .as_ref()
        .map(|cache| {
            let source = if query.is_empty() {
                &cache.lines
            } else {
                &cache.highlighted
            };
            source
                .iter()
                .skip(start)
                .take(text_rect.height as usize)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    frame.render_widget(Paragraph::new(Text::from(visible)), text_rect);
    // 底部小抄：搜索和渲染快捷键都写在这里喵~
    if inner.height > 1 {
        frame.render_widget(
            Paragraph::new(format::truncate(
                "j/k 滚动 · g/G 首尾 · n/N 匹配 · / 搜索 · m 源码喵~",
                inner.width as usize,
            ))
            .alignment(Alignment::Right)
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(
                inner.x,
                inner.y + inner.height - 1,
                inner.width,
                1,
            ),
        );
    }
}

/// 在渲染好的行里把搜索词染成亮黄色，看得清清楚楚喵~
fn highlight_search_line(line: Line<'static>, query: &str, theme: &Theme) -> Line<'static> {
    let needle = query.trim();
    if needle.is_empty() {
        return line;
    }
    let line_style = line.style;
    let mut spans: Vec<Span<'static>> = Vec::new();
    for span in line.spans {
        let text = span.content.into_owned();
        let base = span.style;
        let mut rest = text.as_str();
        loop {
            let Some(offset) = find_text_ci(rest, needle) else {
                if !rest.is_empty() {
                    spans.push(Span::styled(rest.to_string(), base));
                }
                break;
            };
            let end = offset + needle.len();
            if offset > 0 {
                spans.push(Span::styled(rest[..offset].to_string(), base));
            }
            if let Some(chunk) = rest.get(offset..end) {
                spans.push(Span::styled(
                    chunk.to_string(),
                    Style::default()
                        .fg(theme.on_accent())
                        .bg(theme.color("yellow"))
                        .add_modifier(Modifier::BOLD),
                ));
                rest = &rest[end..];
            } else {
                spans.push(Span::styled(rest.to_string(), base));
                break;
            }
        }
    }
    Line::from(spans).style(line_style)
}

/// 大小写不敏感地找子串，返回字节位置；找不到就 None 喵~
fn find_text_ci(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let hay: Vec<(usize, char)> = haystack.char_indices().collect();
    let want: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    if want.is_empty() || want.len() > hay.len() {
        return None;
    }
    for start in 0..=hay.len() - want.len() {
        let matched = want.iter().enumerate().all(|(offset, want_ch)| {
            hay[start + offset]
                .1
                .to_lowercase()
                .eq(std::iter::once(*want_ch))
        });
        if matched {
            return Some(hay[start].0);
        }
    }
    None
}


fn draw_network_page(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    fill(frame, area, theme.color("base"));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    );
    if inner.height < 10 || inner.width < 34 {
        draw_center_message(
            frame,
            theme,
            inner,
            "这里有点挤喵~",
            "把终端拉大一点，人家才摆得下社交网络喵~",
        );
        return;
    }

    // 顶栏：返回、标题、关注开关、刷新喵~
    let back = icons::label(icons::BACK, "返回喵~");
    let back_width = format::text_width(&back) as u16 + 2;
    let back_rect = Rect::new(inner.x, inner.y, back_width, 1);
    frame.render_widget(
        Paragraph::new(back).style(Style::default().fg(
            if app.hover.as_ref() == Some(&Action::Back) {
                theme.color("blue")
            } else {
                theme.color("subtext0")
            },
        )),
        back_rect,
    );
    register(hits, back_rect, Action::Back);
    let refresh = icons::label(icons::REFRESH, "刷新喵~");
    let refresh_width = format::text_width(&refresh) as u16 + 4;
    let refresh_x = inner.x + inner.width.saturating_sub(refresh_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(refresh_x, inner.y, refresh_width, 1),
        &refresh,
        Action::Refresh,
        false,
    );
    let mut right = refresh_x.saturating_sub(1);
    if app.network_tab != NetworkTab::Orgs {
        let follow_label = match app.network_following {
            Some(true) => icons::label(icons::X_CIRCLE, "取关喵~"),
            Some(false) => icons::label(icons::USER, "关注喵~"),
            None => icons::label(icons::USER, "关注喵~"),
        };
        let follow_width = format::text_width(&follow_label) as u16 + 4;
        if right > inner.x + back_width + follow_width + 16 {
            right = right.saturating_sub(follow_width);
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(right, inner.y, follow_width, 1),
                &follow_label,
                Action::ToggleFollow,
                false,
            );
        }
    }
    let login = app.network_login.as_deref().unwrap_or("?");
    let title = format!("{} @{login} 的社交圈喵~", icons::NETWORK);
    let title_width = right.saturating_sub(inner.x + back_width + 3);
    frame.render_widget(
        Paragraph::new(format::truncate(&title, title_width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x + back_width + 2, inner.y, title_width, 1),
    );

    // 圈子小卡：当前页、名单规模和一排标签页喵~
    let header = Rect::new(inner.x, inner.y + 1, inner.width, 4);
    fill(frame, header, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme.color("surface1"))),
        header,
    );
    let hx = header.x + 2;
    let hw = header.width.saturating_sub(4);
    let count = app.network_row_count();
    let mut summary = format!(
        "{} {} {} 位",
        icons::NETWORK,
        app.network_tab.label(),
        count
    );
    if app.network_loading == Some(app.network_tab) {
        summary.push_str(&format!("  ·  {} 刷新中", app.spinner()));
    }
    if app.network_tab != NetworkTab::Orgs && !app.network_known_following.is_empty() {
        summary.push_str(&format!(
            "  ·  {} 位已在关注名单里",
            app.network_known_following.len()
        ));
    }
    let hint = "Enter 主页 · f 关注 · o 浏览器";
    let hint_width = format::text_width(hint) as u16;
    frame.render_widget(
        Paragraph::new(format::truncate(
            &summary,
            hw.saturating_sub(hint_width + 2) as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(hx, header.y + 1, hw.saturating_sub(hint_width + 1), 1),
    );
    if hw > hint_width + 10 {
        frame.render_widget(
            Paragraph::new(hint)
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(hx, header.y + 1, hw, 1),
        );
    }
    draw_sort_chips(
        frame,
        app,
        theme,
        hits,
        Rect::new(hx, header.y + 2, hw, 1),
        &icons::label(icons::NETWORK, "翻页喵~"),
        &[
            (
                NetworkTab::Followers.label(),
                Action::SetNetworkTab(NetworkTab::Followers),
                app.network_tab == NetworkTab::Followers,
            ),
            (
                NetworkTab::Following.label(),
                Action::SetNetworkTab(NetworkTab::Following),
                app.network_tab == NetworkTab::Following,
            ),
            (
                NetworkTab::Orgs.label(),
                Action::SetNetworkTab(NetworkTab::Orgs),
                app.network_tab == NetworkTab::Orgs,
            ),
        ],
    );

    let body_top = header.y + header.height + 1;
    let body = Rect::new(
        inner.x,
        body_top,
        inner.width,
        (inner.y + inner.height).saturating_sub(body_top),
    );
    if body.height < 4 {
        return;
    }
    if count == 0 {
        if app.network_loading == Some(app.network_tab) {
            draw_center_message(
                frame,
                theme,
                body,
                &format!("人家正在翻 {} 喵~...", app.network_tab.label()),
                "网络慢一点就再等一会儿哦喵~",
            );
        } else {
            draw_center_message(
                frame,
                theme,
                body,
                "这个圈子空空的喵~",
                "按 r 刷新，或者按 Tab 看看别的页喵~",
            );
        }
        return;
    }

    // 宽屏的时候右边再放一张小档案卡，选中谁就看谁喵~
    let detail_width = if body.width >= 92 {
        (body.width * 44 / 100).max(34)
    } else {
        0
    };
    let list_width = body.width.saturating_sub(detail_width + u16::from(detail_width > 0) * 2);
    let list = Rect::new(body.x, body.y, list_width, body.height);
    app.layout.list = list;
    let selected = app.network_selected.min(count - 1);
    let rows = (list.height / 3).max(1) as usize;
    let start = selected.saturating_sub(rows - 1);
    let end = (start + rows).min(count);
    let hovered = app.hover.clone();
    for (offset, index) in (start..end).enumerate() {
        let card = Rect::new(
            list.x,
            list.y + offset as u16 * 3,
            list.width.saturating_sub(1),
            2,
        );
        if card.y + card.height > list.y + list.height {
            break;
        }
        let action = Action::SelectNetwork(index);
        let is_selected = index == selected;
        let is_hovered = hovered.as_ref() == Some(&action);
        fill(
            frame,
            card,
            if is_selected {
                theme.color("surface1")
            } else if is_hovered {
                theme.color("surface0")
            } else {
                theme.color("mantle")
            },
        );
        let accent = match app.network_tab {
            NetworkTab::Orgs => theme.color("mauve"),
            _ => theme.color("blue"),
        };
        fill(
            frame,
            Rect::new(card.x, card.y, 1, 2),
            if is_selected || is_hovered {
                accent
            } else {
                theme.color("surface2")
            },
        );
        match app.network_tab {
            NetworkTab::Orgs => {
                let org = &app.network_orgs[index];
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled(
                            format!("{} ", icons::NETWORK),
                            Style::default().fg(theme.color("mauve")),
                        ),
                        Span::styled(
                            format!("@{}", format::clean_text(&org.login)),
                            Style::default()
                                .fg(theme.color("text"))
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled("  组织喵~", Style::default().fg(theme.color("overlay0"))),
                    ])),
                    Rect::new(card.x + 2, card.y, card.width.saturating_sub(2), 1),
                );
                frame.render_widget(
                    Paragraph::new(format::truncate(
                        &org.description
                            .as_deref()
                            .map(format::clean_text)
                            .filter(|text| !text.trim().is_empty())
                            .unwrap_or_else(|| "（没有写简介喵~）".to_string()),
                        card.width.saturating_sub(4) as usize,
                    ))
                    .style(Style::default().fg(theme.color("overlay0"))),
                    Rect::new(card.x + 2, card.y + 1, card.width.saturating_sub(2), 1),
                );
            }
            _ => {
                let user = &app.network_users[index];
                let known = app.network_details.contains(&user.login);
                let following = app.network_known_following.contains(&user.login);
                let is_me = app.login.as_deref() == Some(user.login.as_str());
                let mut title = vec![
                    Span::styled(
                        format!("{} ", icons::USER),
                        Style::default().fg(theme.color("blue")),
                    ),
                    Span::styled(
                        format!("@{}", format::clean_text(&user.login)),
                        Style::default()
                            .fg(theme.color("text"))
                            .add_modifier(Modifier::BOLD),
                    ),
                ];
                let display_name = user.display_name();
                if display_name != user.login {
                    title.push(Span::styled(
                        format!("  {}", format::clean_text(display_name)),
                        Style::default().fg(theme.color("subtext0")),
                    ));
                }
                if is_me {
                    title.push(Span::styled(
                        "  · 自己喵~",
                        Style::default().fg(theme.color("peach")),
                    ));
                } else if following {
                    title.push(Span::styled(
                        "  · 已关注",
                        Style::default().fg(theme.color("green")),
                    ));
                }
                frame.render_widget(
                    Paragraph::new(Line::from(title)),
                    Rect::new(card.x + 2, card.y, card.width.saturating_sub(2), 1),
                );
                if known {
                    let meta = format!(
                        "{} 粉丝  ·  {} 关注  ·  {} 仓库",
                        format::human_count(user.followers),
                        format::human_count(user.following),
                        format::human_count(user.public_repos)
                    );
                    let meta_width = format::text_width(&meta) as u16;
                    let bio = user
                        .bio
                        .as_deref()
                        .map(format::clean_text)
                        .map(|bio| bio.trim().to_string())
                        .filter(|bio| !bio.is_empty())
                        .unwrap_or_else(|| "（没有写简介喵~）".to_string());
                    frame.render_widget(
                        Paragraph::new(format::truncate(
                            &bio,
                            card.width.saturating_sub(meta_width + 5) as usize,
                        ))
                        .style(Style::default().fg(theme.color("overlay0"))),
                        Rect::new(card.x + 2, card.y + 1, card.width.saturating_sub(2), 1),
                    );
                    frame.render_widget(
                        Paragraph::new(meta)
                            .alignment(Alignment::Right)
                            .style(Style::default().fg(theme.color("overlay0"))),
                        Rect::new(card.x, card.y + 1, card.width.saturating_sub(3), 1),
                    );
                } else {
                    // 组织号或别的解析不到的用户就轻轻跳过，不拖累整批资料喵~
                    frame.render_widget(
                        Paragraph::new(format!(
                            "{} 资料暂时拿不到喵~ 可能是个组织号，点 Enter 去主页看看嘛~",
                            icons::INFO
                        ))
                        .style(Style::default().fg(theme.color("peach"))),
                        Rect::new(card.x + 2, card.y + 1, card.width.saturating_sub(2), 1),
                    );
                }
            }
        }
        register(hits, card, action);
    }

    if detail_width > 0 {
        let detail = Rect::new(
            list.x + list.width + 2,
            body.y,
            detail_width,
            body.height,
        );
        draw_network_detail_panel(frame, app, theme, detail, selected, hits);
    }
}

/// 社交圈右侧的小档案卡：头像用图案代替，数字排排坐喵~
fn draw_network_detail_panel(
    frame: &mut Frame,
    app: &App,
    theme: &Theme,
    area: Rect,
    index: usize,
    hits: &mut Vec<HitBox>,
) {
    if area.width < 20 || area.height < 6 {
        return;
    }
    fill(frame, area, theme.color("mantle"));
    let is_org = app.network_tab == NetworkTab::Orgs;
    let accent = if is_org {
        theme.color("mauve")
    } else {
        theme.color("blue")
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(accent))
        .title(Line::from(vec![
            Span::styled(
                format!(" {} ", if is_org { icons::NETWORK } else { icons::USER }),
                Style::default().fg(accent),
            ),
            Span::styled(
                "小档案喵~",
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    frame.render_widget(block.clone(), area);
    let inner = block.inner(area);
    let x = inner.x + 1;
    let width = inner.width.saturating_sub(2);
    if width < 10 || inner.height < 3 {
        return;
    }
    let bottom = inner.y + inner.height;
    let button_row = bottom.saturating_sub(1);
    let mut y = inner.y;

    if is_org {
        let Some(org) = app.network_orgs.get(index) else {
            return;
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{} ", icons::NETWORK),
                    Style::default().fg(theme.color("mauve")),
                ),
                Span::styled(
                    format!("@{}", format::clean_text(&org.login)),
                    Style::default()
                        .fg(theme.color("text"))
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(x, y, width, 1),
        );
        y += 1;
        frame.render_widget(
            Paragraph::new(format::truncate(
                "组织账号 · 没有跟着关注按钮喵~",
                width as usize,
            ))
            .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(x, y, width, 1),
        );
        y += 1;
        let description = org
            .description
            .as_deref()
            .map(format::clean_text)
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "这个组织还没有写简介喵~".to_string());
        let lines = format::wrap_text(
            &description,
            width as usize,
            button_row.saturating_sub(y + 1).max(1) as usize,
        );
        for line in lines {
            if y >= button_row {
                break;
            }
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(x, y, width, 1),
            );
            y += 1;
        }
        if button_row > inner.y {
            let label = icons::label(icons::EXTERNAL, "GitHub 组织页喵~");
            let label_width = format::text_width(&label) as u16 + 4;
            if label_width <= width {
                let url = if org.html_url.trim().is_empty() {
                    format!("https://github.com/{}", org.login)
                } else {
                    org.html_url.clone()
                };
                draw_button(
                    frame,
                    app,
                    theme,
                    hits,
                    Rect::new(x, button_row, label_width, 1),
                    &label,
                    Action::OpenExternal(url),
                    true,
                );
            }
        }
        return;
    }

    let Some(user) = app.network_users.get(index) else {
        return;
    };
    let known = app.network_details.contains(&user.login);
    let following = app.network_known_following.contains(&user.login);
    let is_me = app.login.as_deref() == Some(user.login.as_str());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} ", icons::USER),
                Style::default().fg(theme.color("blue")),
            ),
            Span::styled(
                format!("@{}", format::clean_text(&user.login)),
                Style::default()
                    .fg(theme.color("text"))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(x, y, width, 1),
    );
    if is_me {
        frame.render_widget(
            Paragraph::new("自己喵~")
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("peach"))),
            Rect::new(x, y, width, 1),
        );
    } else if following {
        frame.render_widget(
            Paragraph::new("已关注")
                .alignment(Alignment::Right)
                .style(Style::default().fg(theme.color("green"))),
            Rect::new(x, y, width, 1),
        );
    }
    y += 1;
    let display_name = user.display_name();
    if display_name != user.login && y < button_row {
        frame.render_widget(
            Paragraph::new(format::truncate(display_name, width as usize))
                .style(Style::default().fg(theme.color("subtext1"))),
            Rect::new(x, y, width, 1),
        );
        y += 1;
    }
    if y < button_row {
        let stats = if known {
            format!(
                "{} {} 粉丝   {} {} 关注   {} {} 仓库",
                icons::USER,
                format::human_count(user.followers),
                icons::NETWORK,
                format::human_count(user.following),
                icons::REPO,
                format::human_count(user.public_repos)
            )
        } else {
            "资料还在路上喵~".to_string()
        };
        frame.render_widget(
            Paragraph::new(format::truncate(&stats, width as usize))
                .style(Style::default().fg(theme.color("overlay0"))),
            Rect::new(x, y, width, 1),
        );
        y += 1;
    }
    if y < button_row {
        let bio = user
            .bio
            .as_deref()
            .map(format::clean_text)
            .map(|bio| bio.trim().to_string())
            .filter(|bio| !bio.is_empty())
            .unwrap_or_else(|| {
                if known {
                    "这位用户还没有写简介喵~".to_string()
                } else {
                    "GitHub 暂时没给出资料，可能是个组织号，人家先跳过啦喵~".to_string()
                }
            });
        let lines = format::wrap_text(
            &bio,
            width as usize,
            button_row.saturating_sub(y).max(1) as usize,
        );
        for line in lines {
            if y >= button_row {
                break;
            }
            frame.render_widget(
                Paragraph::new(line).style(Style::default().fg(theme.color("subtext0"))),
                Rect::new(x, y, width, 1),
            );
            y += 1;
        }
    }
    if button_row > inner.y {
        let profile = icons::label(icons::USER, "主页喵~");
        let profile_width = format::text_width(&profile) as u16 + 4;
        let browser = icons::label(icons::EXTERNAL, "浏览器");
        let browser_width = format::text_width(&browser) as u16 + 4;
        if profile_width + browser_width + 1 <= width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(x, button_row, profile_width, 1),
                &profile,
                Action::OpenProfile(user.login.clone()),
                true,
            );
            let url = if user.html_url.trim().is_empty() {
                format!("https://github.com/{}", user.login)
            } else {
                user.html_url.clone()
            };
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(x + profile_width + 1, button_row, browser_width, 1),
                &browser,
                Action::OpenExternal(url),
                false,
            );
        } else if profile_width <= width {
            draw_button(
                frame,
                app,
                theme,
                hits,
                Rect::new(x, button_row, profile_width, 1),
                &profile,
                Action::OpenProfile(user.login.clone()),
                true,
            );
        }
    }
}


fn overlay_panel(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    width: u16,
    height: u16,
    title: &str,
) -> (Rect, Rect) {
    let width = area.width.saturating_sub(8).min(width).max(30);
    let height = area.height.saturating_sub(6).min(height).max(8);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    fill(frame, rect, theme.color("mantle"));
    frame.render_widget(
        Block::new()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.color("blue"))),
        rect,
    );
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    frame.render_widget(
        Paragraph::new(title).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    (rect, inner)
}

fn draw_overlay_input(
    frame: &mut Frame,
    theme: &Theme,
    area: Rect,
    label: &str,
    input: &TextInput,
    focused: bool,
    placeholder: &str,
) {
    if area.width < 10 {
        return;
    }
    fill(
        frame,
        area,
        if focused {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    let label = format!("{label} ");
    let label_width = format::text_width(&label) as u16;
    frame.render_widget(
        Paragraph::new(label.clone()).style(Style::default().fg(if focused {
            theme.color("blue")
        } else {
            theme.color("overlay0")
        })),
        Rect::new(area.x + 1, area.y, label_width, 1),
    );
    let value_width = area.width.saturating_sub(label_width + 2);
    let (visible, cursor) = if input.is_empty() {
        (format::truncate(placeholder, value_width as usize), 0_u16)
    } else {
        visible_input(input, focused, value_width)
    };
    frame.render_widget(
        Paragraph::new(visible).style(if input.is_empty() {
            Style::default().fg(theme.color("overlay0"))
        } else {
            Style::default().fg(theme.color("text"))
        }),
        Rect::new(area.x + 1 + label_width, area.y, value_width, 1),
    );
    if focused && value_width > 0 {
        frame.set_cursor_position(Position::new(
            (area.x + 1 + label_width + cursor).min(area.x + area.width - 1),
            area.y,
        ));
    }
}

fn draw_new_gist_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        76,
        20,
        &icons::label(icons::CODE, "新 Gist 喵~"),
    );
    app.layout.overlay = rect;
    frame.render_widget(
        Paragraph::new("Tab 换栏 · Ctrl+P 公开/私密 · Ctrl+S 提交 · Esc 关闭喵~")
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let desc_rect = Rect::new(inner.x, inner.y + 3, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        desc_rect,
        "说明喵~",
        &app.gist_desc_input,
        app.gist_field == GistField::Description,
        "给这个片段写一句说明嘛喵~",
    );
    register(
        hits,
        desc_rect,
        Action::FocusGistField(GistField::Description),
    );
    let name_rect = Rect::new(inner.x, inner.y + 4, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        name_rect,
        "文件名喵~",
        &app.gist_filename_input,
        app.gist_field == GistField::Filename,
        "gistfile1.txt",
    );
    register(hits, name_rect, Action::FocusGistField(GistField::Filename));
    let vis = format!(
        "{} 可见性喵~ {}",
        icons::EYE,
        if app.gist_public { "公开" } else { "私密" }
    );
    let vis_width = format::text_width(&vis) as u16 + 3;
    let vis_rect = Rect::new(inner.x, inner.y + 5, vis_width.min(inner.width), 1);
    fill(
        frame,
        vis_rect,
        if app.gist_public {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    frame.render_widget(
        Paragraph::new(format!(" {vis}")).style(Style::default().fg(if app.gist_public {
            theme.color("green")
        } else {
            theme.color("peach")
        })),
        vis_rect,
    );
    register(hits, vis_rect, Action::ToggleGistPublic);
    let content_y = inner.y + 7;
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let error_y = buttons_y.saturating_sub(1);
    let content_outer = Rect::new(
        inner.x,
        content_y,
        inner.width,
        error_y.saturating_sub(content_y),
    );
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(
            Style::default().fg(if app.gist_field == GistField::Content {
                theme.color("blue")
            } else {
                theme.color("surface1")
            }),
        );
    let body = block.inner(content_outer);
    frame.render_widget(block, content_outer);
    let width = body.width.max(1) as usize;
    let height = body.height as usize;
    let (lines, cursor_row, cursor_column) = format::multiline_layout(
        &app.gist_content_input.value,
        app.gist_content_input.cursor,
        width,
    );
    let start = if app.gist_field == GistField::Content {
        cursor_row.saturating_sub(height.saturating_sub(1))
    } else {
        0
    };
    let visible: Vec<Line> = if app.gist_content_input.is_empty() {
        vec![Line::from(Span::styled(
            "把代码或文字丢进来喵~",
            Style::default().fg(theme.color("overlay0")),
        ))]
    } else {
        lines
            .iter()
            .skip(start)
            .take(height)
            .map(|line| {
                Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(theme.color("text")),
                ))
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(visible), body);
    if app.gist_field == GistField::Content && !app.gist_saving && height > 0 {
        let row = cursor_row.saturating_sub(start).min(height - 1);
        let column = cursor_column.min(width.saturating_sub(1));
        frame.set_cursor_position(Position::new(body.x + column as u16, body.y + row as u16));
    }
    register(
        hits,
        content_outer,
        Action::FocusGistField(GistField::Content),
    );
    if let Some(error) = app.gist_create_error.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, error_y, inner.width, 1),
        );
    }
    let cancel = icons::label(icons::BACK, "取消喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let submit = if app.gist_saving {
        format!("{} 提交中...", app.spinner())
    } else {
        icons::label(icons::SAVE, "建好啦喵~")
    };
    let submit_width = format::text_width(&submit) as u16 + 4;
    let submit_x = inner.x + inner.width.saturating_sub(submit_width);
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(submit_x, buttons_y, submit_width, 1),
        &submit,
        Action::SubmitNewGist,
        true,
    );
}

fn draw_delete_gist_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        62,
        10,
        &icons::label(icons::TRASH, "删掉这个 Gist 喵？"),
    );
    app.layout.overlay = rect;
    let description = app
        .gist_delete
        .as_ref()
        .map(|gist| format::clean_text(gist.description_text()).to_string())
        .unwrap_or_else(|| "这个 Gist".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(
            &format!("真的要删掉「{description}」吗喵？删了就找不回来啦喵~"),
            inner.width as usize,
        ))
        .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let cancel = icons::label(icons::BACK, "不要喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let confirm = if app.gist_deleting {
        format!("{} 删除中...", app.spinner())
    } else {
        icons::label(icons::TRASH, "确认删除喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(confirm_width),
            buttons_y,
            confirm_width,
            1,
        ),
        &confirm,
        Action::ConfirmDeleteGist,
        false,
    );
}

fn draw_new_pull_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        78,
        20,
        &icons::label(icons::PULL, "新建合并请求喵~"),
    );
    app.layout.overlay = rect;
    let route = format!(
        "{} {}  →  {}  ·  Tab 换栏 · Ctrl+D {} · Ctrl+S 提交 · Esc 关闭喵~",
        icons::BRANCH,
        app.compare_head,
        app.compare_base,
        if app.pull_draft {
            "草稿：开"
        } else {
            "草稿：关"
        }
    );
    frame.render_widget(
        Paragraph::new(format::truncate(&route, inner.width as usize))
            .style(Style::default().fg(theme.color("overlay0"))),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    let title_rect = Rect::new(inner.x, inner.y + 3, inner.width, 1);
    draw_overlay_input(
        frame,
        theme,
        title_rect,
        "标题喵~",
        &app.pull_title,
        app.pull_field == PullField::Title,
        "给合并请求起个标题喵~",
    );
    register(hits, title_rect, Action::FocusPullField(PullField::Title));
    let draft = format!(
        "{} 草稿喵~ {}",
        icons::CHECK_SQUARE,
        if app.pull_draft { "开" } else { "关" }
    );
    let draft_width = format::text_width(&draft) as u16 + 3;
    let draft_rect = Rect::new(inner.x, inner.y + 4, draft_width.min(inner.width), 1);
    fill(
        frame,
        draft_rect,
        if app.pull_draft {
            theme.color("surface1")
        } else {
            theme.color("surface0")
        },
    );
    frame.render_widget(
        Paragraph::new(format!(" {draft}")).style(Style::default().fg(if app.pull_draft {
            theme.color("peach")
        } else {
            theme.color("overlay0")
        })),
        draft_rect,
    );
    register(hits, draft_rect, Action::TogglePullDraft);
    let content_y = inner.y + 6;
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let error_y = buttons_y.saturating_sub(1);
    let content_outer = Rect::new(
        inner.x,
        content_y,
        inner.width,
        error_y.saturating_sub(content_y),
    );
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.pull_field == PullField::Body {
            theme.color("blue")
        } else {
            theme.color("surface1")
        }));
    let body = block.inner(content_outer);
    frame.render_widget(block, content_outer);
    let width = body.width.max(1) as usize;
    let height = body.height as usize;
    let (lines, cursor_row, cursor_column) =
        format::multiline_layout(&app.pull_body.value, app.pull_body.cursor, width);
    let start = if app.pull_field == PullField::Body {
        cursor_row.saturating_sub(height.saturating_sub(1))
    } else {
        0
    };
    let visible: Vec<Line> = if app.pull_body.is_empty() {
        vec![Line::from(Span::styled(
            "写点说明喵~（可以留空）",
            Style::default().fg(theme.color("overlay0")),
        ))]
    } else {
        lines
            .iter()
            .skip(start)
            .take(height)
            .map(|line| {
                Line::from(Span::styled(
                    line.clone(),
                    Style::default().fg(theme.color("text")),
                ))
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(visible), body);
    if app.pull_field == PullField::Body && !app.pull_saving && height > 0 {
        let row = cursor_row.saturating_sub(start).min(height - 1);
        let column = cursor_column.min(width.saturating_sub(1));
        frame.set_cursor_position(Position::new(body.x + column as u16, body.y + row as u16));
    }
    register(hits, content_outer, Action::FocusPullField(PullField::Body));
    if let Some(error) = app.pull_error.as_ref() {
        frame.render_widget(
            Paragraph::new(format::truncate(error, inner.width as usize))
                .style(Style::default().fg(theme.color("red"))),
            Rect::new(inner.x, error_y, inner.width, 1),
        );
    }
    let cancel = icons::label(icons::BACK, "取消喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let submit = if app.pull_saving {
        format!("{} 提交中...", app.spinner())
    } else {
        icons::label(icons::PULL, "建好啦喵~")
    };
    let submit_width = format::text_width(&submit) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(submit_width),
            buttons_y,
            submit_width,
            1,
        ),
        &submit,
        Action::ConfirmNewPull,
        true,
    );
}

fn draw_merge_overlay(
    frame: &mut Frame,
    app: &mut App,
    theme: &Theme,
    area: Rect,
    hits: &mut Vec<HitBox>,
) {
    let (rect, inner) = overlay_panel(
        frame,
        theme,
        area,
        62,
        10,
        &icons::label(icons::PULL, "合并这个请求喵？"),
    );
    app.layout.overlay = rect;
    let title = app
        .issue_open
        .as_ref()
        .map(|issue| format!("#{} {}", issue.number, format::clean_text(&issue.title)))
        .unwrap_or_else(|| "这个合并请求".to_string());
    frame.render_widget(
        Paragraph::new(format::truncate(&title, inner.width as usize)).style(
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new("会用 squash 方式合并喵~确认要合进去吗？Esc 可以反悔喵~")
            .style(Style::default().fg(theme.color("subtext0"))),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
    let buttons_y = inner.y + inner.height.saturating_sub(1);
    let cancel = icons::label(icons::BACK, "不要喵~");
    let cancel_width = format::text_width(&cancel) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(inner.x, buttons_y, cancel_width, 1),
        &cancel,
        Action::CloseOverlay,
        false,
    );
    let confirm = if app.issue_action_loading {
        format!("{} 合并中...", app.spinner())
    } else {
        icons::label(icons::PULL, "确认合并喵~")
    };
    let confirm_width = format::text_width(&confirm) as u16 + 4;
    draw_button(
        frame,
        app,
        theme,
        hits,
        Rect::new(
            inner.x + inner.width.saturating_sub(confirm_width),
            buttons_y,
            confirm_width,
            1,
        ),
        &confirm,
        Action::ConfirmMergePull,
        true,
    );
}

fn draw_too_small(frame: &mut Frame, area: Rect, theme: &Theme) {
    fill(frame, area, theme.color("base"));
    let lines = vec![
        Line::from(Span::styled(
            "终端再大一点嘛喵~",
            Style::default()
                .fg(theme.color("text"))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("至少要 {MIN_WIDTH} x {MIN_HEIGHT}，现在有点挤喵~"),
            Style::default().fg(theme.color("overlay0")),
        )),
        Line::from(Span::styled(
            "按 Ctrl+C 可以退出喵~",
            Style::default().fg(theme.color("overlay0")),
        )),
    ];
    let height = lines.len() as u16;
    let rect = Rect::new(
        area.x + 2,
        area.y + area.height.saturating_sub(height) / 2,
        area.width.saturating_sub(4),
        height.min(area.height),
    );
    frame.render_widget(
        Paragraph::new(Text::from(lines)).alignment(Alignment::Center),
        rect,
    );
}

fn colorize_icons(buffer: &mut ratatui::buffer::Buffer, theme: &Theme) {
    let area = *buffer.area();
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            let is_icon = {
                let Some(cell) = buffer.cell((x, y)) else {
                    continue;
                };
                let mut chars = cell.symbol().chars();
                matches!(
                    (chars.next(), chars.next()),
                    (Some(ch), None) if (0xE000..=0xF8FF).contains(&(ch as u32))
                )
            };
            if !is_icon {
                continue;
            }
            let symbol = buffer
                .cell((x, y))
                .map(|cell| cell.symbol().to_string())
                .unwrap_or_default();
            let neutral_bg = buffer.cell((x, y)).is_some_and(|cell| {
                cell.bg == Color::Reset
                    || cell.bg == theme.color("base")
                    || cell.bg == theme.color("mantle")
                    || cell.bg == theme.color("crust")
                    || cell.bg == theme.color("surface0")
                    || cell.bg == theme.color("surface1")
                    || cell.bg == theme.color("surface2")
            });
            // 彩色按钮/徽章上的图标跟着按钮前景走，别把图标染成和底色一样喵~
            if !neutral_bg {
                continue;
            }
            if let Some(cell) = buffer.cell_mut((x, y)) {
                cell.set_fg(icon_tint(&symbol, theme));
            }
        }
    }
}

fn icon_tint(symbol: &str, theme: &Theme) -> Color {
    if symbol == icons::STAR || symbol == icons::STAR_EMPTY || symbol == icons::SPARKLE {
        theme.color("yellow")
    } else if symbol == icons::FLAME || symbol == icons::TRASH || symbol == icons::WARNING {
        theme.color("red")
    } else if symbol == icons::REPO
        || symbol == icons::FOLDER_OPEN
        || symbol == icons::DOWNLOAD_DIR
        || symbol == icons::INFO
        || symbol == icons::GITHUB
    {
        theme.color("blue")
    } else if symbol == icons::USER || symbol == icons::PLAY {
        theme.color("green")
    } else if symbol == icons::BELL
        || symbol == icons::TAG
        || symbol == icons::DOWNLOAD
        || symbol == icons::ARCHIVE
        || symbol == icons::RANDOM
    {
        theme.color("peach")
    } else if symbol == icons::SEARCH
        || symbol == icons::EXTERNAL
        || symbol == icons::EYE
        || symbol == icons::EXPAND
        || symbol == icons::CODE
        || symbol == icons::CODE_FILE
    {
        theme.color("sky")
    } else if symbol == icons::LOCK || symbol == icons::PIN || symbol == icons::CHART {
        theme.color("mauve")
    } else if symbol == icons::GLOBE || symbol == icons::NETWORK {
        theme.color("teal")
    } else if symbol == icons::ISSUE
        || symbol == icons::CHECK
        || symbol == icons::CHECK_CIRCLE
        || symbol == icons::CHECK_SQUARE
        || symbol == icons::SAVE
        || symbol == icons::REFRESH
        || symbol == icons::TERMINAL
        || symbol == icons::COMMAND
    {
        theme.color("green")
    } else if symbol == icons::CLOCK || symbol == icons::COMMIT {
        theme.color("yellow")
    } else if symbol == icons::COPY
        || symbol == icons::LICENSE
        || symbol == icons::COMMENT
        || symbol == icons::BOOK
        || symbol == icons::BRANCH
        || symbol == icons::PULL
        || symbol == icons::COGS
    {
        theme.color("lavender")
    } else if symbol == icons::DATABASE {
        theme.color("peach")
    } else if symbol == icons::PALETTE
        || symbol == icons::THEME
        || symbol == icons::IMAGE
        || symbol == icons::HOME
    {
        theme.color("pink")
    } else if symbol == icons::BACK
        || symbol == icons::CHEVRON_LEFT
        || symbol == icons::CHEVRON_RIGHT
    {
        theme.color("subtext0")
    } else if symbol == icons::X_CIRCLE {
        theme.color("red")
    } else if symbol == icons::SQUARE {
        theme.color("overlay1")
    } else {
        let palette = [
            theme.color("blue"),
            theme.color("mauve"),
            theme.color("green"),
            theme.color("peach"),
            theme.color("sky"),
            theme.color("pink"),
            theme.color("yellow"),
            theme.color("teal"),
        ];
        let code = symbol.chars().next().unwrap_or('?') as usize;
        palette[code % palette.len()]
    }
}

fn register_owner_hit(hits: &mut Vec<HitBox>, x: u16, y: u16, width: u16, owner: &str) {
    if owner.is_empty() || width == 0 {
        return;
    }
    let icon_width = format::text_width(&format!("{} ", icons::REPO)) as u16;
    if icon_width >= width {
        return;
    }
    let owner_width = format::text_width(owner) as u16;
    if owner_width == 0 {
        return;
    }
    register(
        hits,
        Rect::new(x + icon_width, y, owner_width.min(width - icon_width), 1),
        Action::OpenProfile(owner.to_string()),
    );
}

fn register(hits: &mut Vec<HitBox>, rect: Rect, action: Action) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    hits.push(HitBox { rect, action });
}

fn fill(frame: &mut Frame, rect: Rect, color: Color) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    frame.render_widget(Block::new().style(Style::default().bg(color)), rect);
}

/// 弹窗底下的页面都压暗一点，弹窗才浮得起来喵~
fn dim_backdrop(frame: &mut Frame, theme: &Theme, area: Rect) {
    let buffer = frame.buffer_mut();
    buffer.set_style(
        area,
        Style::default()
            .fg(theme.color("surface2"))
            .bg(theme.color("base")),
    );
}

/// 开启动效：弹窗从中间上下卷出来，外面的部分退回压暗的底喵~
fn reveal_overlay(frame: &mut Frame, backdrop: &ratatui::buffer::Buffer, progress: f32) {
    let area = frame.buffer_mut().area;
    let Some(bbox) = overlay_bbox(frame.buffer_mut(), backdrop, area) else {
        return;
    };
    let scale = progress.clamp(0.0, 1.0);
    let visible = ((bbox.height as f32 * scale).round() as u16).clamp(1, bbox.height);
    let top = bbox.y + (bbox.height - visible) / 2;
    let bottom = top + visible;
    let buffer = frame.buffer_mut();
    for y in bbox.y..bbox.y.saturating_add(bbox.height) {
        if y >= top && y < bottom {
            continue;
        }
        for x in bbox.x..bbox.x.saturating_add(bbox.width) {
            if let (Some(src), Some(dst)) = (backdrop.cell((x, y)), buffer.cell_mut((x, y))) {
                *dst = src.clone();
            }
        }
    }
}

/// 弹窗画完后，跟压暗前的底比一比，变过的地方就是弹窗的范围喵~
fn overlay_bbox(
    buffer: &ratatui::buffer::Buffer,
    backdrop: &ratatui::buffer::Buffer,
    area: Rect,
) -> Option<Rect> {
    let mut left = area.width;
    let mut right = 0;
    let mut top = area.height;
    let mut bottom = 0;
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            let (Some(a), Some(b)) = (buffer.cell((x, y)), backdrop.cell((x, y))) else {
                continue;
            };
            if a == b {
                continue;
            }
            if x < left {
                left = x;
            }
            if x > right {
                right = x;
            }
            if y < top {
                top = y;
            }
            if y > bottom {
                bottom = y;
            }
        }
    }
    if right < left || bottom < top {
        return None;
    }
    Some(Rect::new(left, top, right - left + 1, bottom - top + 1))
}

fn language_text(language: &str, icons_on: bool) -> String {
    icons::language_label(language, icons_on)
}

fn language_with_icon(language: &str, icons_on: bool) -> String {
    if icons_on {
        language_text(language, true)
    } else {
        format!("{} {}", icons::CODE, language)
    }
}

fn language_color(theme: &Theme, language: &str) -> Color {
    const NAMES: [&str; 10] = [
        "blue", "mauve", "green", "peach", "teal", "yellow", "sapphire", "lavender", "pink", "sky",
    ];
    if language == "未标注喵~" {
        return theme.color("overlay0");
    }
    let hash = language.bytes().fold(0usize, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as usize)
    });
    theme.color(NAMES[hash % NAMES.len()])
}

fn proxy_label(app: &App) -> String {
    app.client
        .proxy()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string()
}

fn visible_input(input: &TextInput, focused: bool, max_width: u16) -> (String, u16) {
    if focused {
        input.visible_window(max_width as usize)
    } else {
        (format::truncate(&input.value, max_width.max(1) as usize), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_pin_window_stops_scrolling_after_selection_leaves() {
        assert_eq!(list_window_offset(0, 5, 3), 0);
        assert_eq!(list_window_offset(2, 5, 3), 0);
        assert_eq!(list_window_offset(4, 5, 3), 2);
        // 选中已经落到最近访问时，置顶列表停在最后一屏喵~
        assert_eq!(list_window_offset(9, 5, 3), 2);
        assert_eq!(list_window_offset(9, 0, 3), 0);
    }

    #[test]
    fn strips_nested_markdown_images() {
        let line = "[![GitHub last commit](https://img.example/a)](https://github.com/x)";
        assert_eq!(strip_markdown_inline(line), "");
        assert!(strip_markdown_images("![badge](https://img) text").contains(" text"));
        assert_eq!(
            strip_markdown_inline("**bold** and `code`"),
            "bold and code"
        );
    }

    #[test]
    fn renders_rich_inline_and_code_fences() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown = "**粗体** 和 *斜体* 和 `代码` 和 ~~删掉~~\n\n> [!TIP]\n> 先看这里\n\n```rust\nfn main() { let x = 1; }\n```\n";
        let lines = markdown_lines(markdown, 80, &theme);
        let spans: Vec<&Span> = lines.iter().flat_map(|line| line.spans.iter()).collect();
        let text = |span: &Span| span.content.to_string();
        assert!(spans.iter().any(|span| text(span).contains("粗体")));
        assert!(
            lines
                .iter()
                .flat_map(|line| line.spans.iter())
                .any(|span| span.content.contains("粗体")
                    && span.style.add_modifier.contains(Modifier::BOLD))
        );
        assert!(spans.iter().any(|span| text(span).contains("TIP")));
        assert!(spans.iter().any(|span| text(span).contains("rust")));
        assert!(lines.iter().any(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
                .contains("fn main")
        }));
        assert!(lines.iter().all(|line| line.width() <= 80));
        let tasks = markdown_lines("- [x] 完成\n- [ ] 未完成\n", 60, &theme);
        let task_text: String = tasks
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(task_text.contains("任务 1/2"));
        assert!(task_text.contains('█'));
        let code_span = spans
            .iter()
            .find(|span| span.content.contains("代码"))
            .unwrap();
        assert_eq!(code_span.style.bg, Some(theme.color("surface0")));
    }

    #[test]
    fn code_fence_keeps_leading_indentation() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown =
            "```rust\n    let x = 1;\n\tif x > 0 {\n        println!(\"ok\");\n    }\n```\n";
        let lines = markdown_lines(markdown, 60, &theme);
        let text: Vec<String> = lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect();
        assert!(
            text.iter().any(|line| line.contains("│     let x")),
            "indentation lost: {text:?}"
        );
        assert!(
            text.iter().any(|line| line.contains("│         println!")),
            "nested indentation lost: {text:?}"
        );
    }

    #[test]
    fn keeps_pipe_text_and_groups_blockquotes() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown = "a | b\n继续写\n\n> 第一行\n> 第二行\n\n- [x] 完成\n- [ ] 未完成\n";
        let lines = markdown_lines(markdown, 80, &theme);
        let text: Vec<String> = lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect();
        assert!(text.iter().any(|line| line.contains("a | b 继续写")));
        assert!(text.iter().filter(|line| line.starts_with("▎ ")).count() >= 2);
        assert!(text.iter().any(|line| line.contains(icons::CHECK_SQUARE)));
        assert!(text.iter().any(|line| line.contains(icons::SQUARE)));
    }

    #[test]
    fn shows_markdown_image_chips_but_hides_badges() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown = "![预览](./assets/images/preview.png)\n\n[![badge](https://img.shields.io/x)](https://example.com)\n\n<img src=\"./assets/images/preview.png\" alt=\"x\">\n";
        let lines = markdown_lines(markdown, 80, &theme);
        let text = lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("图片 预览"));
        assert!(text.contains("图片 ./assets/images/preview.png"));
        assert!(!text.contains("badge"));
    }

    #[test]
    fn renders_markdown_tables_within_width() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown = "# 标题\n\n| 名称 | 说明 |\n| --- | :---: |\n| gxt | 终端里的工作台，支持很多很多很多很多很多很多很多很多很多很多很多功能喵~ |\n\n普通段落。\n";
        for width in [20usize, 40, 80] {
            let lines = markdown_lines(markdown, width, &theme);
            assert!(
                lines
                    .iter()
                    .any(|line| line.spans.iter().any(|span| span.content.contains('╭'))),
                "table should be drawn as a grid"
            );
            for line in lines {
                assert!(line.width() <= width, "line wider than {width}: {:?}", line);
            }
        }
    }

    #[test]
    fn markdown_table_zebra_covers_full_row() {
        let paths = crate::config::Paths::for_test("missing".into(), "missing".into());
        let theme = Theme::load(&paths, "mocha");
        let markdown = "| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n| 5 | 6 |\n";
        let lines = markdown_lines(markdown, 60, &theme);
        let stripe = theme.color("surface0");
        let mut striped_rows = 0;
        for line in &lines {
            let Some(first) = line.spans.first() else {
                continue;
            };
            if first.content.starts_with('│') {
                // 斑马纹要连左右边框一起铺满，不然背景会断成一块块的喵~
                assert_eq!(
                    first.style.bg,
                    line.spans.last().and_then(|span| span.style.bg),
                    "row borders should share the row background"
                );
                if first.style.bg == Some(stripe) {
                    striped_rows += 1;
                }
            }
        }
        assert!(striped_rows >= 1, "odd body rows should carry a stripe");
    }

    fn buffer_text(buffer: &ratatui::buffer::Buffer) -> String {
        let width = buffer.area.width as usize;
        buffer
            .content()
            .chunks(width)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn header_scrolls_tabs_when_narrow() {
        let dir = std::env::temp_dir().join(format!("gitx-nav-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Home;
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(84, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render narrow header");
        assert!(app.hitboxes.iter().any(|hit| hit.action == Action::NavLeft));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::NavRight)
        );
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(!compact.contains("帮助喵~"));
        assert!(compact.contains("首页喵~"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn transparent_mode_resets_button_and_page_backgrounds() {
        let dir = std::env::temp_dir().join(format!("gitx-transparent-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.theme.transparent = true;
        app.config.transparent = true;
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 36))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render transparent settings");
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer.cell((0, 0)).expect("header cell").bg, Color::Reset);
        let save = buffer
            .content()
            .iter()
            .find(|cell| cell.symbol() == "保")
            .expect("save button");
        assert_eq!(save.bg, Color::Reset);

        app.theme.transparent = false;
        app.config.transparent = false;
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render opaque settings");
        let save = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .find(|cell| cell.symbol() == "保")
            .expect("opaque save button");
        assert_ne!(save.bg, Color::Reset);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_page_shows_enriched_facts() {
        let dir = std::env::temp_dir().join(format!("gitx-repo-facts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repo;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            language: Some("Rust".to_string()),
            topics: vec![
                "tui".to_string(),
                "catppuccin".to_string(),
                "ratatui".to_string(),
                "rust".to_string(),
                "hidden-topic".to_string(),
                "overlay-only".to_string(),
            ],
            homepage: Some("https://example.com/demo".to_string()),
            pushed_at: Some("2026-11-30T10:00:00Z".to_string()),
            created_at: "2024-01-01T00:00:00Z".to_string(),
            archived: true,
            fork: true,
            stargazers_count: 1234,
            ..Default::default()
        });
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render repo facts");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        for expected in [
            "公开喵~",
            "main",
            "\u{e7a8}Rust",
            "归档",
            "Fork",
            "#tui",
            "#catppuccin",
            "推送",
            "创建",
            "https://example.com/demo",
            "1.2k",
            "全部话题6喵~",
        ] {
            assert!(compact.contains(expected), "missing {expected}");
        }
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::CopyRepoUrl)
        );
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenTopics)
        );
        app.handle_action(Action::OpenTopics);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render topics overlay");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("#hidden-topic"));
        assert!(compact.contains("#overlay-only"));
        assert!(compact.contains("全部话题喵~"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::CloseOverlay)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_action_row_scrolls_with_arrows() {
        let dir = std::env::temp_dir().join(format!("gitx-repo-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repo;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render repo actions");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::RepoActionsRight)
        );
        assert_eq!(app.repo_actions_offset, 0);
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("克隆喵~"));
        assert!(compact.contains('>'));
        for _ in 0..20 {
            app.handle_action(Action::RepoActionsRight);
            terminal
                .draw(|frame| draw(frame, &mut app))
                .expect("render scrolled repo actions");
        }
        assert!(app.repo_actions_offset > 0);
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::RepoActionsLeft)
        );
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::ForkRepo)
        );
        let arrow = app
            .hitboxes
            .iter()
            .find(|hit| hit.action == Action::RepoActionsLeft)
            .expect("left arrow");
        let first_button_x = app
            .hitboxes
            .iter()
            .filter(|hit| {
                hit.rect.y == arrow.rect.y
                    && !matches!(
                        hit.action,
                        Action::RepoActionsLeft | Action::RepoActionsRight
                    )
            })
            .map(|hit| hit.rect.x)
            .min()
            .expect("action button");
        assert_eq!(first_button_x, arrow.rect.x + 4);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_edit_overlay_scrolls_to_extra_settings() {
        let dir = std::env::temp_dir().join(format!("gitx-repo-edit-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        let repo = crate::model::Repo {
            full_name: "me/demo".to_string(),
            name: "demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        };
        let mut edit = crate::app::RepoEdit::from_repo(&repo);
        edit.row = 24;
        app.repo_edit = Some(edit);
        app.overlay = Some(Overlay::EditRepo);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render repo edit overlay");
        let text = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        for label in ["签名提交", "Squash标题", "合并内容", "Squash默认"] {
            assert!(text.contains(label), "missing {label}");
        }
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::EditRepoRow(24))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn publish_release_overlay_renders_and_registers_hits() {
        let dir = std::env::temp_dir().join(format!("gitx-release-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        let repo = crate::model::Repo {
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        };
        app.release_draft = Some(crate::app::ReleaseDraft::new(repo));
        app.overlay = Some(Overlay::PublishRelease);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render release overlay");
        let text = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        for label in ["发布个人发行版", "标签", "附件", "自动说明", "发布"] {
            assert!(text.contains(label), "missing {label}");
        }
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::FocusReleaseField(ReleaseField::Tag))
        );
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::SubmitRelease)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_page_fits_short_terminal() {
        let dir = std::env::temp_dir().join(format!("gitx-settings-fit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render compact settings");
        let category = app
            .hitboxes
            .iter()
            .find(|hit| hit.action == Action::SetSettingsCategory(1))
            .map(|hit| hit.rect)
            .expect("category hitbox");
        app.handle_mouse(crossterm::event::MouseEvent {
            kind: crossterm::event::MouseEventKind::Moved,
            column: category.x + 1,
            row: category.y,
            modifiers: crossterm::event::KeyModifiers::NONE,
        });
        assert_eq!(app.hover, Some(Action::SetSettingsCategory(1)));

        for (index, labels) in [
            (0, vec!["主题喵~", "透明背景", "默认页", "保存设置"]),
            (
                1,
                vec![
                    "文件树预览",
                    "README预览",
                    "语言图标",
                    "提交条数",
                    "搜索包含Fork",
                    "保存设置",
                ],
            ),
            (
                2,
                vec![
                    "仓库列表缓存",
                    "详情缓存",
                    "搜索缓存",
                    "清掉缓存",
                    "缓存管理",
                ],
            ),
            (3, vec!["API代理", "保存设置"]),
            (4, vec!["下载目录", "克隆目录", "保存设置"]),
        ] {
            app.settings_category = index;
            app.settings_row = 0;
            terminal.clear().expect("clear terminal");
            terminal
                .draw(|frame| draw(frame, &mut app))
                .expect("render settings category");
            let text = buffer_text(terminal.backend().buffer())
                .split_whitespace()
                .collect::<String>();
            for label in labels {
                assert!(text.contains(label), "missing {label} in category {index}");
            }
            assert!(
                app.hitboxes
                    .iter()
                    .any(|hit| hit.action == Action::SetSettingsCategory(index))
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn file_tree_browses_folders_and_hovers_rows() {
        let dir = std::env::temp_dir().join(format!("gitx-tree-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.config.show_file_tree = true;
        app.page = Page::Repo;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        app.tree = Some(crate::model::TreeResponse {
            tree: vec![
                TreeEntry {
                    path: "README.md".to_string(),
                    kind: "blob".to_string(),
                    size: Some(128),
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
            "src".to_string(),
            vec![TreeEntry {
                path: "src/main.rs".to_string(),
                kind: "blob".to_string(),
                ..Default::default()
            }],
        );
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render tree root");
        let text = buffer_text(terminal.backend().buffer());
        assert!(text.contains("README.md"));
        assert!(text.contains("src"));
        assert!(!text.contains("main.rs"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::DownloadTreeDir),
            "tree panel should expose a directory download button"
        );

        app.hover = Some(Action::OpenTreePath {
            path: "README.md".to_string(),
            directory: false,
        });
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render hovered tree row");
        let buffer = terminal.backend().buffer();
        let width = buffer.area.width as usize;
        let row = buffer
            .content()
            .chunks(width)
            .find(|row| row.iter().any(|cell| cell.symbol() == "R"))
            .expect("README row");
        assert!(
            row.iter()
                .any(|cell| cell.bg == app.theme.color("surface0")),
            "hovered row should be highlighted"
        );

        app.handle_action(Action::OpenTreePath {
            path: "src".to_string(),
            directory: true,
        });
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render tree folder");
        assert_eq!(app.tree_dir, "src");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("main.rs"));
        assert!(!compact.contains("README.md"));
        assert!(compact.contains("返回上一级"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_action_row_fills_width_without_trailing_gap() {
        let dir =
            std::env::temp_dir().join(format!("gitx-repo-actions-wide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repo;
        app.login = Some("me".to_string());
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        // 「总统计喵~」比原来的「语言喵~」宽一点点，窗口也跟着宽到 241 才刚够摆喵~
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(241, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render wide repo actions");
        assert!(
            !app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::RepoActionsRight)
        );
        let row = app
            .hitboxes
            .iter()
            .find(|hit| matches!(hit.action, Action::OpenActions))
            .expect("last action button")
            .rect
            .y;
        let right = app
            .hitboxes
            .iter()
            .filter(|hit| hit.rect.y == row)
            .map(|hit| hit.rect.x + hit.rect.width)
            .max()
            .expect("action row");
        assert_eq!(right, 239, "buttons should reach the right edge");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fork_page_renders_repo_cards() {
        let dir = std::env::temp_dir().join(format!("gitx-dbg-forks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        let repo = Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            forks_count: 130,
            ..Default::default()
        };
        app.forks_repo = Some(repo.clone());
        app.page = Page::Forks;
        app.forks = (0..6)
            .map(|i| Repo {
                name: format!("demo-{i}"),
                full_name: format!("user{i}/demo-{i}"),
                description: Some(format!("第 {i} 个 Fork 的简介喵~")),
                language: Some("Rust".to_string()),
                stargazers_count: i as u64 * 3,
                forks_count: i as u64,
                fork: true,
                ..Default::default()
            })
            .collect();
        app.forks_selected = 1;
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render forks");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(
            compact.contains("user0/demo-0"),
            "Fork 卡片要显示 owner/name"
        );
        assert!(compact.contains("user1/demo-1"));
        assert!(compact.contains("Fork的简介"), "卡片要有简介行");
        assert!(compact.contains("每次抓50个"), "顶部要有分页说明");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::SelectFork(1)),
            "卡片要能点选"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn repo_stats_page_shows_cards_and_language_bars() {
        let dir = std::env::temp_dir().join(format!("gitx-repo-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::RepoStats;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            description: Some("一个小仓库喵~".to_string()),
            language: Some("Rust".to_string()),
            default_branch: "main".to_string(),
            stargazers_count: 1234,
            forks_count: 56,
            watchers_count: 78,
            open_issues_count: 9,
            size: 2048,
            topics: vec!["tui".to_string(), "rust".to_string()],
            ..Default::default()
        });
        app.repo_languages = vec![
            crate::model::LanguageStat {
                name: "Rust".to_string(),
                bytes: 9000,
            },
            crate::model::LanguageStat {
                name: "Shell".to_string(),
                bytes: 1000,
            },
        ];
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 34))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render repo stats");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("仓库总统计"), "要有总统计标题");
        assert!(compact.contains("me/demo"), "要显示仓库全名");
        assert!(compact.contains("语言占比"), "要保留语言占比面板");
        assert!(
            compact.contains("Rust") && compact.contains("90.0%"),
            "语言条要有百分比"
        );
        assert!(compact.contains("仓库档案"), "右边要摆仓库档案");
        assert!(compact.contains("1.2k"), "星标卡片要有数字");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenCurrent),
            "要有打开主页的按钮"
        );
        // 语言色带要真的涂上颜色，不是一行空白喵~
        let buffer = terminal.backend().buffer();
        let strip_row = buffer_text(buffer)
            .lines()
            .position(|line| {
                line.split_whitespace()
                    .collect::<String>()
                    .contains("语言色带喵~")
            })
            .expect("language strip title");
        let colors: std::collections::HashSet<_> = (0..buffer.area.width)
            .filter_map(|x| buffer.cell((x, strip_row as u16 + 1)).map(|cell| cell.bg))
            .collect();
        assert!(colors.len() >= 2, "语言色带要有两种以上颜色: {colors:?}");

        // 窄一点的终端也不要炸，卡片会让位给面板喵~
        for (width, height) in [(78, 22), (160, 44)] {
            let mut small =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))
                    .expect("test terminal");
            small
                .draw(|frame| draw(frame, &mut app))
                .expect("render compact repo stats");
            let compact = buffer_text(small.backend().buffer())
                .split_whitespace()
                .collect::<String>();
            assert!(compact.contains("仓库总统计"));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn branch_page_fills_screen_without_leftover_text() {
        let dir = std::env::temp_dir().join(format!("gitx-branch-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repo;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            description: Some("底层页面的简介喵~".to_string()),
            ..Default::default()
        });
        app.branches = vec![
            crate::model::Branch {
                name: "main".to_string(),
                commit: crate::model::BranchCommit {
                    sha: "abcdef1234".to_string(),
                },
                protected: true,
            },
            crate::model::Branch {
                name: "feature/long-name".to_string(),
                commit: crate::model::BranchCommit {
                    sha: "1234567890".to_string(),
                },
                protected: false,
            },
        ];
        app.branch_selected = 1;
        app.branch_repo = app.page_repo.clone();
        app.page = Page::Branches;
        app.tick();
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render branches page");
        assert_eq!(app.page, Page::Branches, "分支是标签页那样的独立页面");
        assert!(app.overlay.is_none(), "不是浮窗");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("分支喵~"), "标题还在");
        assert!(compact.contains("me/demo"), "标题带仓库名");
        assert!(compact.contains("feature/long-name"));
        assert!(compact.contains("2个分支"), "统计行还在");
        assert!(compact.contains("j/k挑分支"), "底部键位提示还在");
        assert!(
            !compact.contains("底层页面的简介"),
            "分支页内容区不该混进底层页面"
        );
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| matches!(hit.action, Action::ChooseBranch(_))),
            "分支行可点击"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn overlay_animation_reveals_from_center() {
        let dir = std::env::temp_dir().join(format!("gitx-overlay-anim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Repo;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            topics: vec!["rust".to_string(), "tui".to_string()],
            ..Default::default()
        });
        app.overlay = Some(Overlay::Topics);
        app.tick();
        app.overlay_since = std::time::Instant::now();
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render starting frame");
        let early = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        app.overlay_since = std::time::Instant::now() - std::time::Duration::from_secs(1);
        terminal.clear().expect("clear");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render finished frame");
        let done = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(
            done.contains("全部话题喵~") && !early.contains("全部话题喵~"),
            "弹窗标题要等卷开了才出现"
        );
        assert!(done.contains("Esc关闭"), "展开后底部提示要出来");
        assert!(!early.contains("Esc关闭"), "刚打开时还卷着，底部提示看不到");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn release_page_filters_assets_by_name() {
        let dir =
            std::env::temp_dir().join(format!("gitx-release-filter-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::ReleaseDetail;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            ..Default::default()
        });
        app.releases = vec![crate::model::Release {
            tag_name: "v1".to_string(),
            assets: vec![
                crate::model::ReleaseAsset {
                    name: "gxt-linux.tar.gz".to_string(),
                    ..Default::default()
                },
                crate::model::ReleaseAsset {
                    name: "gxt-windows.zip".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }];
        app.release_asset_filter = TextInput::new("zip");
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render release detail");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::ReleaseAssetFilterFocus)
        );
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("gxt-windows.zip"));
        assert!(!compact.contains("gxt-linux.tar.gz"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_page_shows_source_time_and_missing_state() {
        let dir = std::env::temp_dir().join(format!("gitx-download-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("download ui dir");
        let file = dir.join("asset.tar.gz");
        std::fs::write(&file, b"zip").expect("download ui file");
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.open_backlog();
        app.download_history = vec![
            crate::config::DownloadRecord {
                label: "asset.tar.gz".to_string(),
                path: file.display().to_string(),
                source: "me/demo".to_string(),
                url: "https://example.com/asset".to_string(),
                size: 3,
                at: 0,
                kind: String::new(),
            },
            crate::config::DownloadRecord {
                label: "gone.zip".to_string(),
                path: dir.join("gone.zip").display().to_string(),
                source: "me/old".to_string(),
                url: String::new(),
                size: 9,
                at: 0,
                kind: String::new(),
            },
        ];
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render downloads");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("来源me/demo"));
        assert!(compact.contains("1970-01-0100:00UTC"));
        assert!(compact.contains("记录详情喵~"));
        assert!(compact.contains("文件不见啦"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenDownloadFile)
        );
        // 克隆记录也要出现在这里，用文件夹图标和“克隆”标签喵~
        app.download_history.insert(
            0,
            crate::config::DownloadRecord {
                label: "me/cloned".to_string(),
                path: dir.join("cloned").display().to_string(),
                source: "me/cloned".to_string(),
                url: "https://github.com/me/cloned".to_string(),
                size: 0,
                at: 0,
                kind: "clone".to_string(),
            },
        );
        std::fs::create_dir_all(dir.join("cloned")).expect("clone dir");
        app.download_history_selected = 0;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render downloads with clone");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("me/cloned"), "克隆记录要显示出来");
        assert!(compact.contains("克隆"), "克隆记录要有标记");
        assert!(compact.contains("克隆的仓库"), "详情面板要认出这是克隆");
        assert!(compact.contains("个克隆"), "顶部统计要数克隆");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn release_long_asset_name_scrolls() {
        let dir =
            std::env::temp_dir().join(format!("gitx-release-scroll-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::ReleaseDetail;
        app.page_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            ..Default::default()
        });
        app.releases = vec![crate::model::Release {
            tag_name: "v1".to_string(),
            body: Some("## 更新内容\n\n- 修好啦喵~\n\n```rust\nfn main() {}\n```\n".to_string()),
            assets: vec![crate::model::ReleaseAsset {
                name: "gitx-tui-v1.0.13-aarch64-unknown-linux-gnu.tar.gz".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render release detail");
        let before = buffer_text(terminal.backend().buffer());
        let compact = before.split_whitespace().collect::<String>();
        assert!(compact.contains("更新内容"));
        assert!(compact.contains("修好啦喵~"));
        assert!(compact.contains("fnmain(){}"));
        app.release_asset_scroll = 18;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render scrolled release detail");
        let after = buffer_text(terminal.backend().buffer());
        assert_ne!(before, after, "long asset name should scroll");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| matches!(hit.action, Action::DownloadAsset { .. }))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn notification_page_shows_tui_detail_hint_for_threads() {
        let dir = std::env::temp_dir().join(format!("gitx-notify-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Notifications;
        app.notifications = vec![crate::model::Notification {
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
        }];
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render notifications");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("Enter看详情"));

        app.notifications[0].subject.subject_type = "Release".to_string();
        app.notifications[0].subject.url =
            Some("https://api.github.com/repos/me/demo/releases/1".to_string());
        app.open_selected_notification_detail();
        assert_eq!(app.overlay, Some(Overlay::NotificationDetail));
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render notification detail overlay");
        let text = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(text.contains("通知详情"));
        assert!(text.contains("发行版"));
        assert!(text.contains("去GitHub"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn starred_page_shows_language_filter_and_narrows_cards() {
        let dir = std::env::temp_dir().join(format!("gitx-starred-lang-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Starred;
        app.starred = vec![
            Repo {
                name: "rust".to_string(),
                full_name: "me/rust".to_string(),
                language: Some("Rust".to_string()),
                ..Default::default()
            },
            Repo {
                name: "go".to_string(),
                full_name: "me/go".to_string(),
                language: Some("Go".to_string()),
                ..Default::default()
            },
        ];
        app.language_filter = Some("Rust".to_string());
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render starred page");
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenLanguages)
        );
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("语言：\u{e7a8}Rust"));
        assert!(compact.contains("me/rust"));
        assert!(!compact.contains("me/go"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn commit_file_click_opens_diff_page() {
        let dir = std::env::temp_dir().join(format!("gitx-commit-diff-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Commits;
        app.commit_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        app.commit_branch = "main".to_string();
        app.commits = vec![crate::model::Commit {
            sha: "abcdef1234567890".to_string(),
            html_url: "https://github.com/me/demo/commit/abcdef1234567890".to_string(),
            commit: crate::model::CommitInfo {
                message: "改一下文件喵~".to_string(),
                ..Default::default()
            },
            ..Default::default()
        }];
        app.commit_detail = Some(crate::model::CommitDetail {
            sha: "abcdef1234567890".to_string(),
            files: (0..3)
                .map(|i| crate::model::CommitFile {
                    filename: format!("src/file{i}.rs"),
                    status: "modified".to_string(),
                    additions: 1,
                    deletions: 1,
                    patch: Some("@@ -1 +1 @@\n-old\n+new".to_string()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        app.commit_detail_for = Some("abcdef1234567890".to_string());
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render commits page");
        let hit = app
            .hitboxes
            .iter()
            .find(|hit| hit.action == Action::OpenCommitFile(0))
            .cloned()
            .expect("changed file should be clickable");
        app.handle_action(hit.action);
        assert_eq!(app.page, Page::CommitFile, "diff 要是整屏页面");
        assert_eq!(app.overlay, None, "不该再是浮窗");
        let mut diff_terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        diff_terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render diff page");
        let text = buffer_text(diff_terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("改动文件喵~"));
        assert!(compact.contains("文件差异喵~"));
        assert!(compact.contains("me/demo·main"));
        assert!(text.contains("src/file0.rs"));
        assert!(text.contains("+new"));
        assert!(compact.contains("第1/3个文件"));
        assert_eq!(app.layout.overlay, Rect::default(), "不该再占浮窗区域");
        // 小终端也别炸喵~
        for (width, height) in [(76, 22), (160, 44)] {
            let mut small =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))
                    .expect("test terminal");
            small
                .draw(|frame| draw(frame, &mut app))
                .expect("render compact diff page");
            let compact = buffer_text(small.backend().buffer())
                .split_whitespace()
                .collect::<String>();
            assert!(compact.contains("src/file0.rs"));
        }
        // 从提交列表来的，Esc 回提交列表喵~
        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ));
        assert_eq!(app.page, Page::Commits);
        assert_eq!(app.commit_file, None);
        assert_eq!(app.overlay, None);

        // 从提交详情来的，Esc 回提交详情，文件位置留着喵~
        app.open_commit_detail_view();
        assert_eq!(app.page, Page::CommitDetail);
        app.commit_detail_focus_files = true;
        app.open_commit_view_file();
        assert_eq!(app.page, Page::CommitFile);
        assert_eq!(app.commit_file, Some(0));
        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ));
        assert_eq!(app.page, Page::CommitDetail);
        assert_eq!(app.commit_file, Some(0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn commit_detail_is_a_fullscreen_page() {
        let dir = std::env::temp_dir().join(format!("gitx-commit-detail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Commits;
        app.commit_repo = Some(Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        });
        app.commit_branch = "main".to_string();
        app.commits = vec![crate::model::Commit {
            sha: "abcdef1234567890".to_string(),
            html_url: "https://github.com/me/demo/commit/abcdef1234567890".to_string(),
            commit: crate::model::CommitInfo {
                message: "把提交详情变成整屏喵~".to_string(),
                author: crate::model::CommitAuthor {
                    name: "璃璃".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        }];
        app.commit_detail = Some(crate::model::CommitDetail {
            sha: "abcdef1234567890".to_string(),
            files: (0..14)
                .map(|i| crate::model::CommitFile {
                    filename: format!("src/file{i}.rs"),
                    status: "modified".to_string(),
                    additions: 3,
                    deletions: 1,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        app.commit_detail_for = Some("abcdef1234567890".to_string());
        app.open_commit_detail_view();
        assert_eq!(app.page, Page::CommitDetail, "详情要是整屏页面");
        assert_eq!(app.overlay, None, "不能再是浮窗");
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(130, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render commit detail page");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("提交详情喵~"));
        assert!(compact.contains("把提交详情变成整屏喵~"), "说明要显示出来");
        assert!(compact.contains("me/demo·main"));
        assert!(compact.contains("14个文件"), "文件数要显示: {compact}");
        assert!(compact.contains("src/file0.rs"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenCommitFile(0)),
            "文件行要能点开 diff"
        );
        // 整屏：没有浮窗边框把内容围起来，内容直接铺在页面上喵~
        assert_eq!(app.layout.overlay, Rect::default(), "不该再占浮窗区域");
        // 小终端也别炸，缩起来照样是整屏喵~
        for (width, height) in [(76, 24), (180, 50)] {
            app.commit_scroll = 0;
            let mut small =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))
                    .expect("test terminal");
            small
                .draw(|frame| draw(frame, &mut app))
                .expect("render compact commit detail");
            let compact = buffer_text(small.backend().buffer())
                .split_whitespace()
                .collect::<String>();
            assert!(compact.contains("提交详情"));
        }
        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ));
        assert_eq!(app.page, Page::Commits, "Esc 回提交列表");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn new_workspace_pages_render_without_panics() {
        let dir = std::env::temp_dir().join(format!("gitx-new-pages-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        let repo = Repo {
            name: "demo".to_string(),
            full_name: "me/demo".to_string(),
            default_branch: "main".to_string(),
            ..Default::default()
        };
        app.issue_repo = Some(repo.clone());
        app.issue_open = Some(Issue {
            number: 7,
            title: "测试议题喵~".to_string(),
            body: Some("正文内容".to_string()),
            state: "open".to_string(),
            comments: 1,
            assignees: vec![crate::model::Owner {
                login: "alice".to_string(),
                ..Default::default()
            }],
            milestone: Some(crate::model::IssueMilestone {
                title: "v1 喵~".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        });
        app.issue_open_number = Some(7);
        app.issue_timeline = vec![crate::model::IssueTimelineEvent {
            event: "cross-referenced".to_string(),
            actor: Some(crate::model::Owner {
                login: "bob".to_string(),
                ..Default::default()
            }),
            source: Some(crate::model::TimelineSource {
                issue: Some(Issue {
                    number: 9,
                    title: "引用了这个议题的另一个议题喵~".to_string(),
                    html_url: "https://github.com/me/demo/issues/9".to_string(),
                    ..Default::default()
                }),
            }),
            ..Default::default()
        }];
        app.issue_comments = vec![crate::model::IssueComment {
            body: Some("评论内容".to_string()),
            user: Some(crate::model::Owner {
                login: "alice".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        }];
        app.page = Page::IssueDetail;
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render issue detail");
        let text = buffer_text(terminal.backend().buffer());
        let compact = text.split_whitespace().collect::<String>();
        assert!(compact.contains("测试议题"));
        assert!(compact.contains("评论内容"));
        assert!(compact.contains("时间线"));
        assert!(compact.contains("@bob"));
        assert!(compact.contains("me/demo#9"));
        assert!(compact.contains("引用了这个议题的另一个议题"));
        assert!(compact.contains("@alice"));
        assert!(compact.contains("v1"));

        let gist = crate::model::Gist {
            id: "g1".to_string(),
            description: Some("片段说明".to_string()),
            public: true,
            html_url: "https://gist.github.com/me/g1".to_string(),
            files: std::collections::HashMap::from([(
                "hello.rs".to_string(),
                crate::model::GistFile {
                    filename: "hello.rs".to_string(),
                    content: Some("fn main() {}".to_string()),
                    size: 13,
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        app.gists = vec![gist.clone()];
        app.gist_selected = 0;
        app.gist_detail = Some(gist);
        app.page = Page::Gists;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render gists");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("Gist工作台"));
        assert!(compact.contains("hello.rs"));

        app.local_clones = vec![crate::local::LocalClone {
            name: "demo".to_string(),
            path: dir.join("demo"),
            branch: "main".to_string(),
            remote: "https://github.com/octo/demo.git".to_string(),
            full_name: Some("octo/demo".to_string()),
            ..Default::default()
        }];
        app.local_clone_selected = 0;
        app.page = Page::LocalClones;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render local clones");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("本地克隆"));
        assert!(compact.contains("octo/demo"));
        assert!(compact.contains("检查更新"));
        let buffer = terminal.backend().buffer();
        let primary = app.theme.color("blue");
        let clone_icon = buffer
            .content()
            .iter()
            .find(|cell| cell.symbol() == icons::DOWNLOAD_DIR && cell.bg == primary)
            .expect("clone button icon");
        assert_eq!(clone_icon.fg, app.theme.on_accent());
        let enter = app
            .hitboxes
            .iter()
            .find(|hit| hit.action == Action::EnterLocalClone)
            .map(|hit| hit.rect)
            .expect("enter local clone button");
        let above = buffer
            .cell((enter.x + 1, enter.y.saturating_sub(1)))
            .expect("separator cell");
        assert_eq!(above.bg, app.theme.color("mantle"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::OpenLocalCloneBranches)
        );
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::CopyLocalClonePath)
        );
        app.local_clone_branches = vec!["main".to_string(), "dev".to_string()];
        app.local_clone_branch_loading = false;
        app.overlay = Some(Overlay::LocalBranches);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render local branch overlay");
        let text = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(text.contains("切换分支"));
        assert!(text.contains("dev"));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::SelectLocalBranch(1))
        );
        app.overlay = None;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render local clones again");
        let row = app
            .hitboxes
            .iter()
            .find(|hit| matches!(hit.action, Action::SelectLocalClone(0)))
            .map(|hit| hit.rect)
            .expect("local clone row hitbox");
        app.handle_mouse(crossterm::event::MouseEvent {
            kind: crossterm::event::MouseEventKind::Moved,
            column: row.x + 1,
            row: row.y,
            modifiers: crossterm::event::KeyModifiers::NONE,
        });
        assert_eq!(app.hover, Some(Action::SelectLocalClone(0)));
        assert!(
            app.hitboxes
                .iter()
                .any(|hit| hit.action == Action::CheckLocalClone)
        );

        app.compare_repo = Some(repo.clone());
        app.compare_base = "main".to_string();
        app.compare_head = "dev".to_string();
        app.compare_result = Some(crate::model::CompareResult {
            ahead_by: 2,
            total_commits: 2,
            commits: vec![crate::model::Commit {
                sha: "abcdef1234".to_string(),
                commit: crate::model::CommitInfo {
                    message: "feat: 测试提交".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            }],
            files: vec![crate::model::PullFile {
                filename: "src/main.rs".to_string(),
                additions: 3,
                deletions: 1,
                patch: Some("+fn main() {}".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        });
        app.page = Page::Compare;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render compare");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("分支对比"));
        assert!(compact.contains("领先2"));

        app.file_repo = Some(repo);
        app.file_path = "src/main.rs".to_string();
        app.file_branch = "main".to_string();
        app.file_view = Some(crate::model::FileContent {
            name: "main.rs".to_string(),
            path: "src/main.rs".to_string(),
            size: 20,
            content: "fn main() {\n    println!();\n}\n".to_string(),
            html_url: "https://github.com/me/demo/blob/main/src/main.rs".to_string(),
            ..Default::default()
        });
        app.page = Page::Files;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render file viewer");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("src/main.rs"));
        assert!(compact.contains("fnmain"));

        app.network_login = Some("me".to_string());
        app.network_tab = NetworkTab::Followers;
        app.network_users = vec![crate::model::User {
            login: "alice".to_string(),
            name: Some("Alice".to_string()),
            followers: 12,
            ..Default::default()
        }];
        app.page = Page::Network;
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render network");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("社交圈"));
        assert!(compact.contains("@alice"));
        assert!(!compact.contains("0粉丝"));
        app.network_details.insert("alice".to_string());
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render hydrated network");
        let compact = buffer_text(terminal.backend().buffer())
            .split_whitespace()
            .collect::<String>();
        assert!(compact.contains("12粉丝"));

        app.overlay = Some(Overlay::NewGist);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render new gist overlay");
        app.overlay = Some(Overlay::NewPull);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render new pull overlay");
        app.gist_delete = app.gists.first().cloned();
        app.overlay = Some(Overlay::DeleteGist);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render delete gist overlay");
        app.overlay = Some(Overlay::MergePr);
        terminal.clear().expect("clear terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render merge overlay");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn icons_get_theme_colors() {
        let dir = std::env::temp_dir().join(format!("gitx-icon-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = crate::config::Paths::for_test(dir.join("config"), dir.join("cache"));
        let mut app = App::settings(paths, None);
        app.settings_only = false;
        app.page = Page::Home;
        app.login = Some("octocat".to_string());
        let pink = app.theme.color("pink");
        let yellow = app.theme.color("yellow");
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40))
            .expect("test terminal");
        terminal
            .draw(|frame| draw(frame, &mut app))
            .expect("render icons");
        let buffer = terminal.backend().buffer();
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| cell.symbol() == icons::HOME && cell.fg == pink)
        );
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| cell.symbol() == icons::STAR && cell.fg == yellow)
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}





