//! Resolve only the visible projection. Keep the current plan across host redraws.
use crate::{RibbonDiagnostics, RibbonOptions, fitting::Inline, resources::Icons};
use gpui::{SharedString, TextStyle, TruncateFrom, Window, WindowTextSystem, px};
use ribbonkit_core::{
    ControlSize, GroupReduction, GroupTier, Label, Placement, PlacementRef, RibbonSession, Target,
};
use ribbonkit_themes::{
    Font, Size,
    layout::{LayoutError, Measure, RibbonLayout, TextRequest, TextRole},
};
use std::collections::HashMap;

pub(super) const MENU_HEADING_WEIGHT: gpui::FontWeight = gpui::FontWeight::SEMIBOLD;

pub(super) struct Node {
    pub id: SharedString,
    pub element: SharedString,
    pub name: SharedString,
    label: SharedString,
    pub face: Face,
    pub opener: Option<Face>,
    alternatives: Vec<Face>,
}

pub(super) struct Face {
    size: Option<ControlSize>,
    pub display: SharedString,
    pub line_height: f32,
    pub wrapped: bool,
    pub icon: Option<SharedString>,
}

impl Node {
    // Keep stable names and bindings outside the size-specific display data.
    pub fn select(&mut self, size: ControlSize) {
        if self.face.size != Some(size) {
            let other = self
                .alternatives
                .iter_mut()
                .find(|f| f.size == Some(size))
                .expect("selected size was measured");
            std::mem::swap(&mut self.face, other);
        }
    }
}

// One current measurement per occurrence and role, independent of viewport width.
struct Measurement {
    text: SharedString,
    font: Font,
    wrap: Option<Size>,
    display: SharedString,
    line_height: f32,
    wrapped: bool,
    extent: Size,
}

#[derive(Default)]
pub(super) struct TextCache {
    entries: HashMap<(Target, TextRole), Measurement>,
    pub stats: Option<RibbonDiagnostics>,
}

impl TextCache {
    pub fn new(enabled: bool) -> Self {
        Self {
            stats: enabled.then(RibbonDiagnostics::default),
            ..Self::default()
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn prune(&mut self, session: &RibbonSession) {
        self.entries.retain(|(key, role), _| {
            if let (Target::Group(id), TextRole::Opener) = (key, role) {
                return session
                    .definition()
                    .group(id)
                    .is_some_and(|g| g.reduction.tiers().contains(&GroupTier::Collapsed));
            }
            if let (Target::Placement(id), TextRole::Command(size)) = (key, role) {
                return session.definition().resolve(id).is_some_and(|route| {
                    let PlacementRef::Item(item) = route.placement else {
                        return false;
                    };
                    route
                        .group
                        .reduction
                        .tiers()
                        .iter()
                        .any(|&tier| tier != GroupTier::Collapsed && item.size_for(tier) == *size)
                });
            }
            session.state(key).is_ok()
        });
    }
}

pub(super) struct Presentation {
    pub layout: RibbonLayout,
    pub error: Option<LayoutError>,
    pub inline: Option<Box<Inline>>,
    pub scale: f32,
    pub nodes: HashMap<Target, Node>,
    pub panel: Option<SharedString>,
    pub order: Vec<Target>,
}

impl Presentation {
    pub fn new(
        session: &RibbonSession,
        options: &RibbonOptions,
        icons: &Icons,
        window: &Window,
        cache: &mut TextCache,
    ) -> Self {
        let mut measurer = Measurer {
            options,
            session,
            icons,
            text: window.text_system(),
            nodes: HashMap::new(),
            extra: Default::default(),
            cache,
        };
        let metrics = options.theme.metrics();
        let adaptive = session
            .selected_tab()
            .and_then(|id| session.definition().tab(id))
            .is_some_and(|tab| {
                tab.groups
                    .iter()
                    .any(|group| group.reduction != GroupReduction::Fixed)
            });
        let measured = if adaptive {
            metrics.measure_classic(session, &mut measurer).map(|plan| {
                let (layout, inline) = Inline::new(plan, &mut measurer.nodes);
                (layout, Some(Box::new(inline)))
            })
        } else {
            metrics
                .layout(session, &mut measurer)
                .map(|layout| (layout, None))
        };
        // Withhold new faces until their input and accessibility paths land.
        let measured = measured.and_then(|(layout, inline)| {
            if let Some(item) = layout.groups.iter().flat_map(|g| &g.items).find(|item| {
                use ribbonkit_themes::layout::ItemParts;
                item.divider.is_some()
                    || !matches!(
                        item.parts,
                        ItemParts::Button | ItemParts::DropDown { .. } | ItemParts::Split { .. }
                    )
            }) {
                return Err(LayoutError::UnsupportedPlacement(item.id.clone()));
            }
            Ok((layout, inline))
        });
        let (layout, inline, error) = match measured {
            Ok((layout, inline)) => (layout, inline, None),
            Err(error) => {
                // Discard the partial body, including any earlier command nodes.
                // Keep the strip usable so the host can switch to a supported tab.
                measurer.nodes.clear();
                let headers = metrics
                    .layout_headers(session, &mut measurer)
                    .unwrap_or_default();
                (headers, None, Some(error))
            }
        };
        let panel = session
            .selected_tab()
            .filter(|_| error.is_none())
            .map(|tab| options.ids.node("panel", tab.as_str()));
        let mut order = Vec::new();
        order.extend(layout.headers.iter().map(|h| Target::Tab(h.id.clone())));
        for group in &layout.groups {
            // Keep group boundaries in the authored order for focus repair
            // even when the current fit only mounts the opener.
            if adaptive {
                order.push(Target::Group(group.id.clone()));
            }
            for id in group
                .items
                .iter()
                .map(|item| &item.id)
                .chain(group.launcher.iter().map(|launcher| &launcher.id))
            {
                let target = Target::Placement(id.clone());
                // Launchers have names but no text measurement.
                if !measurer.nodes.contains_key(&target) {
                    let route = session.definition().resolve(id).unwrap();
                    measurer.insert(&target, route.label);
                }
                order.push(target);
            }
        }
        if let Some(stats) = &mut measurer.cache.stats {
            stats.projections += 1;
            stats.entries = measurer.cache.entries.len();
        }
        Self {
            layout,
            error,
            inline,
            scale: window.scale_factor(),
            nodes: measurer.nodes,
            panel,
            order,
        }
    }
}

impl crate::Ribbon {
    pub(super) fn measure_dropdown(
        &mut self,
        owner: &ribbonkit_core::PlacementId,
        anchor: ribbonkit_themes::layout::PopupAnchor,
        w: &Window,
    ) -> Option<(ribbonkit_themes::layout::MenuLayout, MenuNodes)> {
        let mut host = Measurer {
            options: &self.options,
            session: &self.session,
            icons: &self.icons,
            text: w.text_system(),
            nodes: HashMap::new(),
            extra: Default::default(),
            cache: &mut self.cache,
        };
        let layout = self
            .options
            .theme
            .metrics()
            .measure_menu(&self.session, owner, anchor, w.scale_factor(), &mut host)
            .ok()??;
        if let Some(stats) = &mut host.cache.stats {
            stats.entries = host.cache.entries.len();
        }
        Some((
            layout,
            MenuNodes {
                rows: host.nodes,
                extra: host.extra,
            },
        ))
    }
}

pub(super) struct MenuNodes {
    pub rows: HashMap<Target, Node>,
    pub extra: MenuText,
}

#[derive(Default)]
pub(super) struct MenuText {
    pub sections: HashMap<ribbonkit_core::SectionId, (SharedString, Face)>,
    pub help: HashMap<Target, (SharedString, Face)>,
}

struct Measurer<'a> {
    extra: MenuText,
    options: &'a RibbonOptions,
    session: &'a RibbonSession,
    icons: &'a Icons,
    text: &'a WindowTextSystem,
    nodes: HashMap<Target, Node>,
    cache: &'a mut TextCache,
}

impl Measurer<'_> {
    fn auxiliary(&self, request: TextRequest<'_>) -> (SharedString, Face) {
        let display = self
            .options
            .resources
            .label(request.target, request.label)
            .0;
        let name = request
            .label
            .accessible_text(Some(&display))
            .to_owned()
            .into();
        (
            name,
            Face {
                size: None,
                icon: None,
                display: display.replace(['\n', '\r'], " ").into(),
                line_height: 0.,
                wrapped: false,
            },
        )
    }

    fn insert(&mut self, target: &Target, label: &Label) {
        let ids = &self.options.ids;
        let mut source = target.clone();
        let mut binding = None;
        let id = match target {
            Target::Placement(id) => {
                let route = self.session.definition().resolve(id).unwrap();
                if matches!(
                    route.placement,
                    PlacementRef::Item(_)
                        | PlacementRef::MenuRow(ribbonkit_core::MenuRow {
                            action: ribbonkit_core::MenuAction::Command { label: None, .. },
                            ..
                        })
                ) && let Some(command) = route.command
                {
                    source = Target::Command(command.id.clone());
                }
                binding = route
                    .command
                    .map(|c| (c, matches!(route.placement, PlacementRef::Launcher(_))));
                ids.node("placement", id.as_str())
            }
            Target::Group(id) => ids.node("group", id.as_str()),
            Target::Tab(id) => ids.node("tab", id.as_str()),
            Target::Command(_) | Target::Field(_) | Target::Choice(..) => {
                unreachable!("sources have no view")
            }
        };
        let (mut display, name) = self.options.resources.label(&source, label);
        // A queued request for a previous binding must not reach the new
        // command. Retire its GPUI provider but keep the public AutomationId.
        let element = if let Some((command, launcher)) = binding {
            let kind = if launcher { "launcher" } else { "item" };
            format!("{id}/{kind}/{:?}/{}", command.kind, command.id).into()
        } else {
            id.clone()
        };
        // GPUI's single-line shaper rejects hard breaks. Keep the full UIA name.
        if display.contains(['\n', '\r']) {
            display = display.replace(['\n', '\r'], " ").into();
        }
        self.nodes.insert(
            target.clone(),
            Node {
                id,
                element,
                name,
                label: display.clone(),
                opener: None,
                face: Face {
                    size: None,
                    display,
                    line_height: 0.,
                    wrapped: false,
                    icon: None,
                },
                alternatives: Vec::new(),
            },
        );
    }
}

impl Measure for Measurer<'_> {
    fn has_menu_slot(&mut self, key: &str) -> bool {
        self.options.resources.slot(key, self.icons).is_some()
    }
    fn section_text(&mut self, id: &ribbonkit_core::SectionId, request: TextRequest<'_>) -> Size {
        let (name, mut face) = self.auxiliary(request);
        let extent = shape(self.text, &mut face, request, TextRole::Section);
        self.extra.sections.insert(id.clone(), (name, face));
        extent
    }
    fn has_menu_icon(&mut self, key: &str) -> bool {
        self.icons.menu(key).is_some()
    }
    fn has_group_icon(&mut self, group: &ribbonkit_core::Group) -> bool {
        let icon = self.icons.group(group).cloned();
        let present = icon.is_some();
        let key = Target::Group(group.id.clone());
        self.nodes
            .get_mut(&key)
            .unwrap()
            .opener
            .as_mut()
            .unwrap()
            .icon = icon;
        present
    }

    fn has_icon(&mut self, item: &Placement) -> bool {
        self.has_icon_for(item, item.size)
    }

    fn has_icon_for(&mut self, item: &Placement, size: ControlSize) -> bool {
        // Called once per visible occurrence and size, even for icon-only Small.
        let key = Target::Placement(item.id.clone());
        if !self.nodes.contains_key(&key) {
            let route = self
                .session
                .definition()
                .resolve(&item.id)
                .expect("validated placement");
            self.insert(&key, route.label);
        }
        let node = self.nodes.get_mut(&key).unwrap();
        let icon = self.icons.resolve(item, size).cloned();
        let present = icon.is_some();
        let face = Face {
            size: Some(size),
            icon,
            display: node.label.clone(),
            line_height: 0.,
            wrapped: false,
        };
        let old = std::mem::replace(&mut node.face, face);
        if old.size.is_some() {
            node.alternatives.push(old);
        }
        present
    }

    fn text(&mut self, request: TextRequest<'_>) -> Size {
        let role = match request.target {
            Target::Tab(_) => TextRole::Header,
            Target::Group(_) => TextRole::Caption,
            _ => TextRole::Command(self.nodes[request.target].face.size.unwrap()),
        };
        self.text_for(request, role)
    }

    fn text_for(&mut self, request: TextRequest<'_>, role: TextRole) -> Size {
        if matches!(
            role,
            TextRole::Header
                | TextRole::Caption
                | TextRole::MenuTitle
                | TextRole::RichTitle
                | TextRole::MenuHeading
        ) {
            self.insert(request.target, request.label);
        }
        if role == TextRole::Help {
            let help = self.auxiliary(request);
            self.extra.help.insert(request.target.clone(), help);
        }
        let item = self.nodes.get_mut(request.target).unwrap();
        if role == TextRole::MenuHeading {
            // The heading shares the owner's placement ID but has its own accessible
            // label, independent of any host override on the opener.
            item.name = request
                .label
                .accessible_text(Some(&item.label))
                .to_owned()
                .into();
        }
        let node = if role == TextRole::Help {
            &mut self.extra.help.get_mut(request.target).unwrap().1
        } else if role == TextRole::Opener {
            item.opener.insert(Face {
                size: None,
                icon: None,
                display: item.label.clone(),
                line_height: 0.,
                wrapped: false,
            })
        } else {
            &mut item.face
        };
        let key = (request.target.clone(), role);
        if let Some(stats) = &mut self.cache.stats {
            stats.requests += 1;
        }
        if let Some(hit) = self.cache.entries.get(&key)
            && hit.text == node.display
            && hit.font == request.font
            && hit.wrap == request.wrap
        {
            node.display = hit.display.clone();
            node.line_height = hit.line_height;
            node.wrapped = hit.wrapped;
            return hit.extent;
        }
        if let Some(stats) = &mut self.cache.stats {
            stats.misses += 1;
        }
        let text = node.display.clone();
        let extent = shape(self.text, node, request, role);
        self.cache.entries.insert(
            key,
            Measurement {
                text,
                font: request.font,
                wrap: request.wrap,
                display: node.display.clone(),
                line_height: node.line_height,
                wrapped: node.wrapped,
                extent,
            },
        );
        extent
    }
}

fn shape(
    system: &WindowTextSystem,
    node: &mut Face,
    request: TextRequest<'_>,
    role: TextRole,
) -> Size {
    let size = px(request.font.size);
    let style = TextStyle {
        font_family: request.font.family.into(),
        font_weight: match role {
            TextRole::MenuHeading | TextRole::RichTitle | TextRole::Section => MENU_HEADING_WEIGHT,
            _ => gpui::FontWeight::default(),
        },
        ..Default::default()
    };
    let runs = [style.to_run(node.display.len())];
    let line = system.shape_line(node.display.clone(), size, &runs, None);
    let height = (f32::from(line.ascent) + f32::from(line.descent).abs())
        .max(request.font.size)
        .ceil();
    node.line_height = height;
    let natural = Size::new(line.width().into(), height);
    let Some(limit) = request.wrap else {
        return natural;
    };
    let count = request.line_limit(height);
    if count == 0 {
        node.display = SharedString::default();
        return Size::default();
    }
    if natural.width <= limit.width {
        return natural;
    }
    node.wrapped = true;
    let width = px(limit.width);
    let mut wrapper = system.line_wrapper(runs[0].font.clone(), size);
    let (display, runs) = wrapper.truncate_wrapped_line(
        node.display.clone(),
        width,
        count,
        "…",
        &runs,
        TruncateFrom::End,
    );
    node.display = display;
    if let Ok(lines) =
        system.shape_text(node.display.clone(), size, &runs, Some(width), Some(count))
        && let Some(wrapped) = lines.first()
    {
        let extent = wrapped.size(px(height));
        return Size::new(extent.width.into(), extent.height.into());
    }
    natural
}
