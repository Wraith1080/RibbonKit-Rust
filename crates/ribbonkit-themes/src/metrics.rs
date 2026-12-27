//! All lengths are logical pixels. The host converts to its layout units once.
//! Device snapping for thin strokes belongs to the renderer.
use crate::{ControlSize, Density, Insets, Size};

/// Requested typography. The host supplies actual shaped extents and fallback fonts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub family: &'static str,
    pub size: f32,
}

/// Black shadow under the body card, outside the measured surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub blur_radius: f32,
    pub offset_y: f32,
    pub opacity: f32,
}

/// Shared by ordinary buttons and two-state toggles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonMetrics {
    pub outer_margin: Insets,
    pub large_padding: Insets,
    pub large_gap: f32,
    pub large_label_min_height: f32,
    pub large_label_max: Size,
    pub medium_padding: Insets,
    pub medium_gap: f32,
    pub medium_label_end: f32,
    pub small_padding: Insets,
}

/// The group opener has its own margins and a fixed icon in both densities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenerMetrics {
    pub margin: Insets,
    pub padding: Insets,
    pub icon: f32,
    pub label_gap: f32,
    /// Centerline bounds of the down chevron, before stroking.
    pub chevron: Size,
    pub chevron_stroke: f32,
    pub chevron_margin: Insets,
}

/// The outer shadow allowance is separate from the popup's visible edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyoutMetrics {
    pub border: f32,
    pub radius: f32,
    pub padding: Insets,
    pub shadow_margin: Insets,
    pub shadow: Shadow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitMetrics {
    pub arrow_width: f32,
    pub primary_min_width: f32,
    pub vertical_gap: f32,
    pub chevron: Size,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuMetrics {
    pub card: FlyoutMetrics,
    pub row_min: Size,
    pub row_padding: Insets,
    pub row_radius: f32,
    pub row_gap: f32,
    pub heading_padding: Insets,
    pub heading_gap: f32,
    pub icon: f32,
    pub rich_icon: f32,
    pub icon_gap: f32,
    pub help_gap: f32,
    pub help_width: f32,
    pub scrollbar: f32,
    pub height_cap: Option<f32>,
}

/// Logical template sizes, independent of the field's current value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputMetrics {
    pub width: f32,
    pub label_margin: Insets,
    pub min_height: f32,
    pub padding: Insets,
    pub radius: f32,
    pub border: f32,
    pub chevron: Size,
    pub chevron_stroke: f32,
    pub indicator: f32,
    pub focus_outline: f32,
    pub mixed_bar: Size,
    pub radio_dot: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GalleryMetrics {
    pub strip_height: f32,
    pub strip_min_width: f32,
    pub opener_width: f32,
    pub repeat_arrows: bool,
    pub tile_min_height: f32,
    pub tile_border: f32,
    pub tile_margin: f32,
    pub tile_padding: Insets,
    pub section_padding: Insets,
    pub tile_radius: f32,
    pub card: FlyoutMetrics,
    pub height_cap: f32,
}

/// Density-specific constraints from the WPF groups and buttons templates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub font: Font,
    pub caption_font: Font,
    pub strip_margin: Insets,
    pub marker_inset: f32,
    pub selected_marker_height: f32,
    pub hover_marker_height: f32,
    pub body_margin: Insets,
    pub body_radius: f32,
    pub body_border: f32,
    pub body_shadow: Shadow,
    pub row_margin: Insets,
    pub group_margin: Insets,
    /// Minimum width with visible commands, excluding group margins and separator.
    pub group_min_width: f32,
    pub opener: OpenerMetrics,
    pub flyout: FlyoutMetrics,
    pub caption_padding: Insets,
    pub separator_margin: Insets,
    pub separator_width: f32,
    pub control_radius: f32,
    pub focus_inset: f32,
    pub focus_width: f32,
    pub tab_padding: Insets,
    pub tab_border: f32,
    pub chrome_margin: f32,
    pub button: ButtonMetrics,
    pub launcher: Size,
    pub launcher_glyph_size: f32,
    /// Optical adjustment from the center of the Segoe UI caption line box.
    pub launcher_glyph_offset_y: f32,
    pub launcher_gap: f32,
    pub launcher_radius: f32,
    density: Density,
}

impl Metrics {
    pub fn input(&self) -> InputMetrics {
        let touch = self.density == Density::Touch;
        InputMetrics {
            width: 130.,
            label_margin: Insets::new(2., 0., 6., 0.),
            min_height: self.minimum_target().max(24.),
            padding: if touch {
                Insets::symmetric(8., 6.)
            } else {
                Insets::symmetric(7., 1.)
            },
            radius: self.control_radius,
            border: 1.,
            chevron: self.opener.chevron,
            chevron_stroke: self.opener.chevron_stroke,
            indicator: 14.,
            focus_outline: 18.,
            mixed_bar: Size::new(7., 2.),
            radio_dot: 6.,
        }
    }

    pub fn gallery(&self) -> GalleryMetrics {
        let touch = self.density == Density::Touch;
        GalleryMetrics {
            strip_height: if touch { 60. } else { 54. },
            strip_min_width: if touch { 184. } else { 0. },
            opener_width: if touch { 44. } else { 17. },
            repeat_arrows: !touch,
            tile_min_height: 48.,
            tile_border: 1.,
            tile_margin: 1.,
            tile_padding: Insets::symmetric(5., 3.),
            tile_radius: self.control_radius,
            section_padding: Insets::symmetric(0., 4.),
            card: FlyoutMetrics {
                padding: Insets::symmetric(5., 5.),
                shadow_margin: Insets::new(4., 4., 4., 8.),
                ..self.flyout
            },
            height_cap: 340.,
        }
    }

    pub fn split(&self, size: ControlSize) -> SplitMetrics {
        let touch = self.density == Density::Touch;
        SplitMetrics {
            arrow_width: self.minimum_target().max(15.),
            primary_min_width: if !touch {
                0.
            } else if size == ControlSize::Large {
                72.
            } else {
                56.
            },
            vertical_gap: 3.,
            chevron: self.opener.chevron,
            radius: self.control_radius,
        }
    }

    pub fn menu(&self) -> MenuMetrics {
        let touch = self.density == Density::Touch;
        // Keep the symmetric inset chosen for the popup diagnostic.
        let inset = self.flyout.padding.start;
        MenuMetrics {
            card: FlyoutMetrics {
                padding: Insets::symmetric(inset, inset),
                ..self.flyout
            },
            row_min: Size::new(200., self.minimum_target().max(32.)),
            row_padding: Insets::symmetric(8., 4.),
            row_radius: self.control_radius,
            row_gap: 2.,
            heading_padding: Insets::symmetric(8., 6.),
            heading_gap: 2.,
            icon: 16.,
            rich_icon: 32.,
            icon_gap: 8.,
            help_gap: 2.,
            help_width: 260.,
            scrollbar: if touch { 16. } else { 12. },
            height_cap: touch.then_some(340.),
        }
    }

    pub(crate) fn divider(&self, tier: ribbonkit_core::GroupTier) -> Size {
        use ribbonkit_core::GroupTier::*;
        match tier {
            Full | Collapsed => Size::new(9., 52.),
            Intermediate => Size::new(7., 40.),
            Smallest => Size::new(5., 28.),
        }
    }

    pub(super) fn resolve(density: Density) -> Self {
        let (horizontal, top, bottom, chrome_margin, launcher_width) = match density {
            Density::Compact => (12.0, 7.0, 9.0, 1.0, 18.0),
            Density::Touch => (14.0, 10.0, 10.0, 0.0, 44.0),
        };
        let touch = density == Density::Touch;
        Self {
            font: Font {
                family: "Segoe UI",
                size: 12.0,
            },
            caption_font: Font {
                family: "Segoe UI",
                size: 11.0,
            },
            strip_margin: Insets::new(2., 4., 4., 0.),
            marker_inset: 10.0,
            selected_marker_height: 3.0,
            hover_marker_height: 2.5,
            body_margin: Insets::new(7., 1., 7., 7.),
            body_radius: 8.0,
            body_border: 1.0,
            body_shadow: Shadow {
                blur_radius: 12.,
                offset_y: 2.,
                opacity: 0.16,
            },
            row_margin: Insets::symmetric(6., 2.),
            group_margin: Insets::new(4., 2., 4., 0.),
            group_min_width: 72.,
            opener: OpenerMetrics {
                margin: Insets::symmetric(1., 1.),
                padding: Insets::symmetric(8., 4.),
                icon: 32.,
                label_gap: 4.,
                chevron: Size::new(7., 3.5),
                chevron_stroke: 1.5,
                chevron_margin: Insets::new(0., 3., 0., 1.),
            },
            flyout: FlyoutMetrics {
                border: 1.,
                radius: 6.,
                padding: Insets::symmetric(6., 4.),
                shadow_margin: Insets::new(4., 2., 8., 8.),
                shadow: Shadow {
                    blur_radius: 8.,
                    offset_y: 2.,
                    opacity: 0.25,
                },
            },
            caption_padding: Insets::new(2., 3., 2., 4.),
            separator_margin: Insets::symmetric(1., 10.),
            separator_width: 1.,
            control_radius: 4.0,
            focus_inset: 2.,
            focus_width: 1.,
            tab_padding: Insets {
                start: horizontal,
                top,
                end: horizontal,
                bottom,
            },
            tab_border: 0.0,
            chrome_margin,
            button: ButtonMetrics {
                outer_margin: if touch {
                    Insets::symmetric(2., 1.)
                } else {
                    Insets::default()
                },
                large_padding: if touch {
                    Insets::new(6., 6., 6., 4.)
                } else {
                    Insets::new(6., 8., 6., 0.)
                },
                large_gap: 4.,
                large_label_min_height: 32.,
                large_label_max: Size::new(76., 48.),
                medium_padding: Insets::symmetric(4., 2.),
                medium_gap: 5.,
                medium_label_end: 2.,
                small_padding: Insets::symmetric(5., 3.),
            },
            launcher: Size::new(launcher_width, 14.0),
            launcher_glyph_size: 8.,
            launcher_glyph_offset_y: 1.,
            launcher_gap: 4.,
            launcher_radius: 2.,
            density,
        }
    }

    pub(crate) fn fixed_row_height(&self) -> Option<f32> {
        (self.density == Density::Compact).then(|| self.groups_row_height(0.))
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

    /// Mirror the launcher target and its caption gap at logical start.
    pub fn group_label_insets(&self, launcher_visible: bool) -> Insets {
        let slot = if launcher_visible {
            self.launcher.width + self.launcher_gap
        } else {
            0.0
        };
        Insets {
            start: slot,
            end: slot,
            ..Default::default()
        }
    }

    /// Full hit width of a tab strip or ribbon body scroll button.
    pub fn scroll_button_width(&self) -> f32 {
        self.minimum_target().max(22.)
    }

    /// Office 2024 tab-row utility button. Its trailing margin is outside the hit area.
    pub fn minimize_button(&self) -> Size {
        Size::new(24., 22.).at_least(self.minimum_target())
    }

    pub fn minimize_margin(&self) -> Insets {
        Insets::new(0., 6., 8., 0.)
    }

    /// The Office 2024 floating card theme opts out of the minimized divider.
    pub fn minimized_divider_height(&self) -> f32 {
        0.
    }

    pub fn scroll_button_margin(&self) -> f32 {
        match self.density {
            Density::Compact => 2.,
            Density::Touch => 0.,
        }
    }
}
