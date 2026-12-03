use crate::icons;
use crate::theme::Theme;
use ratatui::style::Color;

pub fn colorize_icons(buffer: &mut ratatui::buffer::Buffer, theme: &Theme) {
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
        || symbol == icons::CAT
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Paths;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    #[test]
    fn colorizes_nerd_font_cells() {
        let base = std::env::temp_dir().join(format!("gxt-chrome-{}", std::process::id()));
        let paths = Paths::for_test(base.clone(), base.join("cache"));
        let theme = Theme::load(&paths, "mocha");
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
        buffer.cell_mut((0, 0)).unwrap().set_symbol(icons::STAR);
        buffer.cell_mut((1, 0)).unwrap().set_symbol(icons::BRANCH);
        colorize_icons(&mut buffer, &theme);
        assert_eq!(buffer.cell((0, 0)).unwrap().fg, theme.color("yellow"));
        assert_eq!(buffer.cell((1, 0)).unwrap().fg, theme.color("lavender"));
    }
}
