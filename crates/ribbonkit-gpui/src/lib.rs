//! A retained classic ribbon view for GPUI applications.
#![forbid(unsafe_code)]

mod accessibility;
mod input;
mod presentation;
mod resources;
mod ribbon;
mod view;
mod viewport;

pub use resources::{OptionsError, RibbonOptions, RibbonResources};
pub use ribbon::{Ribbon, RibbonDiagnostics, SelectionChanged};
