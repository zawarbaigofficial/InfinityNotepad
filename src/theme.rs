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
pub static SKINS: [Skin; 11] = [
    skin!("Infinity Dark", true,  0x0f131a, 0x171c26, 0xe6ecf7, 0x7f8ca3, 0x7aa2f7, 0x171e2c, 0x2c4676, 0x283246, 0x111621, 0x56627a, 0xc0cfe8, 0xc792ea, 0xa5d6a7, 0x5c6a82, 0xf78c6c, 0x82aaff, 0xffcb6b, 0xf07178, 0xff9e64, 0x89ddff),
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

#[cfg(test)]
mod tests {
    use super::SKINS;

    #[test]
    fn first_theme_is_dark() {
        assert!(SKINS[0].dark);
        assert!(SKINS.iter().any(|skin| !skin.dark));
    }
}
