//! The GPUI 0.3 div builder exposes toggled state but has no disabled setter.
//! Forward the existing element unchanged and complete its own AccessKit node.
//! Keeping the original ID avoids a second, nested automation control.
use gpui::{
    App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    Role, SharedString, Stateful, Window, accesskit,
};

pub(super) struct Control {
    pub clip: Option<crate::viewport::Scroll>,
    pub menu_clip: Option<accesskit::Rect>,
    pub button: Stateful<Div>,
    pub enabled: bool,
    snap_edges: bool,
    pub required: bool,
    pub help: Option<SharedString>,
    pub language: Option<SharedString>,
}

impl Control {
    pub fn new(button: Stateful<Div>, enabled: bool) -> Self {
        Self {
            button,
            enabled,
            snap_edges: false,
            clip: None,
            menu_clip: None,
            required: false,
            language: None,
            help: None,
        }
    }

    /// Joined parts share a physical edge. Avoid a one-pixel gap in clients
    /// that round a fractional origin and extent separately.
    pub fn snap_edges(mut self) -> Self {
        self.snap_edges = true;
        self
    }

    pub fn clipped(mut self, viewport: &crate::viewport::Scroll) -> Self {
        self.clip = Some(viewport.clone());
        self
    }
}

impl Element for Control {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.button)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.button.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.button.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.button.write_a11y_info(node);
        if let Some(help) = &self.help {
            node.set_description(help.to_string());
        }
        if let Some(language) = &self.language {
            node.set_language(language.to_string());
        }
        if let Some(clip) = &self.clip {
            clip.clip(node);
        }
        if let Some(clip) = self.menu_clip
            && let Some(bounds) = node.bounds()
        {
            let visible = bounds.intersect(clip);
            if visible.is_empty() {
                node.clear_bounds();
            } else {
                node.set_bounds(visible);
            }
        }
        if self.snap_edges
            && let Some(b) = node.bounds()
        {
            let bounds =
                accesskit::Rect::new(b.x0.round(), b.y0.round(), b.x1.round(), b.y1.round());
            if bounds.is_empty() {
                node.clear_bounds();
            } else {
                node.set_bounds(bounds);
            }
        }
        if self.required {
            node.set_required();
        }
        if !self.enabled {
            node.set_disabled();
            node.clear_actions();
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.button.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.button
            .prepaint(id, inspector, bounds, state, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.button
            .paint(id, inspector, bounds, state, prepaint, window, cx);
    }
}
