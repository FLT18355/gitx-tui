//! 给 gxc 的小刷子喵~只用 ANSI，不额外拉依赖啦~
use std::env;
use std::io::IsTerminal;

// Catppuccin Mocha 的常用色，和 TUI 一套配色喵~
pub const TEXT: &str = "\x1b[38;2;205;214;244m";
pub const SUBTEXT: &str = "\x1b[38;2;166;173;200m";
pub const OVERLAY: &str = "\x1b[38;2;108;112;134m";
pub const LAVENDER: &str = "\x1b[38;2;180;190;254m";
pub const MAUVE: &str = "\x1b[38;2;203;166;247m";
pub const PURPLE: &str = "\x1b[38;2;203;166;247m";
pub const GREEN: &str = "\x1b[38;2;166;227;161m";
pub const BLUE: &str = "\x1b[38;2;137;180;250m";
pub const YELLOW: &str = "\x1b[38;2;249;226;175m";
pub const PEACH: &str = "\x1b[38;2;250;179;135m";
pub const RED: &str = "\x1b[38;2;243;139;168m";

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";

#[derive(Clone, Copy)]
pub struct Paint {
    on: bool,
}

impl Paint {
    pub fn auto() -> Self {
        let no_color = env::var_os("NO_COLOR").is_some();
        let dumb = env::var("TERM").is_ok_and(|term| term == "dumb");
        Self {
            on: std::io::stdout().is_terminal()
                && !no_color
                && !dumb
                && !crate::output::no_color(),
        }
    }

    fn wrap(self, prefix: &str, text: &str) -> String {
        if self.on {
            format!("{prefix}{text}{RESET}")
        } else {
            text.to_string()
        }
    }

    pub fn fg(self, color: &str, text: &str) -> String {
        self.wrap(color, text)
    }

    pub fn bold(self, text: &str) -> String {
        self.wrap(BOLD, text)
    }

    pub fn dim(self, text: &str) -> String {
        self.wrap(DIM, text)
    }
}
