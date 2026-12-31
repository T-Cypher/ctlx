use crate::safety::RiskLevel;
use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeId {
    #[default]
    Default,
    TokyoNight,
    Dracula,
    GruvboxDark,
    Nord,
    OneDark,
    CatppuccinMocha,
    CatppuccinMacchiato,
    CatppuccinFrappe,
    CatppuccinLatte,
}

impl ThemeId {
    pub const ALL: [ThemeId; 10] = [
        Self::Default,
        Self::TokyoNight,
        Self::Dracula,
        Self::GruvboxDark,
        Self::Nord,
        Self::OneDark,
        Self::CatppuccinMocha,
        Self::CatppuccinMacchiato,
        Self::CatppuccinFrappe,
        Self::CatppuccinLatte,
    ];

    pub fn cli_name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::TokyoNight => "tokyo-night",
            Self::Dracula => "dracula",
            Self::GruvboxDark => "gruvbox-dark",
            Self::Nord => "nord",
            Self::OneDark => "one-dark",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::CatppuccinMacchiato => "catppuccin-macchiato",
            Self::CatppuccinFrappe => "catppuccin-frappe",
            Self::CatppuccinLatte => "catppuccin-latte",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Default => "Default (Classic)",
            Self::TokyoNight => "Tokyo Night",
            Self::Dracula => "Dracula",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::Nord => "Nord",
            Self::OneDark => "One Dark",
            Self::CatppuccinMocha => "Catppuccin Mocha (Mauve)",
            Self::CatppuccinMacchiato => "Catppuccin Macchiato",
            Self::CatppuccinFrappe => "Catppuccin Frappé",
            Self::CatppuccinLatte => "Catppuccin Latte (Light)",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "default" | "classic" => Some(Self::Default),
            "tokyo-night" | "tokyonight" | "tokyo" => Some(Self::TokyoNight),
            "dracula" => Some(Self::Dracula),
            "gruvbox" | "gruvbox-dark" => Some(Self::GruvboxDark),
            "nord" => Some(Self::Nord),
            "one-dark" | "onedark" => Some(Self::OneDark),
            // Friendly alias: "mauve" maps to Mocha (Catppuccin's flagship dark flavor with Mauve accent)
            "catppuccin-mocha" | "mocha" | "catppuccin-mauve" | "mauve" | "catppuccin" => {
                Some(Self::CatppuccinMocha)
            }
            "catppuccin-macchiato" | "macchiato" => Some(Self::CatppuccinMacchiato),
            "catppuccin-frappe" | "frappe" | "catppuccin-frappé" | "frappé" => {
                Some(Self::CatppuccinFrappe)
            }
            "catppuccin-latte" | "latte" => Some(Self::CatppuccinLatte),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    pub fn theme(self) -> Theme {
        match self {
            Self::Default => Theme::default_palette(),
            Self::TokyoNight => Theme::tokyo_night(),
            Self::Dracula => Theme::dracula(),
            Self::GruvboxDark => Theme::gruvbox_dark(),
            Self::Nord => Theme::nord(),
            Self::OneDark => Theme::one_dark(),
            Self::CatppuccinMocha => Theme::catppuccin_mocha(),
            Self::CatppuccinMacchiato => Theme::catppuccin_macchiato(),
            Self::CatppuccinFrappe => Theme::catppuccin_frappe(),
            Self::CatppuccinLatte => Theme::catppuccin_latte(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub header_bg: Color,
    pub header_fg: Color,
    pub muted: Color,
    pub border: Color,
    pub border_focused: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub selection_bg: Color,
    pub selection_fg: Color,
    pub ok: Color,
    pub warn: Color,
    pub danger: Color,
    pub info: Color,
    pub on_accent: Color,
}

impl Theme {
    pub fn default_palette() -> Self {
        Self {
            bg: Color::Reset,
            fg: Color::Reset,
            header_bg: Color::Rgb(24, 30, 42),
            header_fg: Color::White,
            muted: Color::DarkGray,
            border: Color::DarkGray,
            border_focused: Color::Cyan,
            accent: Color::Cyan,
            accent_alt: Color::LightCyan,
            selection_bg: Color::Rgb(35, 55, 75),
            selection_fg: Color::White,
            ok: Color::Green,
            warn: Color::Yellow,
            danger: Color::Red,
            info: Color::Cyan,
            on_accent: Color::Black,
        }
    }

    pub fn tokyo_night() -> Self {
        Self {
            bg: Color::Rgb(26, 27, 38),       // #1a1b26
            fg: Color::Rgb(192, 202, 245),    // #c0caf5
            header_bg: Color::Rgb(22, 22, 30),// #16161e
            header_fg: Color::Rgb(192, 202, 245),
            muted: Color::Rgb(86, 95, 137),   // #565f89
            border: Color::Rgb(65, 72, 104),  // #414868
            border_focused: Color::Rgb(122, 162, 247), // #7aa2f7
            accent: Color::Rgb(122, 162, 247),// blue
            accent_alt: Color::Rgb(125, 207, 255), // cyan #7dcfff
            selection_bg: Color::Rgb(40, 52, 87), // #283457
            selection_fg: Color::Rgb(192, 202, 245),
            ok: Color::Rgb(158, 206, 106),    // #9ece6a
            warn: Color::Rgb(224, 175, 104),  // #e0af68
            danger: Color::Rgb(247, 118, 142),// #f7768e
            info: Color::Rgb(187, 154, 247),  // #bb9af7
            on_accent: Color::Rgb(22, 22, 30),
        }
    }

    pub fn dracula() -> Self {
        Self {
            bg: Color::Rgb(40, 42, 54),       // #282a36
            fg: Color::Rgb(248, 248, 242),    // #f8f8f2
            header_bg: Color::Rgb(33, 34, 44),// #21222c
            header_fg: Color::Rgb(248, 248, 242),
            muted: Color::Rgb(98, 114, 164),  // #6272a4
            border: Color::Rgb(68, 71, 90),   // #44475a
            border_focused: Color::Rgb(189, 147, 249), // #bd93f9
            accent: Color::Rgb(189, 147, 249),// purple
            accent_alt: Color::Rgb(139, 233, 253), // cyan #8be9fd
            selection_bg: Color::Rgb(68, 71, 90),
            selection_fg: Color::Rgb(248, 248, 242),
            ok: Color::Rgb(80, 250, 123),     // #50fa7b
            warn: Color::Rgb(241, 250, 140),  // #f1fa8c
            danger: Color::Rgb(255, 85, 85),  // #ff5555
            info: Color::Rgb(255, 121, 198),  // #ff79c6
            on_accent: Color::Rgb(40, 42, 54),
        }
    }

    pub fn gruvbox_dark() -> Self {
        Self {
            bg: Color::Rgb(40, 40, 40),       // #282828
            fg: Color::Rgb(235, 219, 178),    // #ebdbb2
            header_bg: Color::Rgb(29, 32, 33),// #1d2021
            header_fg: Color::Rgb(235, 219, 178),
            muted: Color::Rgb(146, 131, 116), // #928374
            border: Color::Rgb(80, 73, 69),   // #504945
            border_focused: Color::Rgb(250, 189, 47), // #fabd2f
            accent: Color::Rgb(250, 189, 47), // yellow
            accent_alt: Color::Rgb(131, 165, 152), // aqua #83a598
            selection_bg: Color::Rgb(60, 56, 54), // #3c3836
            selection_fg: Color::Rgb(235, 219, 178),
            ok: Color::Rgb(184, 187, 38),     // #b8bb26
            warn: Color::Rgb(254, 128, 25),   // #fe8019
            danger: Color::Rgb(251, 73, 52),  // #fb4934
            info: Color::Rgb(142, 192, 124),  // #8ec07c
            on_accent: Color::Rgb(29, 32, 33),
        }
    }

    pub fn nord() -> Self {
        Self {
            bg: Color::Rgb(46, 52, 64),       // #2e3440
            fg: Color::Rgb(229, 233, 240),    // #e5e9f0
            header_bg: Color::Rgb(36, 41, 51),
            header_fg: Color::Rgb(236, 239, 244),
            muted: Color::Rgb(108, 122, 146),
            border: Color::Rgb(76, 86, 106),  // #4c566a
            border_focused: Color::Rgb(136, 192, 208), // #88c0d0
            accent: Color::Rgb(136, 192, 208),// frost cyan
            accent_alt: Color::Rgb(129, 161, 193), // frost blue #81a1c1
            selection_bg: Color::Rgb(59, 66, 82), // #3b4252
            selection_fg: Color::Rgb(236, 239, 244),
            ok: Color::Rgb(163, 190, 140),    // #a3be8c
            warn: Color::Rgb(235, 203, 139),  // #ebcb8b
            danger: Color::Rgb(191, 97, 106), // #bf616a
            info: Color::Rgb(180, 142, 173),  // #b48ead
            on_accent: Color::Rgb(46, 52, 64),
        }
    }

    pub fn one_dark() -> Self {
        Self {
            bg: Color::Rgb(40, 44, 52),       // #282c34
            fg: Color::Rgb(171, 178, 191),    // #abb2bf
            header_bg: Color::Rgb(33, 37, 43),// #21252b
            header_fg: Color::Rgb(171, 178, 191),
            muted: Color::Rgb(92, 99, 112),   // #5c6370
            border: Color::Rgb(62, 68, 81),   // #3e4451
            border_focused: Color::Rgb(97, 175, 239), // #61afef
            accent: Color::Rgb(97, 175, 239), // blue
            accent_alt: Color::Rgb(86, 182, 194), // cyan #56b6c2
            selection_bg: Color::Rgb(50, 56, 66),
            selection_fg: Color::Rgb(220, 223, 228),
            ok: Color::Rgb(152, 195, 121),    // #98c379
            warn: Color::Rgb(229, 192, 123),  // #e5c07b
            danger: Color::Rgb(224, 108, 117),// #e06c75
            info: Color::Rgb(198, 120, 221),  // #c678dd
            on_accent: Color::Rgb(33, 37, 43),
        }
    }

    pub fn catppuccin_mocha() -> Self {
        Self {
            bg: Color::Rgb(30, 30, 46),       // base #1e1e2e
            fg: Color::Rgb(205, 214, 244),    // text #cdd6f4
            header_bg: Color::Rgb(24, 24, 37),// mantle #181825
            header_fg: Color::Rgb(205, 214, 244),
            muted: Color::Rgb(108, 112, 134), // overlay0 #6c7086
            border: Color::Rgb(69, 71, 90),   // surface1 #45475a
            border_focused: Color::Rgb(203, 166, 247), // mauve #cba6f7
            accent: Color::Rgb(203, 166, 247),// mauve
            accent_alt: Color::Rgb(137, 220, 235), // sky #89dceb
            selection_bg: Color::Rgb(49, 50, 68), // surface0 #313244
            selection_fg: Color::Rgb(205, 214, 244),
            ok: Color::Rgb(166, 227, 161),    // green #a6e3a1
            warn: Color::Rgb(249, 226, 175),  // yellow #f9e2af
            danger: Color::Rgb(243, 139, 168),// red #f38ba8
            info: Color::Rgb(137, 180, 250),  // blue #89b4fa
            on_accent: Color::Rgb(17, 17, 27),// crust #11111b
        }
    }

    pub fn catppuccin_macchiato() -> Self {
        Self {
            bg: Color::Rgb(36, 39, 58),       // base #24273a
            fg: Color::Rgb(202, 211, 245),    // text #cad3f5
            header_bg: Color::Rgb(30, 32, 48),// mantle #1e2030
            header_fg: Color::Rgb(202, 211, 245),
            muted: Color::Rgb(110, 115, 141), // overlay0 #6e738d
            border: Color::Rgb(73, 77, 100),  // surface1 #494d64
            border_focused: Color::Rgb(198, 160, 246), // mauve #c6a0f6
            accent: Color::Rgb(198, 160, 246),// mauve
            accent_alt: Color::Rgb(145, 215, 227), // sky #91d7e3
            selection_bg: Color::Rgb(54, 58, 79), // surface0 #363a4f
            selection_fg: Color::Rgb(202, 211, 245),
            ok: Color::Rgb(166, 218, 149),    // green #a6da95
            warn: Color::Rgb(238, 212, 159),  // yellow #eed49f
            danger: Color::Rgb(237, 135, 150),// red #ed8796
            info: Color::Rgb(138, 173, 244),  // blue #8aadf4
            on_accent: Color::Rgb(24, 25, 38),// crust #181926
        }
    }

    pub fn catppuccin_frappe() -> Self {
        Self {
            bg: Color::Rgb(48, 52, 70),       // base #303446
            fg: Color::Rgb(198, 208, 245),    // text #c6d0f5
            header_bg: Color::Rgb(41, 44, 60),// mantle #292c3c
            header_fg: Color::Rgb(198, 208, 245),
            muted: Color::Rgb(115, 121, 148), // overlay0 #737994
            border: Color::Rgb(81, 87, 109),  // surface1 #51576d
            border_focused: Color::Rgb(202, 158, 230), // mauve #ca9ee6
            accent: Color::Rgb(202, 158, 230),// mauve
            accent_alt: Color::Rgb(153, 209, 219), // sky #99d1db
            selection_bg: Color::Rgb(65, 69, 89), // surface0 #414559
            selection_fg: Color::Rgb(198, 208, 245),
            ok: Color::Rgb(166, 209, 137),    // green #a6d189
            warn: Color::Rgb(229, 200, 144),  // yellow #e5c890
            danger: Color::Rgb(231, 130, 132),// red #e78284
            info: Color::Rgb(140, 170, 238),  // blue #8caaee
            on_accent: Color::Rgb(35, 38, 52),// crust #232634
        }
    }

    pub fn catppuccin_latte() -> Self {
        Self {
            bg: Color::Rgb(239, 241, 245),    // base #eff1f5
            fg: Color::Rgb(76, 79, 105),      // text #4c4f69
            header_bg: Color::Rgb(230, 233, 239), // mantle #e6e9ef
            header_fg: Color::Rgb(76, 79, 105),
            muted: Color::Rgb(156, 160, 176), // overlay0 #9ca0b0
            border: Color::Rgb(188, 192, 204),// surface1 #bcc0cc
            border_focused: Color::Rgb(136, 57, 239), // mauve #8839ef
            accent: Color::Rgb(136, 57, 239), // mauve
            accent_alt: Color::Rgb(4, 165, 229), // sky #04a5e5
            selection_bg: Color::Rgb(204, 208, 218), // surface0 #ccd0da
            selection_fg: Color::Rgb(76, 79, 105),
            ok: Color::Rgb(64, 160, 43),      // green #40a02b
            warn: Color::Rgb(223, 142, 29),   // yellow #df8e1d
            danger: Color::Rgb(210, 15, 57),  // red #d20f39
            info: Color::Rgb(30, 102, 245),   // blue #1e66f5
            on_accent: Color::Rgb(239, 241, 245),
        }
    }

    pub fn base(&self) -> Style {
        Style::default().bg(self.bg).fg(self.fg)
    }

    pub fn border(&self) -> Style {
        Style::default().fg(self.border)
    }

    pub fn border_focused(&self) -> Style {
        Style::default().fg(self.border_focused)
    }

    pub fn header_bg(&self) -> Style {
        Style::default().bg(self.header_bg).fg(self.header_fg)
    }

    pub fn tab_active(&self) -> Style {
        Style::default()
            .fg(self.on_accent)
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn tab_inactive(&self) -> Style {
        Style::default().fg(self.fg)
    }

    pub fn tab_missing(&self) -> Style {
        Style::default()
            .fg(self.muted)
            .add_modifier(Modifier::CROSSED_OUT)
    }

    pub fn selected_row(&self) -> Style {
        Style::default()
            .bg(self.selection_bg)
            .fg(self.selection_fg)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_readonly(&self) -> Style {
        Style::default()
            .fg(self.on_accent)
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_dry_run(&self) -> Style {
        Style::default()
            .fg(self.on_accent)
            .bg(self.warn)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_write(&self) -> Style {
        Style::default()
            .fg(self.on_accent)
            .bg(self.danger)
            .add_modifier(Modifier::BOLD)
    }

    pub fn risk(&self, risk: RiskLevel) -> Style {
        let color = match risk {
            RiskLevel::Read => self.ok,
            RiskLevel::Mutating => self.warn,
            RiskLevel::Critical => self.danger,
        };
        Style::default().fg(color).add_modifier(Modifier::BOLD)
    }

    pub fn unit_active(&self, active: &str) -> Style {
        match active {
            "active" => Style::default().fg(self.ok),
            "activating" | "reloading" | "deactivating" => Style::default().fg(self.warn),
            "failed" => Style::default()
                .fg(self.danger)
                .add_modifier(Modifier::BOLD),
            _ => Style::default().fg(self.muted),
        }
    }

    pub fn journal_priority(&self, priority: u8) -> Style {
        match priority {
            0..=3 => Style::default()
                .fg(self.danger)
                .add_modifier(Modifier::BOLD),
            4 => Style::default().fg(self.warn),
            5 => Style::default().fg(self.info),
            6 => Style::default().fg(self.ok),
            _ => Style::default().fg(self.muted),
        }
    }

    pub fn muted(&self) -> Style {
        Style::default().fg(self.muted)
    }

    pub fn cmd_preview(&self) -> Style {
        Style::default().fg(self.accent_alt)
    }

    pub fn key_hint(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn table_header(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_theme_names_and_catppuccin_aliases() {
        assert_eq!(ThemeId::from_name("tokyo-night"), Some(ThemeId::TokyoNight));
        assert_eq!(ThemeId::from_name("Dracula"), Some(ThemeId::Dracula));
        assert_eq!(ThemeId::from_name("gruvbox"), Some(ThemeId::GruvboxDark));
        assert_eq!(ThemeId::from_name("nord"), Some(ThemeId::Nord));
        assert_eq!(ThemeId::from_name("onedark"), Some(ThemeId::OneDark));
        assert_eq!(ThemeId::from_name("mauve"), Some(ThemeId::CatppuccinMocha));
        assert_eq!(
            ThemeId::from_name("catppuccin-mocha"),
            Some(ThemeId::CatppuccinMocha)
        );
        assert_eq!(
            ThemeId::from_name("macchiato"),
            Some(ThemeId::CatppuccinMacchiato)
        );
        assert_eq!(
            ThemeId::from_name("frappe"),
            Some(ThemeId::CatppuccinFrappe)
        );
        assert_eq!(ThemeId::from_name("latte"), Some(ThemeId::CatppuccinLatte));
        assert_eq!(ThemeId::from_name("nonexistent"), None);
    }
}
