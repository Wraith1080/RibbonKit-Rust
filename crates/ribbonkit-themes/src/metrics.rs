//! All lengths are logical pixels. The host converts to its layout units once.
//! Device snapping for thin strokes belongs to the renderer.
use crate::{ControlSize, Density};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    fn at_least(self, minimum: f32) -> Self {
        Self::new(self.width.max(minimum), self.height.max(minimum))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub start: f32,
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
}

/// Supplied at layout time, independently of the theme and authored order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl Direction {
    /// Physical left edge relative to a container, given an offset from logical start.
    pub fn left(self, container_width: f32, start: f32, width: f32) -> f32 {
        match self {
            Self::Ltr => start,
            Self::Rtl => container_width - start - width,
        }
    }
}

/// Density-specific constraints from the WPF groups and buttons templates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub body_radius: f32,
    pub body_border: f32,
    pub control_radius: f32,
    pub tab_padding: Insets,
    pub tab_border: f32,
    pub chrome_margin: f32,
    pub launcher: Size,
    density: Density,
}

impl Metrics {
    pub(super) fn resolve(density: Density) -> Self {
        let (horizontal, top, bottom, chrome_margin, launcher_width) = match density {
            Density::Compact => (12.0, 7.0, 9.0, 1.0, 18.0),
            Density::Touch => (14.0, 10.0, 10.0, 0.0, 44.0),
        };
        Self {
            body_radius: 8.0,
            body_border: 1.0,
            control_radius: 4.0,
            tab_padding: Insets {
                start: horizontal,
                top,
                end: horizontal,
                bottom,
            },
            tab_border: 0.0,
            chrome_margin,
            launcher: Size::new(launcher_width, 14.0),
            density,
        }
    }

    /// Touch uses an auto-sized row with a minimum. Compact has a fixed height.
    pub fn groups_row_height(&self, content_height: f32) -> f32 {
        match self.density {
            Density::Compact => 104.0,
            Density::Touch => content_height.max(136.0),
        }
    }

    /// Minimum side of ordinary tab and button targets. Zero leaves sizing to content.
    pub fn minimum_target(&self) -> f32 {
        match self.density {
            Density::Compact => 0.0,
            Density::Touch => 44.0,
        }
    }

    /// Measure from the header content. Reserve the same border in every state.
    pub fn tab_size(&self, content: Size) -> Size {
        let p = self.tab_padding;
        Size::new(
            content.width + p.start + p.end + 2.0 * self.tab_border,
            content.height + p.top + p.bottom + 2.0 * self.tab_border,
        )
        .at_least(self.minimum_target())
    }

    pub fn icon_size(&self, size: ControlSize) -> f32 {
        match (self.density, size) {
            (Density::Compact, ControlSize::Large) => 32.0,
            (Density::Compact, _) => 16.0,
            (Density::Touch, ControlSize::Large) => 36.0,
            (Density::Touch, _) => 20.0,
        }
    }

    /// Apply density constraints to a button measured with its template chrome.
    pub fn button_size(&self, size: ControlSize, measured: Size) -> Size {
        if self.density == Density::Touch && size == ControlSize::Large {
            Size::new(measured.width.max(72.0), 136.0)
        } else {
            measured.at_least(self.minimum_target())
        }
    }

    /// The launcher occupies the end slot. Reserve an equal start spacer only
    /// when the launcher is visible so the label stays centered in either direction.
    pub fn group_label_insets(&self, launcher_visible: bool) -> Insets {
        let slot = if launcher_visible {
            self.launcher.width
        } else {
            0.0
        };
        Insets {
            start: slot,
            end: slot,
            ..Default::default()
        }
    }
}
