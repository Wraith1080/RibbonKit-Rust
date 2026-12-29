//! A retained classic ribbon view for GPUI applications.
#![forbid(unsafe_code)]

mod accessibility;
mod fitting;
mod flyout;
mod focus;
mod input;
#[cfg(test)]
mod interaction_tests;
mod menu;
mod minimized;
mod options;
#[cfg(feature = "popup-proof")]
mod popup_proof;
mod presentation;
mod resources;
mod ribbon;
mod split;
mod transitions;
mod value;
mod view;
mod viewport;

pub use fitting::RibbonFit;
pub use minimized::MinimizedChanged;
pub use resources::{MenuFace, OptionsError, RibbonOptions, RibbonResources, ScrollAction};
pub use ribbon::{Ribbon, RibbonDiagnostics, SelectionChanged};
pub use ribbonkit_themes::SplitPart;
pub use viewport::{ScrollPosition, ScrollState};
