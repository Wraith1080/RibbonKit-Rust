use gpui::{App, FocusHandle, SharedString};
use ribbonkit_core::{ControlSize, Label, Placement, PlacementId, Target};
use ribbonkit_themes::{Direction, Office2024, Theme};
use std::{collections::HashMap, fmt, fmt::Write};

/// Logical scroll actions. Start is on the right in RTL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollAction {
    StripStart,
    StripEnd,
    BodyStart,
    BodyEnd,
    FlyoutStart,
    FlyoutEnd,
}

impl ScrollAction {
    pub(super) fn start(self) -> bool {
        matches!(self, Self::StripStart | Self::BodyStart | Self::FlyoutStart)
    }

    pub(super) fn strip(self) -> bool {
        matches!(self, Self::StripStart | Self::StripEnd)
    }
}

/// Decorative content for a measured menu slot. The surrounding row owns all
/// input, focus and accessibility. Describe meaningful colors in the row label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuFace {
    /// One to eight samples, in logical order.
    Swatches(Vec<ribbonkit_themes::Rgb>),
    /// A host icon key registered with RibbonResources::icon.
    Icon(String),
}

/// Host-owned translations and trusted, versioned SVG asset paths.
/// Empty overrides fall back to the authored content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RibbonResources {
    locale: SharedString,
    pub(super) tab_list_name: Option<SharedString>,
    text: HashMap<String, SharedString>,
    names: HashMap<Target, SharedString>,
    arrow_names: HashMap<PlacementId, SharedString>,
    scroll_names: HashMap<ScrollAction, SharedString>,
    minimize_names: [Option<SharedString>; 2],
    icons: HashMap<String, SharedString>,
    slots: HashMap<String, MenuFace>,
}

impl RibbonResources {
    /// A BCP 47 tag inherited by the ribbon's AccessKit subtree.
    /// Pass an empty string to inherit the application's language.
    pub fn new(locale: impl Into<SharedString>) -> Self {
        Self {
            locale: locale.into(),
            ..Self::default()
        }
    }

    /// Register a bounded, inert preview. Missing or empty faces use text alone.
    pub fn menu_slot(mut self, key: impl Into<String>, mut face: MenuFace) -> Self {
        if let MenuFace::Swatches(colors) = &mut face {
            colors.truncate(8);
        }
        self.slots.insert(key.into(), face);
        self
    }

    pub(super) fn slot(&self, key: &str, icons: &Icons) -> Option<&MenuFace> {
        self.slots.get(key).filter(|face| match face {
            MenuFace::Swatches(colors) => !colors.is_empty(),
            MenuFace::Icon(key) => icons.menu(key).is_some(),
        })
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Localize a split's expander independently from its primary command.
    pub fn split_arrow_name(
        mut self,
        id: impl Into<PlacementId>,
        name: impl Into<SharedString>,
    ) -> Self {
        self.arrow_names.insert(id.into(), name.into());
        self
    }

    pub(super) fn arrow_label(&self, id: &PlacementId, primary: &str) -> SharedString {
        self.arrow_names
            .get(id)
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| format!("{primary} options").into())
    }

    /// Override the accessible name of a scroll button. Blank names use English.
    pub fn scroll_name(mut self, action: ScrollAction, name: impl Into<SharedString>) -> Self {
        self.scroll_names.insert(action, name.into());
        self
    }

    /// Localized accessible names for the two actions of the minimize toggle.
    pub fn minimize_names(
        mut self,
        minimize: impl Into<SharedString>,
        restore: impl Into<SharedString>,
    ) -> Self {
        self.minimize_names = [Some(minimize.into()), Some(restore.into())];
        self
    }

    pub(super) fn minimize_label(&self, minimized: bool) -> SharedString {
        self.minimize_names[usize::from(minimized)]
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if minimized {
                    "Restore ribbon"
                } else {
                    "Minimize ribbon"
                }
                .into()
            })
    }

    pub(super) fn scroll_label(&self, action: ScrollAction) -> SharedString {
        self.scroll_names
            .get(&action)
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| match action {
                ScrollAction::StripStart => "Scroll tabs backward".into(),
                ScrollAction::StripEnd => "Scroll tabs forward".into(),
                ScrollAction::BodyStart => "Scroll ribbon backward".into(),
                ScrollAction::BodyEnd => "Scroll ribbon forward".into(),
                ScrollAction::FlyoutStart => "Scroll group backward".into(),
                ScrollAction::FlyoutEnd => "Scroll group forward".into(),
            })
    }

    /// Optional localized name for the tab strip, separate from the ribbon name.
    pub fn tab_list_name(mut self, name: impl Into<SharedString>) -> Self {
        let name = name.into();
        self.tab_list_name = (!name.trim().is_empty()).then_some(name);
        self
    }

    pub(super) fn language(&self) -> Option<SharedString> {
        (!self.locale.trim().is_empty()).then(|| self.locale.clone())
    }

    pub fn text(mut self, key: impl Into<String>, value: impl Into<SharedString>) -> Self {
        self.text.insert(key.into(), value.into());
        self
    }

    /// Use the source command for items, the placement for launchers and
    /// the group for its caption, collapsed opener and flyout.
    pub fn accessible_name(mut self, target: Target, value: impl Into<SharedString>) -> Self {
        self.names.insert(target, value.into());
        self
    }

    pub fn icon(mut self, key: impl Into<String>, path: impl Into<SharedString>) -> Self {
        self.icons.insert(key.into(), path.into());
        self
    }

    pub(super) fn label(&self, target: &Target, label: &Label) -> (SharedString, SharedString) {
        let localized = label
            .localization_key
            .as_ref()
            .and_then(|k| self.text.get(k))
            .filter(|s| !s.trim().is_empty());
        let display = localized
            .cloned()
            .unwrap_or_else(|| label.fallback.clone().into());
        let name = self
            .names
            .get(target)
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| {
                let name = label.accessible_text(localized.map(|s| s.as_ref()));
                if name == display.as_ref() {
                    display.clone()
                } else {
                    name.to_owned().into()
                }
            });
        (display, name)
    }

    pub(super) fn validate_icons(&self, cx: &App) -> Icons {
        let mut valid = HashMap::new();
        let paths = self
            .icons
            .iter()
            .filter(|(_, path)| {
                *valid.entry((*path).clone()).or_insert_with(|| {
                    !path.trim().is_empty()
                        && cx
                            .asset_source()
                            .load(path)
                            .ok()
                            .flatten()
                            .is_some_and(|data| cx.svg_renderer().parse_svg(&data).is_ok())
                })
            })
            .map(|(key, path)| (key.clone(), path.clone()))
            .collect();
        Icons(paths)
    }

    pub(super) fn same_icons(&self, other: &Self) -> bool {
        self.icons == other.icons
    }
}

pub(super) struct Icons(HashMap<String, SharedString>);

impl Icons {
    pub fn menu(&self, key: &str) -> Option<&SharedString> {
        self.0.get(key)
    }
    pub fn group(&self, group: &ribbonkit_core::Group) -> Option<&SharedString> {
        self.0.get(group.collapsed_icon.as_ref()?)
    }

    pub fn resolve(&self, item: &Placement, size: ControlSize) -> Option<&SharedString> {
        item.icon_for(size)
            .and_then(|key| self.0.get(key))
            .or_else(|| item.icon.as_ref().and_then(|key| self.0.get(key)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsError {
    EmptyInstance,
    EmptyName,
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyInstance => "ribbon instance key cannot be blank",
            Self::EmptyName => "ribbon accessible name cannot be blank",
        })
    }
}
impl std::error::Error for OptionsError {}

/// Give each sibling a distinct, stable instance key, independent of its name.
pub struct RibbonOptions {
    pub(super) ids: Ids,
    pub(super) name: SharedString,
    pub(super) theme: Theme,
    pub(super) direction: Direction,
    pub(super) resources: RibbonResources,
    pub(super) fallback: Option<FocusHandle>,
    pub(super) diagnostics: bool,
    pub(super) reduce_motion: bool,
    pub(super) minimizable: bool,
}

impl RibbonOptions {
    pub fn try_new(instance: &str, name: impl Into<SharedString>) -> Result<Self, OptionsError> {
        if instance.trim().is_empty() {
            return Err(OptionsError::EmptyInstance);
        }
        let name = name.into();
        if name.trim().is_empty() {
            return Err(OptionsError::EmptyName);
        }
        Ok(Self {
            ids: Ids::new(instance),
            name,
            theme: Office2024::default().resolve(),
            direction: Direction::Ltr,
            resources: RibbonResources::default(),
            fallback: None,
            diagnostics: false,
            reduce_motion: false,
            minimizable: false,
        })
    }
    pub fn theme(mut self, value: Theme) -> Self {
        self.theme = value;
        self
    }
    pub fn direction(mut self, value: Direction) -> Self {
        self.direction = value;
        self
    }
    pub fn resources(mut self, value: RibbonResources) -> Self {
        self.resources = value;
        self
    }
    pub fn fallback_focus(mut self, value: FocusHandle) -> Self {
        self.fallback = Some(value);
        self
    }

    /// Enable per-mount counters returned by [`crate::Ribbon::diagnostics`].
    pub fn diagnostics(mut self, enabled: bool) -> Self {
        self.diagnostics = enabled;
        self
    }

    /// Disable glides on this mount. GPUI's app-wide preference always takes precedence.
    pub fn reduce_motion(mut self, value: bool) -> Self {
        self.reduce_motion = value;
        self
    }

    /// Offer a strip toggle and a primary header double-click. Defaults to off.
    pub fn minimizable(mut self, enabled: bool) -> Self {
        self.minimizable = enabled;
        self
    }
}

pub(super) struct Ids {
    prefix: String,
    pub root: SharedString,
    pub strip: SharedString,
    pub minimize: SharedString,
}

impl Ids {
    fn new(instance: &str) -> Self {
        let prefix = format!("rk/{}", escape(instance));
        Self {
            root: format!("{prefix}/root").into(),
            strip: format!("{prefix}/strip").into(),
            minimize: format!("{prefix}/minimize").into(),
            prefix,
        }
    }
    pub fn radio(&self, placement: &str, item: &str) -> SharedString {
        format!(
            "{}/placement/{}/item/{}",
            self.prefix,
            escape(placement),
            escape(item)
        )
        .into()
    }
    pub fn node(&self, kind: &str, id: &str) -> SharedString {
        format!("{}/{kind}/{}", self.prefix, escape(id)).into()
    }
}

fn escape(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => write!(out, "%{byte:02X}").unwrap(),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_size_resolves_usable_assets_without_changing_the_placement() {
        use ControlSize::{Large, Medium, Small};
        let mut item = Placement::new("item", "edit");
        item.icon = Some("regular".into());
        item.large_icon = Some("large".into());
        let mut icons = Icons(HashMap::from([
            ("regular".into(), "normal.svg".into()),
            ("large".into(), "large.svg".into()),
        ]));
        assert_eq!(icons.resolve(&item, Large).unwrap().as_ref(), "large.svg");
        for size in [Medium, Small] {
            assert_eq!(icons.resolve(&item, size).unwrap().as_ref(), "normal.svg");
        }
        icons.0.remove("regular");
        assert!(icons.resolve(&item, Small).is_none());
        item.icon = Some("large".into());
        item.large_icon = Some("missing".into());
        assert_eq!(icons.resolve(&item, Large).unwrap().as_ref(), "large.svg");
        assert_eq!(item.size, Large);
    }

    #[test]
    fn segments_are_injective_across_instances_roles_and_unicode() {
        let ids = Ids::new("x/y");
        let key = ids.node("placement", "A.%/~é");
        assert_eq!(key.as_ref(), "rk/x%2Fy/placement/A.%25%2F~%C3%A9");
        assert_ne!(key, ids.node("tab", "A.%/~é"));
        assert_ne!(key, Ids::new("x%2Fy").node("placement", "A.%/~é"));
        assert!(RibbonOptions::try_new(" ", "Ribbon").is_err());
        assert!(RibbonOptions::try_new("a", "  ").is_err());
    }

    #[test]
    fn override_and_translation_are_independent() {
        let mut label = Label::new("Bold");
        label.localization_key = Some("bold".into());
        label.accessible_name = Some("Bold text".into());
        let key = Target::Command("bold".into());
        let r = RibbonResources::new("id-ID")
            .text("bold", "Tebal")
            .accessible_name(key.clone(), " ");
        let (display, name) = r.label(&key, &label);
        assert_eq!(display.as_ref(), "Tebal");
        assert_eq!(name.as_ref(), "Bold text");
        let r = r
            .text("bold", " ")
            .accessible_name(key.clone(), "Teks tebal");
        let (display, name) = r.label(&key, &label);
        assert_eq!(display.as_ref(), "Bold");
        assert_eq!(name.as_ref(), "Teks tebal");
    }
}
