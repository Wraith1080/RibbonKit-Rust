//! Opaque Office 2024 appearance for a single ribbon. Resolve when settings
//! change and reuse the result for layout and painting.
//!
//! ```
//! use ribbonkit_themes::{Density, Mode, Office2024, Rgb};
//!
//! let mut settings = Office2024 { mode: Mode::Dark, ..Default::default() };
//! let automatic = settings.resolve();
//! settings.accent = Some(Rgb(0, 121, 107));
//! let teal = settings.resolve();
//! assert_eq!(teal.colors().selected_tab_text, Rgb(0, 121, 107));
//! assert_eq!(automatic.metrics(), teal.metrics());
//! settings.density = Density::Touch;
//! assert_eq!(settings.resolve().colors(), teal.colors());
//! ```

#![forbid(unsafe_code)]

mod colors;
pub mod layout;
mod metrics;

pub use colors::{ButtonLayers, ButtonState, ClassicColors, Colors, Rgb};
pub use metrics::{ButtonMetrics, FlyoutMetrics, Font, Metrics, OpenerMetrics, Shadow};
pub use ribbonkit_core::layout::{Direction, Insets, Rect, Size};
pub use ribbonkit_core::{ControlSize, Density};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

/// Per-ribbon inputs. An automatic accent inherits each mode's original brushes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Office2024 {
    pub mode: Mode,
    /// `None` restores automatic colors, including the lighter dark-mode marker.
    pub accent: Option<Rgb>,
    /// Preview an opaque title band. The host owns the window caption.
    pub colored_title: bool,
    pub density: Density,
}

impl Office2024 {
    #[must_use]
    pub fn resolve(self) -> Theme {
        let colors = Colors::resolve(self);
        Theme {
            colors,
            classic: ClassicColors::resolve(self.mode, colors),
            metrics: Metrics::resolve(self.density),
        }
    }
}

/// An immutable snapshot. No host, renderer or global theme state is required.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    colors: Colors,
    classic: ClassicColors,
    metrics: Metrics,
}

impl Theme {
    pub fn colors(&self) -> &Colors {
        &self.colors
    }

    pub fn classic_colors(&self) -> &ClassicColors {
        &self.classic
    }

    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// Apply to the entire tab, button or toggle after painting its layers.
    /// The session separately enforces input eligibility.
    pub fn control_opacity(&self, enabled: bool) -> f32 {
        if enabled { 1.0 } else { 0.4 }
    }
}
