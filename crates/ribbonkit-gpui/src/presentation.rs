//! Resolve only the visible projection. Keep the current plan across host redraws.
use crate::{RibbonDiagnostics, RibbonOptions, resources::Icons};
use gpui::{SharedString, TextStyle, TruncateFrom, Window, WindowTextSystem, px};
use ribbonkit_core::{Label, Placement, PlacementRef, RibbonSession, Target};
use ribbonkit_themes::{
    Font, Size,
    layout::{Measure, RibbonLayout, TextRequest},
};
use std::collections::HashMap;

pub(super) struct Node {
    pub id: SharedString,
    pub element: SharedString,
    pub name: SharedString,
    pub display: SharedString,
    pub line_height: f32,
    pub wrapped: bool,
    pub icon: Option<SharedString>,
}

// A single current variant per measured occurrence. All theme-dependent text
// inputs arrive as a font and a wrap budget. Never key this by viewport width.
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
    entries: HashMap<Target, Measurement>,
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
        self.entries.retain(|key, _| session.state(key).is_ok());
    }
}

pub(super) struct Presentation {
    pub layout: RibbonLayout,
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
            cache,
        };
        let layout = options
            .theme
            .metrics()
            .layout(session, &mut measurer)
            .expect("finite GPUI text extents");
        let panel = session
            .selected_tab()
            .map(|tab| options.ids.node("panel", tab.as_str()));
        let mut order = Vec::new();
        order.extend(layout.headers.iter().map(|h| Target::Tab(h.id.clone())));
        for group in &layout.groups {
            for id in group
                .items
                .iter()
                .map(|item| &item.id)
                .chain(group.launcher.iter().map(|launcher| &launcher.id))
            {
                let target = Target::Placement(id.clone());
                // Icon-only buttons and launchers have names but no text measurement.
                if !measurer.nodes.contains_key(&target) {
                    let route = session.definition().resolve(id).unwrap();
                    let label = match route.placement {
                        PlacementRef::Item(_) => &route.command.unwrap().label,
                        PlacementRef::Launcher(launcher) => &launcher.label,
                    };
                    measurer.insert(&target, label);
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
            scale: window.scale_factor(),
            nodes: measurer.nodes,
            panel,
            order,
        }
    }
}

struct Measurer<'a> {
    options: &'a RibbonOptions,
    session: &'a RibbonSession,
    icons: &'a Icons,
    text: &'a WindowTextSystem,
    nodes: HashMap<Target, Node>,
    cache: &'a mut TextCache,
}

impl Measurer<'_> {
    fn insert(&mut self, target: &Target, label: &Label) {
        let ids = &self.options.ids;
        let mut source = target.clone();
        let mut icon = None;
        let mut binding = None;
        let id = match target {
            Target::Placement(id) => {
                let route = self.session.definition().resolve(id).unwrap();
                if let PlacementRef::Item(item) = route.placement {
                    source = Target::Command(item.command.clone());
                    icon = self.icons.resolve(item).cloned();
                }
                binding = route
                    .command
                    .map(|c| (c, matches!(route.placement, PlacementRef::Launcher(_))));
                ids.node("placement", id.as_str())
            }
            Target::Group(id) => ids.node("group", id.as_str()),
            Target::Tab(id) => ids.node("tab", id.as_str()),
            Target::Command(_) => unreachable!("sources have no view"),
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
                display,
                line_height: 0.,
                wrapped: false,
                icon,
            },
        );
    }
}

impl Measure for Measurer<'_> {
    fn has_icon(&mut self, item: &Placement) -> bool {
        self.icons.resolve(item).is_some()
    }

    fn text(&mut self, request: TextRequest<'_>) -> Size {
        self.insert(request.target, request.label);
        let node = self.nodes.get_mut(request.target).unwrap();
        if let Some(stats) = &mut self.cache.stats {
            stats.requests += 1;
        }
        if let Some(hit) = self.cache.entries.get(request.target)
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
        let extent = shape(self.text, node, request);
        self.cache.entries.insert(
            request.target.clone(),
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

fn shape(system: &WindowTextSystem, node: &mut Node, request: TextRequest<'_>) -> Size {
    let size = px(request.font.size);
    let style = TextStyle {
        font_family: request.font.family.into(),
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
