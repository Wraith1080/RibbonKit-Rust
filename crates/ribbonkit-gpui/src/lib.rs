//! A retained classic ribbon view for GPUI applications.
#![forbid(unsafe_code)]

mod accessibility;
mod focus;
mod input;
#[cfg(test)]
mod interaction_tests;
mod presentation;
mod resources;
mod ribbon;
mod view;
mod viewport;

pub use resources::{OptionsError, RibbonOptions, RibbonResources};
pub use ribbon::{Ribbon, RibbonDiagnostics, SelectionChanged};
