//! Built-in themes. Every colour is fully opaque.
use iced::{theme::Palette, Color};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    pub name: &'static str,
    pub bg: Color,
    pub panel: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub line: Color,
    pub sel: Color,
}

const fn hex(v: u32) -> Color {
    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

macro_rules! skin {
    ($n:literal, $($c:literal),+) => { skin!(@ $n, $(hex($c)),+) };
    (@ $n:literal, $bg:expr, $p:expr, $t:expr, $d:expr, $a:expr, $l:expr, $s:expr) => {
        Skin { name: $n, bg: $bg, panel: $p, text: $t, dim: $d, accent: $a, line: $l, sel: $s }
    };
}

//                                bg        panel     text      dim       accent    line      selection
pub static SKINS: [Skin; 4] = [
    skin!("Slate Dark",  0x1b1f26, 0x252a33, 0xe6e9ef, 0x8b93a3, 0x6cb6ff, 0x252b35, 0x31507a),
    skin!("Paper Light", 0xfcfcfa, 0xebebe6, 0x1d1f23, 0x676b73, 0x1559b7, 0xf0f0ea, 0xb9d3f7),
    skin!("Nordic Dark", 0x2e3440, 0x3b4252, 0xeceff4, 0xa3adc2, 0x88c0d0, 0x373e4c, 0x4c6282),
    skin!("Warm Mono",   0x24201c, 0x302a24, 0xf0e4d0, 0xa8987f, 0xe8ae5c, 0x2e2924, 0x5c4a30),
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
}
