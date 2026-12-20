//! The parent assigns width after Render. Fit once that width is known, then
//! prepaint the real subtree under the current mask and dispatch parent.
use crate::{Ribbon, presentation::Node};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Style, WeakEntity, Window, prelude::*, relative, size,
};
use ribbonkit_core::{GroupId, GroupTier, Target};
use ribbonkit_themes::layout::{ClassicLayout, GroupBox, GroupFace, MeasuredClassic, RibbonLayout};
use std::collections::HashMap;

/// Last arranged inline body. All widths and offsets are logical pixels.
/// Collected on demand, without scheduling a frame or measuring text.
#[derive(Clone, Debug, PartialEq)]
pub struct RibbonFit {
    pub viewport: f32,
    pub extent: f32,
    pub body_offset: f32,
    pub strip_offset: f32,
    pub groups: Vec<(GroupId, GroupTier)>,
}

pub(super) struct Inline {
    plan: MeasuredClassic,
    tiers: Vec<GroupTier>,
    prefix: usize,
    allocation: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
}

impl Inline {
    pub fn suspend(&mut self) {
        self.allocation = None;
    }

    pub fn new(plan: MeasuredClassic, nodes: &mut HashMap<Target, Node>) -> (RibbonLayout, Self) {
        let mut tiers = Vec::new();
        let full = plan.arrange(f32::INFINITY, &mut tiers).unwrap();
        let mut layout = RibbonLayout {
            strip: full.strip,
            headers: full.headers.to_vec(),
            marker: full.marker,
            ..Default::default()
        };
        publish(&full, &mut layout, nodes);
        (
            layout,
            Self {
                plan,
                tiers,
                prefix: 0,
                allocation: None,
            },
        )
    }

    fn fit(
        &mut self,
        bounds: Bounds<Pixels>,
        clip: Bounds<Pixels>,
        layout: &mut RibbonLayout,
        nodes: &mut HashMap<Target, Node>,
    ) -> bool {
        let old = self.allocation.replace((bounds, clip));
        let moved = old.is_some_and(|previous| previous != (bounds, clip));
        if old.is_some_and(|(b, _)| b.size.width == bounds.size.width) {
            return moved;
        }
        let fit = self
            .plan
            .arrange(f32::from(bounds.size.width).max(0.), &mut self.tiers)
            .expect("nonnegative allocation");
        if self.prefix == fit.prefix_len {
            return moved;
        }
        self.prefix = fit.prefix_len;
        publish(&fit, layout, nodes);
        true
    }
}

// Inline sizing never changes membership. Only a new prefix needs to
// translate the cached group-local rectangles into the navigation/paint frame.
fn publish(fit: &ClassicLayout<'_>, layout: &mut RibbonLayout, nodes: &mut HashMap<Target, Node>) {
    layout.body = fit.body;
    layout.groups.clear();
    for placed in fit.groups() {
        let GroupFace::Expanded { content, sizes } = placed.face else {
            unreachable!("inline measurement excludes collapsed groups")
        };
        let place = |rect| placed.place(rect);
        let items = content
            .items
            .iter()
            .zip(sizes)
            .map(|(button, &size)| {
                nodes
                    .get_mut(&Target::Placement(button.id.clone()))
                    .unwrap()
                    .select(size);
                let mut item = button.clone();
                item.outer = place(item.outer);
                item.target = place(item.target);
                item.chrome = place(item.chrome);
                item.icon = item.icon.map(place);
                item.label = item.label.map(place);
                item
            })
            .collect();
        let launcher = content.launcher.clone().map(|mut launcher| {
            launcher.target = place(launcher.target);
            launcher
        });
        layout.groups.push(GroupBox {
            id: placed.id.clone(),
            bounds: placed.bounds,
            separator: placed.separator,
            caption: place(content.caption),
            launcher,
            items,
        });
    }
}

impl Ribbon {
    /// Useful whole-ribbon thresholds, widest first, for an inline layout.
    pub fn inline_widths(&self) -> Option<impl DoubleEndedIterator<Item = f32> + '_> {
        Some(self.view.inline.as_ref()?.plan.widths())
    }

    /// Read after prepaint. None for a fixed or suspended mount or before its first fit.
    pub fn inline_fit(&self) -> Option<RibbonFit> {
        let inline = self.view.inline.as_ref()?;
        inline.allocation?;
        if self.suspended {
            return None;
        }
        Some(RibbonFit {
            viewport: self.body.width(),
            extent: self.body.extent(),
            body_offset: self.body.offset(),
            strip_offset: self.strip.offset(),
            groups: self
                .view
                .layout
                .groups
                .iter()
                .zip(&inline.tiers)
                .map(|(group, &tier)| (group.id.clone(), tier))
                .collect(),
        })
    }
}

pub(super) struct FittedRibbon {
    pub ribbon: WeakEntity<Ribbon>,
    pub height: Pixels,
    pub focused: Option<Target>,
}

impl Element for FittedRibbon {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.).into(), self.height.into()),
            flex_shrink: 0.,
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let clip = window.content_mask().bounds;
        // Publish only transient geometry. End the entity borrow before GPUI
        // descends into the controls. No session writes, focus changes or notify.
        let mut child = self
            .ribbon
            .update(cx, |r, cx| {
                let view = &mut r.view;
                if view
                    .inline
                    .as_mut()?
                    .fit(bounds, clip, &mut view.layout, &mut view.nodes)
                {
                    r.invalidate_input();
                }
                Some(r.tree(self.focused.as_ref(), cx).into_any_element())
            })
            .ok()??;
        child.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
        child.prepaint_at(bounds.origin, window, cx);
        Some(child)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        child: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}
