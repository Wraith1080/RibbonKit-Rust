use crate::{Mode, Office2024};

/// Opaque 8-bit sRGB channels in red, green, blue order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const BLACK: Self = Self(0, 0, 0);
    pub const WHITE: Self = Self(255, 255, 255);

    // Match ThemeManager.Mix, including the order of double operations before
    // Math.Round. The checked washes interpolate encoded channels.
    fn mix(self, other: Self, amount: f64) -> Self {
        let channel = |x: u8, y: u8| {
            let x = f64::from(x);
            (x + (f64::from(y) - x) * amount).round_ties_even() as u8
        };
        Self(
            channel(self.0, other.0),
            channel(self.1, other.1),
            channel(self.2, other.2),
        )
    }

    fn luminance(self) -> f64 {
        // WPF Color.ScR, ScG and ScB are single-precision linear channels.
        let linear = |byte: u8| {
            let c = f64::from(byte) / 255.0;
            let value = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            f64::from(value as f32)
        };
        0.2126 * linear(self.0) + 0.7152 * linear(self.1) + 0.0722 * linear(self.2)
    }

    /// Contrast between two opaque colors for diagnostics. Never adjusts the palette.
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let a = self.luminance();
        let b = other.luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

/// Resolved roles from Tokens.Office2024.xaml and its dark overlay.
/// The transparent strip is composited over the opaque window surround.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub surround: Rgb,
    pub tab_strip: Rgb,
    pub body: Rgb,
    pub control_surface: Rgb,
    pub body_border: Rgb,
    pub group_separator: Rgb,
    pub primary_text: Rgb,
    pub secondary_text: Rgb,
    pub accent: Rgb,
    pub title_background: Rgb,
    pub title_text: Rgb,
    pub selected_tab_text: Rgb,
    pub selected_tab_underline: Rgb,
    pub hover_tab_underline: Rgb,
    pub hover: Rgb,
    pub pressed: Rgb,
    pub checked: Rgb,
    /// Resource swatch. See [`Self::button_layers`] for a hovered toggle.
    pub checked_hover: Rgb,
}

const BLUE: Rgb = Rgb(0x2b, 0x57, 0x9a);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputColors {
    pub surface: Rgb,
    pub border: Rgb,
    pub hover_border: Rgb,
    pub focus_border: Rgb,
    pub selection: Rgb,
    pub selection_opacity: f32,
    pub caret: Rgb,
    pub gallery_hover_border: Rgb,
}

/// Opaque popup and joined split-button roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuColors {
    pub surface: Rgb,
    pub heading_background: Rgb,
    pub heading_text: Rgb,
    pub border: Rgb,
    pub title: Rgb,
    pub help: Rgb,
    pub companion: Rgb,
    pub active_hover: Rgb,
    pub pressed: Rgb,
    pub checked: Rgb,
    pub checked_hover: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitPart {
    Primary,
    Arrow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitState {
    pub hovered: Option<SplitPart>,
    pub pressed: Option<SplitPart>,
    pub checked: bool,
    pub open: bool,
}

/// None leaves the underlying surface visible. Draw the joined edge once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitLayers {
    pub primary: Option<Rgb>,
    pub arrow: Option<Rgb>,
    pub checked_edge: Option<Rgb>,
}

impl MenuColors {
    pub(super) fn resolve(mode: Mode, c: Colors, card: ClassicColors) -> Self {
        let (heading_background, heading_text) = match mode {
            Mode::Light => (Rgb(0xf0, 0xf0, 0xf0), Rgb(0x20, 0x1f, 0x1e)),
            Mode::Dark => (Rgb(0x30, 0x30, 0x30), Rgb(0xf2, 0xf2, 0xf2)),
        };
        let (companion, active_hover) = match mode {
            Mode::Light => (Rgb(236, 236, 236), Rgb(230, 230, 230)),
            Mode::Dark => (Rgb(42, 42, 42), Rgb(51, 51, 51)),
        };
        Self {
            surface: card.flyout,
            heading_background,
            heading_text,
            border: card.flyout_border,
            title: c.primary_text,
            help: c.secondary_text,
            companion,
            active_hover,
            pressed: c.pressed,
            checked: c.checked,
            checked_hover: c.checked_hover,
        }
    }

    pub fn split_layers(
        &self,
        state: SplitState,
        primary_enabled: bool,
        arrow_enabled: bool,
    ) -> SplitLayers {
        use SplitPart::*;
        let enabled = |part: &SplitPart| match part {
            Primary => primary_enabled,
            Arrow => arrow_enabled,
        };
        let pressed = state
            .pressed
            .filter(enabled)
            .or((state.open && arrow_enabled).then_some(Arrow));
        let active = pressed.or(state.hovered.filter(enabled));
        let checked = state.checked.then_some(self.checked);
        let fill = if pressed.is_some() {
            self.pressed
        } else {
            self.active_hover
        };
        let (primary, arrow) = match active {
            Some(Primary) => (
                Some(if state.checked && pressed.is_none() {
                    self.checked_hover
                } else {
                    fill
                }),
                arrow_enabled.then_some(self.companion),
            ),
            Some(Arrow) => (
                checked.or(primary_enabled.then_some(self.companion)),
                Some(fill),
            ),
            None => (checked, None),
        };
        SplitLayers {
            primary,
            arrow,
            checked_edge: checked,
        }
    }
}

/// Opaque surfaces for the classic ribbon's overflow controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassicColors {
    pub strip_scroll: Rgb,
    pub body_scroll: Rgb,
    pub flyout: Rgb,
    pub flyout_border: Rgb,
    pub opener_text: Rgb,
    pub chevron: Rgb,
}

impl ClassicColors {
    pub(super) fn resolve(mode: Mode, colors: Colors) -> Self {
        Self {
            // The dark tab strip itself is darker than its opaque scroll buttons.
            strip_scroll: colors.body,
            body_scroll: colors.body,
            flyout: colors.body,
            flyout_border: match mode {
                Mode::Light => Rgb(0xd1, 0xd1, 0xd1),
                Mode::Dark => Rgb(0x55, 0x55, 0x55),
            },
            opener_text: colors.primary_text,
            chevron: colors.secondary_text,
        }
    }
}

const LIGHT: Colors = Colors {
    surround: Rgb::WHITE,
    tab_strip: Rgb::WHITE,
    body: Rgb::WHITE,
    control_surface: Rgb::WHITE,
    body_border: Rgb(0xe0, 0xe0, 0xe0),
    group_separator: Rgb(0xe0, 0xe0, 0xe0),
    primary_text: Rgb(0x1a, 0x1a, 0x1a),
    secondary_text: Rgb(0x61, 0x61, 0x61),
    accent: BLUE,
    title_background: Rgb(0xf3, 0xf3, 0xf3),
    title_text: Rgb(0x1a, 0x1a, 0x1a),
    selected_tab_text: BLUE,
    selected_tab_underline: BLUE,
    hover_tab_underline: Rgb(0xb8, 0xb8, 0xb8),
    hover: Rgb(0xe6, 0xe6, 0xe6),
    pressed: Rgb(0xda, 0xda, 0xda),
    checked: Rgb(0xd9, 0xe1, 0xed),
    checked_hover: Rgb(0xc4, 0xd0, 0xe3),
};

const DARK: Colors = Colors {
    surround: Rgb(0x18, 0x18, 0x18),
    tab_strip: Rgb(0x18, 0x18, 0x18),
    body: Rgb(0x20, 0x20, 0x20),
    control_surface: Rgb(0x20, 0x20, 0x20),
    body_border: Rgb(0x3a, 0x3a, 0x3a),
    group_separator: Rgb(0x40, 0x40, 0x40),
    primary_text: Rgb(0xf2, 0xf2, 0xf2),
    secondary_text: Rgb(0xb8, 0xb8, 0xb8),
    title_background: Rgb(0x18, 0x18, 0x18),
    title_text: Rgb(0xf2, 0xf2, 0xf2),
    selected_tab_text: Rgb(0x75, 0xb6, 0xe8),
    selected_tab_underline: Rgb(0x75, 0xb6, 0xe8),
    hover_tab_underline: Rgb(0x85, 0x85, 0x85),
    hover: Rgb(0x33, 0x33, 0x33),
    pressed: Rgb(0x40, 0x40, 0x40),
    checked: Rgb(0x23, 0x3f, 0x59),
    checked_hover: Rgb(0x2b, 0x4d, 0x6c),
    ..LIGHT
};

impl Colors {
    /// An open group uses the pressed surface even after the pointer leaves.
    pub fn opener_fill(&self, state: ButtonState) -> Rgb {
        if state.pressed || state.checked {
            self.pressed
        } else if state.hovered {
            self.hover
        } else {
            self.body
        }
    }

    pub(super) fn resolve(settings: Office2024) -> Self {
        let mut colors = match settings.mode {
            Mode::Light => LIGHT,
            Mode::Dark => DARK,
        };
        if let Some(accent) = settings.accent {
            colors.accent = accent;
            colors.selected_tab_text = accent;
            colors.selected_tab_underline = accent;
            let (toward, check, hover) = match settings.mode {
                Mode::Light => (Rgb::WHITE, 0.82, 0.72),
                Mode::Dark => (Rgb::BLACK, 0.52, 0.40),
            };
            colors.checked = accent.mix(toward, check);
            colors.checked_hover = accent.mix(toward, hover);
        }
        if settings.colored_title {
            colors.title_background = colors.accent;
            colors.title_text = if colors.accent.luminance() > 0.179 {
                Rgb::BLACK
            } else {
                Rgb::WHITE
            };
        }
        colors
    }

    /// WPF FocusVisualTracking uses the input focus border (the accent in
    /// Office 2024) unless a light or dark outline is needed for contrast.
    /// Supply the actual opaque surface underneath the contour.
    pub fn focus_ink(&self, surface: Rgb) -> Rgb {
        if self.accent.contrast_ratio(surface) >= 3.0 {
            self.accent
        } else if Rgb::WHITE.contrast_ratio(surface) >= Rgb::BLACK.contrast_ratio(surface) {
            Rgb::WHITE
        } else {
            Rgb::BLACK
        }
    }

    /// Settled neutral button and toggle washes in Controls.Buttons.xaml.
    /// The checked-hover rim between hover and press has zero thickness in
    /// Office 2024. Focus and whole-control opacity are separate.
    pub fn button_layers(&self, state: ButtonState) -> ButtonLayers {
        ButtonLayers {
            check: state.checked.then_some(self.checked),
            hover: state.hovered.then_some(self.hover),
            press: state.pressed.then_some(self.pressed),
        }
    }
}

/// Visual inputs after host hover suppression. Leave checked false for actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub checked: bool,
    pub hovered: bool,
    pub pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonLayers {
    pub check: Option<Rgb>,
    pub hover: Option<Rgb>,
    pub press: Option<Rgb>,
}

impl ButtonLayers {
    /// Topmost opaque fill. None leaves the underlying surface visible.
    pub fn fill(self) -> Option<Rgb> {
        self.press.or(self.hover).or(self.check)
    }
}
