//! The colors of the PDF: always the GitHub Light preview theme, whatever the screen shows.

use crate::syntax::Group;

#[derive(Clone, Copy)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 0xFF) as f32 / 255.0, g: ((hex >> 8) & 0xFF) as f32 / 255.0, b: (hex & 0xFF) as f32 / 255.0, a: 1.0 }
}

const fn rgba(hex: u32, alpha: u8) -> Color {
    Color { a: alpha as f32 / 255.0, ..rgb(hex) }
}

pub struct PreviewTheme {
    pub bg: Color,
    pub text: Color,
    pub heading: Color,
    pub heading_rule: Color,
    pub link: Color,
    pub quote_text: Color,
    pub quote_bar: Color,
    pub code_bg: Color,
    pub code_text: Color,
    pub pre_bg: Color,
    pub pre_text: Color,
    pub table_border: Color,
    pub table_head: Color,
    pub table_stripe: Color,
    pub rule: Color,
    pub syntax: [Color; Group::COUNT],
}

impl PreviewTheme {
    pub fn syntax(&self, group: Group) -> Color {
        self.syntax[group as usize]
    }
}

pub static GITHUB_LIGHT: PreviewTheme = PreviewTheme {
    bg: rgb(0xffffff),
    text: rgb(0x1f2328),
    heading: rgb(0x1f2328),
    heading_rule: rgba(0xd1d9e0, 178),
    link: rgb(0x0969da),
    quote_text: rgb(0x59636e),
    quote_bar: rgb(0xd1d9e0),
    code_bg: rgba(0x818b98, 31),
    code_text: rgb(0x1f2328),
    pre_bg: rgb(0xf6f8fa),
    pre_text: rgb(0x1f2328),
    table_border: rgb(0xd1d9e0),
    table_head: rgb(0xf6f8fa),
    table_stripe: rgb(0xf6f8fa),
    rule: rgb(0xd1d9e0),
    syntax: [
        rgb(0xd73a49), rgb(0x6f42c1), rgb(0xd73a49),
        rgb(0x032f62), rgb(0x6a737d), rgb(0x005cc5),
        rgb(0x005cc5), rgb(0x005cc5), rgb(0x005cc5),
        rgb(0x24292e), rgb(0x005cc5), rgb(0x22863a),
        rgb(0x24292e),
    ],
};