//! Built-in colour themes. Every colour is fully opaque.
use iced::{theme::Palette, Color};

/// Syntax token categories used by the built-in highlighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    String,
    Comment,
    Number,
    Function,
    Type,
    Macro,
    Constant,
    Operator,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    pub name: &'static str,
    pub dark: bool,
    pub bg: Color,
    pub panel: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub line: Color,
    pub sel: Color,
    pub border: Color,
    pub gutter_bg: Color,
    pub gutter_text: Color,
    pub gutter_active: Color,
    pub keyword: Color,
    pub string: Color,
    pub comment: Color,
    pub number: Color,
    pub function: Color,
    pub type_name: Color,
    pub macro_: Color,
    pub constant: Color,
    pub operator: Color,
}

const fn hex(v: u32) -> Color {
    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

macro_rules! skin {
    ($n:literal, $dark:literal, $($c:literal),+) => { skin!(@ $n, $dark, $(hex($c)),+) };
    (@ $n:literal, $dark:literal, $bg:expr, $p:expr, $t:expr, $d:expr, $a:expr, $l:expr, $s:expr,
     $b:expr, $gb:expr, $gt:expr, $ga:expr, $kw:expr, $st:expr, $cm:expr, $nu:expr, $fu:expr, $ty:expr, $ma:expr, $co:expr, $op:expr) => {
        Skin {
            name: $n, dark: $dark, bg: $bg, panel: $p, text: $t, dim: $d, accent: $a, line: $l, sel: $s,
            border: $b, gutter_bg: $gb, gutter_text: $gt, gutter_active: $ga,
            keyword: $kw, string: $st, comment: $cm, number: $nu, function: $fu,
            type_name: $ty, macro_: $ma, constant: $co, operator: $op,
        }
    };
}

//                 name            dark  bg        panel     text      dim       accent    line      sel       border    gutterbg  guttertxt gutteract keyword   string    comment   number    function  type      macro     constant  operator
pub static SKINS: [Skin; 12] = [
    skin!("Infinity Dark", true,  0x0f131a, 0x171c26, 0xe6ecf7, 0x7f8ca3, 0x7aa2f7, 0x171e2c, 0x2c4676, 0x283246, 0x111621, 0x56627a, 0xc0cfe8, 0xc792ea, 0xa5d6a7, 0x5c6a82, 0xf78c6c, 0x82aaff, 0xffcb6b, 0xf07178, 0xff9e64, 0x89ddff),
    skin!("Infinity Light", false, 0xf9f9f9, 0xffffff, 0x1b1b1b, 0x606060, 0x0067c0, 0xf0f0f0, 0xcce4f7, 0xdcdcdc, 0xf2f2f2, 0x707070, 0x1b1b1b, 0x800080, 0x008000, 0x707070, 0x098658, 0x005cc5, 0xa31515, 0xd73a49, 0xe36209, 0x005cc5),
    skin!("Slate Dark",    true,  0x1b1f26, 0x252a33, 0xe6e9ef, 0x8b93a3, 0x6cb6ff, 0x252b35, 0x31507a, 0x333c4b, 0x1d222b, 0x6b7487, 0xd0d8e6, 0xcba6f7, 0xa6d189, 0x6c7a91, 0xf5a65d, 0x7aa2f7, 0xe0af68, 0xf7768e, 0xff9e64, 0x7dcfff),
    skin!("Nord",          true,  0x2e3440, 0x3b4252, 0xeceff4, 0xa3adc2, 0x88c0d0, 0x373e4c, 0x4c6282, 0x4c566a, 0x2b313c, 0x7b88a1, 0xd8dee9, 0x81a1c1, 0xa3be8c, 0x7b88a1, 0xb48ead, 0x88c0d0, 0x8fbcbb, 0xd08770, 0xd08770, 0x81a1c1),
    skin!("One Dark",      true,  0x282c34, 0x21252b, 0xabb2bf, 0x5c6370, 0x61afef, 0x2c313a, 0x3e4451, 0x3a404c, 0x21252b, 0x5c6370, 0xd7dae0, 0xc678dd, 0x98c379, 0x5c6370, 0xd19a66, 0x61afef, 0xe5c07b, 0xe06c75, 0xd19a66, 0x56b6c2),
    skin!("Monokai",       true,  0x272822, 0x1e1f1c, 0xf8f8f2, 0x8a8978, 0x66d9ef, 0x32332c, 0x49483e, 0x3e3d35, 0x1e1f1c, 0x8a8978, 0xf8f8f2, 0xf92672, 0xe6db74, 0x75715e, 0xae81ff, 0xa6e22e, 0x66d9ef, 0xf92672, 0xae81ff, 0xf92672),
    skin!("Gruvbox Dark",  true,  0x282828, 0x1d2021, 0xebdbb2, 0x928374, 0x83a598, 0x32302f, 0x504945, 0x3c3836, 0x1d2021, 0x928374, 0xfabd2f, 0xfb4934, 0xb8bb26, 0x928374, 0xd3869b, 0x8ec07c, 0xfabd2f, 0xfe8019, 0xd3869b, 0x83a598),
    skin!("Tokyo Night",   true,  0x1a1b26, 0x16161e, 0xc0caf5, 0x565f89, 0x7aa2f7, 0x292e42, 0x3d59a1, 0x2a2f45, 0x16161e, 0x565f89, 0xc0caf5, 0xbb9af7, 0x9ece6a, 0x565f89, 0xff9e64, 0x7aa2f7, 0x2ac3de, 0xf7768e, 0xff9e64, 0x89ddff),
    skin!("GitHub Light",  false, 0xffffff, 0xf6f8fa, 0x24292f, 0x6e7781, 0x0969da, 0xf6f8fa, 0xb6e3ff, 0xd0d7de, 0xf6f8fa, 0x8c959f, 0x24292f, 0xcf222e, 0x0a3069, 0x6e7781, 0x0550ae, 0x8250df, 0x953800, 0xcf222e, 0x0550ae, 0xcf222e),
    skin!("Solarized Light", false, 0xfdf6e3, 0xeee8d5, 0x586e75, 0x93a1a1, 0x268bd2, 0xf5efdc, 0xc9d9d6, 0xd8d0bb, 0xeee8d5, 0x93a1a1, 0x073642, 0x859900, 0x2aa198, 0x93a1a1, 0xd33682, 0x268bd2, 0xb58900, 0xcb4b16, 0xd33682, 0x6c71c4),
    skin!("Paper Light",   false, 0xfcfcfa, 0xebebe6, 0x1d1f23, 0x676b73, 0x1559b7, 0xf0f0ea, 0xb9d3f7, 0xd5d4cd, 0xebebe6, 0x7c8088, 0x1d1f23, 0x9c2b6f, 0x2f7d32, 0x7a7f87, 0xb4530a, 0x1559b7, 0x8a5a00, 0xb3261e, 0xb4530a, 0x0a6b7d),
    skin!("Warm Mono",     true,  0x24201c, 0x302a24, 0xf0e4d0, 0xa8987f, 0xe8ae5c, 0x2e2924, 0x5c4a30, 0x433b33, 0x211d19, 0x8f806c, 0xf0e4d0, 0xd7a65c, 0xa3be8c, 0x8f806c, 0xcf8b6a, 0xe8ae5c, 0xe0c285, 0xe06c75, 0xcf8b6a, 0xb5a18a),
];

impl std::fmt::Display for Skin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl Skin {
    pub fn iced(&self) -> iced::Theme {
        iced::Theme::custom(self.name, Palette {
            background: self.bg,
            text: self.text,
            primary: self.accent,
            success: self.accent,
            warning: self.accent,
            danger: hex(0xd9534f),
        })
    }

    pub fn token(&self, kind: TokenKind) -> Color {
        match kind {
            TokenKind::Plain => self.text,
            TokenKind::Keyword => self.keyword,
            TokenKind::String => self.string,
            TokenKind::Comment => self.comment,
            TokenKind::Number => self.number,
            TokenKind::Function => self.function,
            TokenKind::Type => self.type_name,
            TokenKind::Macro => self.macro_,
            TokenKind::Constant => self.constant,
            TokenKind::Operator => self.operator,
        }
    }
}

pub fn parse_settings_config(content: &str) -> (Option<String>, Option<String>) {
    let mut theme_notepad = None;
    let mut theme_mode = None;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim().to_string();
            if k == "theme_notepad" {
                theme_notepad = Some(v);
            } else if k == "theme_mode" {
                theme_mode = Some(v);
            }
        }
    }
    (theme_notepad, theme_mode)
}

pub fn resolve_skin(theme_notepad: Option<&str>, theme_mode: Option<&str>, gtk_theme: Option<&str>) -> Skin {
    let tn_lower = theme_notepad.map(|s| s.to_ascii_lowercase());
    if let Some(ref tn) = tn_lower {
        if tn == "dark" {
            if let Some(s) = SKINS.iter().find(|s| s.dark) {
                return *s;
            }
        } else if tn == "light" {
            if let Some(s) = SKINS.iter().find(|s| !s.dark) {
                return *s;
            }
        }
    }

    let mode_resolved = theme_mode
        .map(|m| m.to_ascii_lowercase())
        .filter(|m| m == "dark" || m == "light")
        .or_else(|| {
            gtk_theme.and_then(|gt| {
                let gt_lower = gt.to_ascii_lowercase();
                if let Some((_, variant)) = gt_lower.rsplit_once(':') {
                    if variant == "dark" {
                        Some("dark".to_string())
                    } else if variant == "light" {
                        Some("light".to_string())
                    } else {
                        None
                    }
                } else if gt_lower.ends_with("-dark") || gt_lower.contains("_dark") {
                    Some("dark".to_string())
                } else if gt_lower.ends_with("-light") || gt_lower.contains("_light") {
                    Some("light".to_string())
                } else {
                    None
                }
            })
        });

    if let Some(m) = mode_resolved {
        if m == "light" {
            if let Some(s) = SKINS.iter().find(|s| !s.dark) {
                return *s;
            }
        } else if m == "dark" {
            if let Some(s) = SKINS.iter().find(|s| s.dark) {
                return *s;
            }
        }
    }

    SKINS[0]
}

pub fn initial_skin_from_env() -> Skin {
    use std::path::PathBuf;
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));

    let content = config_dir
        .map(|d| d.join("infinity-desktop").join("settings.conf"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();

    let (tn, tm) = parse_settings_config(&content);
    let gtk = std::env::var("GTK_THEME").ok();
    resolve_skin(tn.as_deref(), tm.as_deref(), gtk.as_deref())
}

pub fn prompt_start_dir(cwd: &std::path::Path, home: Option<&std::path::Path>) -> String {
    let p = if cwd.as_os_str().is_empty() || cwd == std::path::Path::new("/") {
        home.filter(|h| !h.as_os_str().is_empty()).unwrap_or_else(|| std::path::Path::new("/"))
    } else {
        cwd
    };
    let s = p.to_string_lossy();
    if s.ends_with('/') {
        s.into_owned()
    } else {
        format!("{}/", s)
    }
}

#[cfg(test)]
mod tests {
    use super::{SKINS, parse_settings_config, resolve_skin, prompt_start_dir};
    use std::path::Path;

    #[test]
    fn first_theme_is_dark() {
        assert!(SKINS[0].dark);
        assert!(SKINS.iter().any(|skin| !skin.dark));
    }

    #[test]
    fn test_parse_settings_config() {
        let cfg = "\n# comment\n  theme_notepad = light \n;other=val\nTHEME_MODE=dark\n";
        let (tn, tm) = parse_settings_config(cfg);
        assert_eq!(tn.as_deref(), Some("light"));
        assert_eq!(tm.as_deref(), Some("dark"));
    }

    #[test]
    fn test_resolve_skin() {
        assert!(!resolve_skin(Some("light"), Some("dark"), None).dark);
        assert!(resolve_skin(Some("dark"), Some("light"), None).dark);
        assert!(!resolve_skin(Some("system"), Some("light"), None).dark);
        assert!(!resolve_skin(Some("bogus"), Some("bogus"), Some("Adwaita:light")).dark);

        let skin4 = resolve_skin(None, None, Some("Breeze-Light"));
        assert!(!skin4.dark);
    }

    #[test]
    fn test_prompt_start_dir() {
        let home = Path::new("/home/user");
        assert_eq!(prompt_start_dir(Path::new("/"), Some(home)), "/home/user/");
        assert_eq!(prompt_start_dir(Path::new(""), Some(home)), "/home/user/");
        assert_eq!(prompt_start_dir(Path::new("/home/u/proj/"), Some(home)), "/home/u/proj/");
        assert_eq!(prompt_start_dir(Path::new("/"), None), "/");
    }
}
