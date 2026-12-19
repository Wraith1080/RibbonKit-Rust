//! The GPUI 0.3 div builder exposes toggled state but has no disabled setter.
//! Forward the existing element unchanged and complete its own AccessKit node.
//! Keeping the original ID avoids a second, nested automation control.
use gpui::{
    App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    Role, Stateful, Window, accesskit,
};

pub(super) struct Control {
    pub clip: Option<crate::viewport::Scroll>,
    pub button: Stateful<Div>,
    pub enabled: bool,
    pub required: bool,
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
        if let Some(clip) = &self.clip {
            clip.clip(node);
        }
        if self.required {
            node.set_required();
        }
        if !self.enabled {
            node.set_disabled();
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
