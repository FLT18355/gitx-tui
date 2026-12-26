mod api;
mod app;
mod archive;
mod cache;
mod cli;
mod commands;
mod config;
mod format;
mod icons;
mod local;
mod local_git;
mod local_ops;
mod model;
mod paint;
mod theme;
mod ui;

use anyhow::Result;
use app::App;
use cli::Command;
use config::Paths;
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEventKind,
};
use crossterm::execute;
use std::io;
use std::panic;
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let command = match command {
        Command::Help { topic } => {
            cli::print_help(topic.as_deref());
            return Ok(());
        }
        Command::Version => {
            cli::print_version();
            return Ok(());
        }
        Command::Status { path } => return finish(commands::status(&path)),
        Command::Log { path, limit } => return finish(commands::log(&path, limit)),
        Command::Tags { path } => return finish(commands::tags(&path)),
        Command::RemoteTags { repo, limit } => {
            return finish(commands::remote_tags(&repo, limit));
        }
        Command::Push { path } => return finish(commands::push(&path)),
        Command::Add { paths } => return finish(commands::add(&paths)),
        Command::Commit {
            message,
            all,
            amend,
            allow_empty,
            paths,
        } => {
            return finish(commands::commit(
                message.as_deref(),
                all,
                amend,
                allow_empty,
                &paths,
            ));
        }
        Command::Pull { path, rebase } => return finish(commands::pull(&path, rebase)),
        Command::Fetch { path, prune } => return finish(commands::fetch(&path, prune)),
        Command::TagNew { name, message } => {
            return finish(commands::tag_new(&name, message.as_deref()));
        }
        Command::TagDelete { name } => return finish(commands::tag_delete(&name)),
        Command::TagPush { name } => return finish(commands::tag_push(name.as_deref())),
        Command::Config { action } => {
            return finish(commands::config(action));
        }
        Command::Commits { repo, limit } => return finish(commands::remote_commits(&repo, limit)),
        Command::Branches { repo } => return finish(commands::remote_branches(&repo)),
        Command::Info { repo } => return finish(commands::repo_info(&repo)),
        Command::Releases { repo, limit } => {
            return finish(commands::repo_releases(&repo, limit));
        }
        Command::Issues { repo, limit, state } => {
            return finish(commands::repo_issues(&repo, limit, state));
        }
        Command::Pulls { repo, limit, state } => {
            return finish(commands::repo_pulls(&repo, limit, state));
        }
        Command::Issue { repo, number, limit } => {
            return finish(commands::issue_view(&repo, number, limit, false));
        }
        Command::Pr { repo, number, limit } => {
            return finish(commands::issue_view(&repo, number, limit, true));
        }
        Command::Readme { repo } => return finish(commands::repo_readme(&repo)),
        Command::Clone { repo, dir } => {
            return finish(commands::clone(&repo, dir.as_deref()));
        }
        Command::Switch { branch, path } => {
            return finish(commands::switch_branch(&path, &branch));
        }
        Command::Cache { action } => return finish(commands::cache(action)),
        Command::Doctor => return finish(commands::doctor()),
        command @ (Command::Github { .. }
        | Command::Settings { .. }
        | Command::Open { .. }
        | Command::Search { .. }) => command,
    };

    let paths = Paths::discover();
    let mut terminal = ratatui::init();
    let _ = execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    install_panic_hook();

    let (result, exit_dir) = match command {
        Command::Github { theme } => {
            let mut app = App::new(paths, theme);
            let result = run(&mut terminal, &mut app);
            (result, app.exit_dir.take())
        }
        Command::Settings { theme } => {
            let mut app = App::settings(paths, theme);
            let result = run(&mut terminal, &mut app);
            (result, app.exit_dir.take())
        }
        Command::Open { repo, theme } => {
            let mut app = App::new(paths, theme);
            app.open_repo_by_name(&repo);
            let result = run(&mut terminal, &mut app);
            (result, app.exit_dir.take())
        }
        Command::Search { query, theme } => {
            let mut app = App::new(paths, theme);
            app.open_search(query);
            let result = run(&mut terminal, &mut app);
            (result, app.exit_dir.take())
        }
        _ => unreachable!(),
    };

    let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    if let Some(dir) = exit_dir {
        enter_directory(&dir);
    }
    result
}

fn enter_directory(dir: &std::path::Path) {
    let shell = std::env::var_os("SHELL")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("COMSPEC"))
        .unwrap_or_else(|| if cfg!(windows) { "cmd.exe" } else { "sh" }.into());
    if let Err(error) = std::process::Command::new(shell).current_dir(dir).status() {
        eprintln!("进不去目录 {}：{error}", dir.display());
    }
}

fn finish(result: Result<(), String>) -> Result<()> {
    match result {
        Ok(()) => Ok(()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let mut dirty = true;
    let mut was_animating = false;
    let mut last_clock = Instant::now();
    loop {
        // 只在画面真的变了才重绘，省得空转烧 CPU 喵~
        let animating = app.needs_animation();
        app.tick();
        if app.drain_messages() {
            dirty = true;
        }
        if animating || (was_animating && !animating) {
            dirty = true;
        }
        was_animating = animating;
        if last_clock.elapsed() >= Duration::from_secs(1) {
            dirty = true;
            last_clock = Instant::now();
        }
        if dirty {
            terminal.draw(|frame| ui::draw(frame, app))?;
            dirty = false;
        }
        if app.should_quit {
            break;
        }
        if event::poll(Duration::from_millis(100))? {
            dirty = true;
            loop {
                match event::read()? {
                    Event::Key(key) => {
                        if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat {
                            app.handle_key(key);
                        }
                    }
                    Event::Mouse(mouse) => app.handle_mouse(mouse),
                    Event::Paste(text) => app.handle_paste(&text),
                    Event::Resize(_, _) => {}
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    Ok(())
}

fn install_panic_hook() {
    let hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
        ratatui::restore();
        hook(info);
    }));
}
