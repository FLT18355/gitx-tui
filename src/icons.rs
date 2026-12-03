pub const GITHUB: &str = "\u{f09b}";
pub const REPO: &str = "\u{f07b}";
pub const STAR: &str = "\u{f005}";
pub const SEARCH: &str = "\u{f002}";
pub const SETTINGS: &str = "\u{f013}";
pub const USER: &str = "\u{f007}";
pub const LOCK: &str = "\u{f023}";
pub const GLOBE: &str = "\u{f0ac}";
pub const FORK: &str = "\u{f126}";
pub const ISSUE: &str = "\u{f188}";
pub const CLOCK: &str = "\u{f017}";
pub const TAG: &str = "\u{f02b}";
pub const DOWNLOAD: &str = "\u{f019}";
pub const COPY: &str = "\u{f0c5}";
pub const EXTERNAL: &str = "\u{f08e}";
pub const REFRESH: &str = "\u{f021}";
pub const TRASH: &str = "\u{f1f8}";
pub const SAVE: &str = "\u{f0c7}";
pub const NETWORK: &str = "\u{f1eb}";
pub const DATABASE: &str = "\u{f1c0}";
pub const CODE: &str = "\u{f121}";
pub const PALETTE: &str = "\u{f1fc}";
pub const BACK: &str = "\u{f060}";
pub const CHECK: &str = "\u{f00c}";
pub const WARNING: &str = "\u{f071}";
pub const INFO: &str = "\u{f05a}";
pub const ARCHIVE: &str = "\u{f1c6}";
pub const TERMINAL: &str = "\u{f120}";
pub const LICENSE: &str = "\u{f24e}";
pub const BRANCH: &str = "\u{f126}";
pub const EYE: &str = "\u{f06e}";
pub const BELL: &str = "\u{f0f3}";
pub const COMMENT: &str = "\u{f075}";
pub const CHECK_CIRCLE: &str = "\u{f058}";
pub const X_CIRCLE: &str = "\u{f057}";

pub fn label(icon: &str, text: &str) -> String {
    format!("{icon} {text}")
}
pub const FILE: &str = "\u{f15b}";
pub const FOLDER_OPEN: &str = "\u{f07c}";
pub const BOOK: &str = "\u{f02d}";
pub const IMAGE: &str = "\u{f03e}";
pub const CHECK_SQUARE: &str = "\u{f14a}";
pub const SQUARE: &str = "\u{f096}";
pub const STAR_EMPTY: &str = "\u{f006}";
pub const COGS: &str = "\u{f085}";
pub const PLAY: &str = "\u{f04b}";
pub const PULL: &str = "\u{f126}";
pub const DOWNLOAD_DIR: &str = "\u{f07c}";
pub const CODE_FILE: &str = "\u{f1c9}";
pub const FLAME: &str = "\u{f06d}";
pub const EXPAND: &str = "\u{f0b2}";
pub const COMMIT: &str = "\u{f1d8}";
pub const HOME: &str = "\u{f015}";
pub const CHART: &str = "\u{f080}";
pub const PIN: &str = "\u{f08d}";
pub const COMMAND: &str = "\u{f120}";
pub const RANDOM: &str = "\u{f074}";
pub const THEME: &str = "\u{f1fc}";
/// f890 在旧 Nerd Font 里没有，退回通用星形避免豆腐块喵~
pub const SPARKLE: &str = STAR;
pub const CHEVRON_LEFT: &str = "\u{f053}";
pub const CHEVRON_RIGHT: &str = "\u{f054}";
/// Font Awesome 的小猫，替换旧版加拿大音节猫脸，避免字体缺字变豆腐块喵~
pub const CAT: &str = "\u{f6be}";

/// GitHub 语言名 → Nerd Font devicon。没收录的语言返回 None，界面会退回文字喵~
pub fn language(name: &str) -> Option<&'static str> {
    let icon = match name {
        "Rust" => "\u{e7a8}",
        "Python" => "\u{e73c}",
        "JavaScript" => "\u{e781}",
        "TypeScript" => "\u{e628}",
        "Go" => "\u{e627}",
        "Java" => "\u{e738}",
        "C" => "\u{e61e}",
        "C++" => "\u{e7a3}",
        "C#" => "\u{e7b2}",
        "F#" => "\u{e7a7}",
        "HTML" => "\u{e736}",
        "CSS" => "\u{e749}",
        "SCSS" | "Sass" => "\u{e74b}",
        "Less" => "\u{e758}",
        "Ruby" => "\u{e739}",
        "PHP" => "\u{e73d}",
        "Swift" => "\u{e755}",
        "Kotlin" => "\u{e81b}",
        "Scala" => "\u{e737}",
        "Dart" => "\u{e798}",
        "Elixir" => "\u{e7cd}",
        "Erlang" => "\u{e7b1}",
        "Clojure" => "\u{e768}",
        "Haskell" => "\u{e777}",
        "Lua" => "\u{e826}",
        "Perl" => "\u{e769}",
        "R" => "\u{e881}",
        "MATLAB" => "\u{e82a}",
        "Julia" => "\u{e80d}",
        "Nim" => "\u{e841}",
        "OCaml" => "\u{e84e}",
        "Crystal" => "\u{e7ac}",
        "Elm" => "\u{e7ce}",
        "Fortran" => "\u{e7de}",
        "Groovy" => "\u{e775}",
        "Solidity" => "\u{e8a6}",
        "Zig" => "\u{e8ef}",
        "Nix" => "\u{e843}",
        "Vue" => "\u{e8dc}",
        "Svelte" => "\u{e8b7}",
        "Astro" => "\u{e6b3}",
        "GDScript" => "\u{e7ee}",
        "PowerShell" => "\u{e86c}",
        "Shell" | "Bash" => "\u{e691}",
        "Zsh" => "\u{e6b9}",
        "Fish" => "\u{ee41}",
        "Dockerfile" => "\u{e7b0}",
        "Makefile" => "\u{e673}",
        "CMake" => "\u{e794}",
        "WebAssembly" => "\u{e8e0}",
        "Jupyter Notebook" => "\u{e80f}",
        "TeX" => "\u{e8be}",
        "Markdown" | "MDX" => "\u{e73e}",
        "JSON" => "\u{e80b}",
        "YAML" => "\u{e8eb}",
        "TOML" => "\u{e6b2}",
        "XML" => "\u{e8ea}",
        "Vim Script" => "\u{e7c5}",
        "Emacs Lisp" => "\u{e7cf}",
        "Objective-C" | "Objective-C++" => "\u{e84d}",
        "Visual Basic .NET" => "\u{e8d5}",
        "SQL" => "\u{e706}",
        "PLpgSQL" => "\u{e76e}",
        "TSQL" => "\u{e82e}",
        "Terraform" | "HCL" => "\u{e8bd}",
        "Racket" => "\u{e93a}",
        "CoffeeScript" => "\u{e751}",
        "Batchfile" => "\u{e62a}",
        _ => return None,
    };
    Some(icon)
}

/// 图标模式下返回「图标 语言名」，图标缺失或关闭时退回文字喵~
pub fn language_label(name: &str, icons: bool) -> String {
    match if icons { language(name) } else { None } {
        Some(icon) => format!("{icon} {name}"),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_icons_fall_back_to_text() {
        assert_eq!(language("Rust"), Some("\u{e7a8}"));
        assert_eq!(language("Brainfuck"), None);
        assert_eq!(language_label("Rust", true), "\u{e7a8} Rust");
        assert_eq!(language_label("Rust", false), "Rust");
        assert_eq!(language_label("未知语言", true), "未知语言");
    }
}
