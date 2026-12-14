//! Showcase colors only. These aren't Office theme definitions.
use gpui::{Rgba, rgb};

#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Rgba,
    pub panel: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub line: Rgba,
    pub hover: Rgba,
    pub tint: Rgba,
    pub accent: Rgba,
    pub button: Rgba,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                base: rgb(0x161922),
                panel: rgb(0x1e2230),
                text: rgb(0xf0f3fb),
                muted: rgb(0xb1bbcf),
                line: rgb(0x353c50),
                hover: rgb(0x2c3448),
                tint: rgb(0x233d66),
                accent: rgb(0x99c7ff),
                button: rgb(0x235bc6),
            }
        } else {
            Self {
                base: rgb(0xf5f7fb),
                panel: rgb(0xffffff),
                text: rgb(0x17243c),
                muted: rgb(0x54647d),
                line: rgb(0xdde4ed),
                hover: rgb(0xedf1f8),
                tint: rgb(0xe3eeff),
                accent: rgb(0x164fae),
                button: rgb(0x185ac7),
            }
        }
    }
}
