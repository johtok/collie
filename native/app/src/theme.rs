//! Collie v10 appearance modes and paired Dark/Light minimalist theme families.

use makepad_widgets::{Vec4f, vec4};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearanceMode {
    System,
    Dark,
    Light,
}

#[allow(dead_code)]
impl AppearanceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    Pi,
    Gruvbox,
    Catppuccin,
    Solarized,
    Tokyo,
    Amber,
    Swiss,
}

#[allow(dead_code)]
impl ThemeId {
    pub const ALL: [Self; 7] = [
        Self::Pi,
        Self::Gruvbox,
        Self::Catppuccin,
        Self::Solarized,
        Self::Tokyo,
        Self::Amber,
        Self::Swiss,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Pi => "pi",
            Self::Gruvbox => "gruvbox",
            Self::Catppuccin => "catppuccin",
            Self::Solarized => "solarized",
            Self::Tokyo => "tokyo",
            Self::Amber => "amber",
            Self::Swiss => "swiss",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "pi" => Some(Self::Pi),
            "gruvbox" => Some(Self::Gruvbox),
            "catppuccin" => Some(Self::Catppuccin),
            "solarized" => Some(Self::Solarized),
            "tokyo" => Some(Self::Tokyo),
            "amber" => Some(Self::Amber),
            "swiss" => Some(Self::Swiss),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pi => "Pi / Ink",
            Self::Gruvbox => "Gruvbox",
            Self::Catppuccin => "Catppuccin",
            Self::Solarized => "Solarized",
            Self::Tokyo => "Tokyo Night",
            Self::Amber => "Amber CRT",
            Self::Swiss => "Swiss Graphite",
        }
    }

    pub fn has_light(self) -> bool {
        !matches!(self, Self::Amber | Self::Swiss)
    }

    pub fn mode_badge(self) -> &'static str {
        if self.has_light() {
            "dark+light"
        } else {
            "dark only"
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Pi => "OLED pure black / warm paper.",
            Self::Gruvbox => "Retro warm dark & light paper.",
            Self::Catppuccin => "Mocha dark + Latte light.",
            Self::Solarized => "Precision teal dark + cream light.",
            Self::Tokyo => "Night indigo + Day crisp light.",
            Self::Amber => "Dark-only warm phosphor night mode.",
            Self::Swiss => "Dark-only Braun graphite + vermilion.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Vec4f,
    pub term_bg: Vec4f,
    pub surface: Vec4f,
    pub surface2: Vec4f,
    pub surface3: Vec4f,
    pub border: Vec4f,
    pub border_hi: Vec4f,
    pub text: Vec4f,
    pub muted: Vec4f,
    pub accent: Vec4f,
    pub accent_fg: Vec4f,
    pub working: Vec4f,
    pub blocked: Vec4f,
    pub done: Vec4f,
    pub idle: Vec4f,
    pub danger: Vec4f,
}

impl Palette {
    pub fn is_dark(&self) -> bool {
        self.bg.x + self.bg.y + self.bg.z < 1.5
    }
}

const fn hex(rgb: u32) -> Vec4f {
    vec4(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
        1.0,
    )
}

pub fn resolve_palette(theme: ThemeId, mode: AppearanceMode, system_is_dark: bool) -> Palette {
    let want_light = match mode {
        AppearanceMode::System => !system_is_dark,
        AppearanceMode::Dark => false,
        AppearanceMode::Light => true,
    };
    let use_light = want_light && theme.has_light();
    match (theme, use_light) {
        (ThemeId::Pi, false) => Palette {
            bg: hex(0x000000),
            term_bg: hex(0x000000),
            surface: hex(0x080809),
            surface2: hex(0x111214),
            surface3: hex(0x1b1d21),
            border: hex(0x1e2024),
            border_hi: hex(0x363a42),
            text: hex(0xe6e8ec),
            muted: hex(0x7b8089),
            accent: hex(0xe6e8ec),
            accent_fg: hex(0x000000),
            working: hex(0x38bdf8),
            blocked: hex(0xf59e0b),
            done: hex(0x34d399),
            idle: hex(0x525760),
            danger: hex(0xef4444),
        },
        (ThemeId::Pi, true) => Palette {
            bg: hex(0xf5f4ef),
            term_bg: hex(0xfaf9f5),
            surface: hex(0xefede6),
            surface2: hex(0xe6e3da),
            surface3: hex(0xd8d4c8),
            border: hex(0xd2cec2),
            border_hi: hex(0xa8a396),
            text: hex(0x151513),
            muted: hex(0x66635b),
            accent: hex(0x151513),
            accent_fg: hex(0xfaf9f5),
            working: hex(0x0284c7),
            blocked: hex(0xd97706),
            done: hex(0x15803d),
            idle: hex(0x8a867c),
            danger: hex(0xdc2626),
        },
        (ThemeId::Gruvbox, false) => Palette {
            bg: hex(0x1d2021),
            term_bg: hex(0x1d2021),
            surface: hex(0x282828),
            surface2: hex(0x32302f),
            surface3: hex(0x3c3836),
            border: hex(0x3c3836),
            border_hi: hex(0x504945),
            text: hex(0xebdbb2),
            muted: hex(0xa89984),
            accent: hex(0xfabd2f),
            accent_fg: hex(0x1d2021),
            working: hex(0x83a598),
            blocked: hex(0xfe8019),
            done: hex(0xb8bb26),
            idle: hex(0x665c54),
            danger: hex(0xfb4934),
        },
        (ThemeId::Gruvbox, true) => Palette {
            bg: hex(0xfbf1c7),
            term_bg: hex(0xf9f5d7),
            surface: hex(0xf2e5bc),
            surface2: hex(0xebdbb2),
            surface3: hex(0xd5c4a1),
            border: hex(0xd5c4a1),
            border_hi: hex(0xbdae93),
            text: hex(0x3c3836),
            muted: hex(0x7c6f64),
            accent: hex(0xb57614),
            accent_fg: hex(0xfbf1c7),
            working: hex(0x076678),
            blocked: hex(0xaf3a03),
            done: hex(0x79740e),
            idle: hex(0x928374),
            danger: hex(0xcc241d),
        },
        (ThemeId::Catppuccin, false) => Palette {
            bg: hex(0x181825),
            term_bg: hex(0x11111b),
            surface: hex(0x1e1e2e),
            surface2: hex(0x262637),
            surface3: hex(0x313244),
            border: hex(0x313244),
            border_hi: hex(0x45475a),
            text: hex(0xcdd6f4),
            muted: hex(0x9399b2),
            accent: hex(0x89b4fa),
            accent_fg: hex(0x11111b),
            working: hex(0x89dceb),
            blocked: hex(0xf9e2af),
            done: hex(0xa6e3a1),
            idle: hex(0x6c7086),
            danger: hex(0xf38ba8),
        },
        (ThemeId::Catppuccin, true) => Palette {
            bg: hex(0xeff1f5),
            term_bg: hex(0xeff1f5),
            surface: hex(0xe6e9ef),
            surface2: hex(0xdce0e8),
            surface3: hex(0xccd0da),
            border: hex(0xccd0da),
            border_hi: hex(0xbcc0cc),
            text: hex(0x4c4f69),
            muted: hex(0x6c6f85),
            accent: hex(0x1e66f5),
            accent_fg: hex(0xeff1f5),
            working: hex(0x04a5e5),
            blocked: hex(0xdf8e1d),
            done: hex(0x40a02b),
            idle: hex(0x8c8fa1),
            danger: hex(0xd20f39),
        },
        (ThemeId::Solarized, false) => Palette {
            bg: hex(0x002b36),
            term_bg: hex(0x002b36),
            surface: hex(0x073642),
            surface2: hex(0x0c404e),
            surface3: hex(0x134c5c),
            border: hex(0x134c5c),
            border_hi: hex(0x2a6373),
            text: hex(0xeee8d5),
            muted: hex(0x839496),
            accent: hex(0x2aa198),
            accent_fg: hex(0x002b36),
            working: hex(0x268bd2),
            blocked: hex(0xcb4b16),
            done: hex(0x859900),
            idle: hex(0x586e75),
            danger: hex(0xdc322f),
        },
        (ThemeId::Solarized, true) => Palette {
            bg: hex(0xfdf6e3),
            term_bg: hex(0xfdf6e3),
            surface: hex(0xeee8d5),
            surface2: hex(0xe4decb),
            surface3: hex(0xd8d2be),
            border: hex(0xd8d2be),
            border_hi: hex(0xb5b09c),
            text: hex(0x073642),
            muted: hex(0x657b83),
            accent: hex(0x268bd2),
            accent_fg: hex(0xfdf6e3),
            working: hex(0x2aa198),
            blocked: hex(0xcb4b16),
            done: hex(0x859900),
            idle: hex(0x93a1a1),
            danger: hex(0xdc322f),
        },
        (ThemeId::Tokyo, false) => Palette {
            bg: hex(0x16161e),
            term_bg: hex(0x1a1b26),
            surface: hex(0x1f2335),
            surface2: hex(0x24283b),
            surface3: hex(0x2f3549),
            border: hex(0x292e42),
            border_hi: hex(0x414868),
            text: hex(0xc0caf5),
            muted: hex(0x787c99),
            accent: hex(0x7aa2f7),
            accent_fg: hex(0x16161e),
            working: hex(0x7dcfff),
            blocked: hex(0xe0af68),
            done: hex(0x9ece6a),
            idle: hex(0x565f89),
            danger: hex(0xf7768e),
        },
        (ThemeId::Tokyo, true) => Palette {
            bg: hex(0xe1e2e7),
            term_bg: hex(0xe6e7ed),
            surface: hex(0xd5d6db),
            surface2: hex(0xcbccd1),
            surface3: hex(0xbfc1c8),
            border: hex(0xc4c6cd),
            border_hi: hex(0x9699a3),
            text: hex(0x343b58),
            muted: hex(0x6172b0),
            accent: hex(0x2e7de9),
            accent_fg: hex(0xe6e7ed),
            working: hex(0x007197),
            blocked: hex(0x8c6c3e),
            done: hex(0x587539),
            idle: hex(0x8990b3),
            danger: hex(0xf52a65),
        },
        (ThemeId::Amber, _) => Palette {
            bg: hex(0x0c0b09),
            term_bg: hex(0x0a0907),
            surface: hex(0x13110e),
            surface2: hex(0x1b1813),
            surface3: hex(0x26211a),
            border: hex(0x26211a),
            border_hi: hex(0x3f3629),
            text: hex(0xece3d3),
            muted: hex(0x8f826d),
            accent: hex(0xf59e0b),
            accent_fg: hex(0x0c0b09),
            working: hex(0xeab308),
            blocked: hex(0xfb923c),
            done: hex(0x84cc16),
            idle: hex(0x6b6152),
            danger: hex(0xef4444),
        },
        (ThemeId::Swiss, _) => Palette {
            bg: hex(0x111214),
            term_bg: hex(0x0d0e10),
            surface: hex(0x16181b),
            surface2: hex(0x1e2025),
            surface3: hex(0x282b32),
            border: hex(0x25282e),
            border_hi: hex(0x3b404a),
            text: hex(0xf0f2f5),
            muted: hex(0x808691),
            accent: hex(0xff5722),
            accent_fg: hex(0xffffff),
            working: hex(0x60a5fa),
            blocked: hex(0xff5722),
            done: hex(0x22c55e),
            idle: hex(0x646a74),
            danger: hex(0xef4444),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_themes_switch_light_and_dark_while_dark_only_stays_dark() {
        let pi_dark = resolve_palette(ThemeId::Pi, AppearanceMode::Dark, false);
        let pi_light = resolve_palette(ThemeId::Pi, AppearanceMode::Light, true);
        assert_ne!(pi_dark.bg, pi_light.bg);
        assert_eq!(pi_dark.bg, hex(0x000000));
        assert_eq!(pi_light.bg, hex(0xf5f4ef));

        let amber_dark = resolve_palette(ThemeId::Amber, AppearanceMode::Dark, true);
        let amber_light_req = resolve_palette(ThemeId::Amber, AppearanceMode::Light, false);
        assert_eq!(amber_dark.bg, amber_light_req.bg);
    }

    #[test]
    fn system_mode_tracks_host_preference() {
        let sys_dark = resolve_palette(ThemeId::Gruvbox, AppearanceMode::System, true);
        let sys_light = resolve_palette(ThemeId::Gruvbox, AppearanceMode::System, false);
        assert_eq!(sys_dark.bg, hex(0x1d2021));
        assert_eq!(sys_light.bg, hex(0xfbf1c7));
    }
}
