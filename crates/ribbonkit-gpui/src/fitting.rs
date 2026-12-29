//! The parent assigns width after Render. Fit once that width is known, then
//! prepaint the real subtree under the current mask and dispatch parent.
use crate::{Ribbon, presentation::Node};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Style, WeakEntity, Window, prelude::*, relative, size,
};
use ribbonkit_core::{GroupId, GroupTier, Target};
use ribbonkit_themes::{
    Rect,
    layout::{ClassicLayout, GroupBox, GroupFace, MeasuredClassic, OpenerBox, RibbonLayout},
};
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
    arranged: bool,
    pub collapsed: HashMap<GroupId, OpenerBox>,
}

impl Inline {
    pub fn suspend(&mut self) {
        self.allocation = None;
        self.arranged = false;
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
        let mut collapsed = HashMap::new();
        publish(&full, &mut layout, nodes, &mut collapsed, &plan);
        (
            layout,
            Self {
                plan,
                tiers,
                prefix: 0,
                allocation: None,
                arranged: false,
                collapsed,
            },
        )
    }

    pub fn restore(
        &mut self,
        old: &Self,
        scale: f32,
        layout: &mut RibbonLayout,
        nodes: &mut HashMap<Target, Node>,
    ) {
        if let Some((bounds, clip)) = old.allocation {
            self.fit(bounds, clip, layout, nodes, scale);
            // Keep the allocation through multiple updates before the next
            // frame (for example, changing both locale and density).
            self.arranged = false;
        }
    }

    pub fn full(&self, id: &GroupId) -> Option<GroupBox> {
        let f = self.plan.flyout(id)?;
        Some(GroupBox {
            id: id.clone(),
            bounds: Rect::new(0., 0., f.content_bounds.width, f.content_bounds.height),
            separator: Rect::default(),
            caption: f.content.caption,
            items: f.content.items.clone(),
            launcher: f.content.launcher.clone(),
        })
    }

    fn fit(
        &mut self,
        bounds: Bounds<Pixels>,
        clip: Bounds<Pixels>,
        layout: &mut RibbonLayout,
        nodes: &mut HashMap<Target, Node>,
        scale: f32,
    ) -> bool {
        let old = self.allocation.replace((bounds, clip));
        let edges = |rect| crate::viewport::painted_edges(rect, scale);
        let moved = old.is_some_and(|(previous, mask)| {
            (previous != bounds && edges(previous) != edges(bounds))
                || (mask != clip && edges(mask) != edges(clip))
        });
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
        publish(&fit, layout, nodes, &mut self.collapsed, &self.plan);
        true
    }
}

// Translate only when the selected prefix changes. A collapsed row keeps
// the Full command faces ready for its single, separately hosted flyout.
fn publish(
    fit: &ClassicLayout<'_>,
    layout: &mut RibbonLayout,
    nodes: &mut HashMap<Target, Node>,
    collapsed: &mut HashMap<GroupId, OpenerBox>,
    plan: &MeasuredClassic,
) {
    layout.body = fit.body;
    layout.groups.clear();
    collapsed.clear();
    for (placed, variants) in fit.groups().zip(plan.groups()) {
        let place = |rect| placed.place(rect);
        let (content, sizes) = match placed.face {
            GroupFace::Expanded { content, sizes } => (content, sizes),
            GroupFace::Collapsed(button) => {
                let GroupFace::Expanded { content, sizes } = &variants.variants()[0].face else {
                    unreachable!()
                };
                for (item, &size) in content.items.iter().zip(sizes) {
                    nodes
                        .get_mut(&Target::Placement(item.id.clone()))
                        .unwrap()
                        .select(size);
                }
                collapsed.insert(
                    placed.id.clone(),
                    OpenerBox {
                        target: place(button.target),
                        chrome: place(button.chrome),
                        focus: place(button.focus),
                        icon: button.icon.map(place),
                        label: place(button.label),
                        chevron: place(button.chevron),
                    },
                );
                layout.groups.push(GroupBox {
                    id: placed.id.clone(),
                    bounds: placed.bounds,
                    separator: placed.separator,
                    items: Vec::new(),
                    launcher: None,
                    caption: Rect::default(),
                });
                continue;
            }
        };
        let items = content
            .items
            .iter()
            .zip(sizes)
            .map(|(button, &size)| {
                nodes
                    .get_mut(&Target::Placement(button.id.clone()))
                    .unwrap()
                    .select(size);
                button.map_rects(place)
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
    pub(super) fn opener(&self, id: &GroupId) -> Option<&OpenerBox> {
        self.view.inline.as_ref()?.collapsed.get(id)
    }

    /// Useful whole-ribbon thresholds, widest first, for an inline layout.
    pub fn inline_widths(&self) -> Option<impl DoubleEndedIterator<Item = f32> + '_> {
        Some(self.view.inline.as_ref()?.plan.widths())
    }

    /// Widest measured threshold where the requested group leaves Full.
    /// This queries the existing plan without changing the mounted layout.
    pub fn first_reduced_width(&self, id: &GroupId) -> Option<f32> {
        let plan = &self.view.inline.as_ref()?.plan;
        let mut tiers = Vec::new();
        plan.widths().find(|&width| {
            plan.arrange(width, &mut tiers).is_ok_and(|frame| {
                frame
                    .groups()
                    .any(|group| group.id == id && group.tier != GroupTier::Full)
            })
        })
    }

    /// Read after prepaint. None for a fixed or suspended mount or before its first fit.
    pub fn inline_fit(&self) -> Option<RibbonFit> {
        let inline = self.view.inline.as_ref()?;
        if self.suspended || !inline.arranged || !self.body_visible() {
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
        // Resolve membership before descending. Keep authored session data
        // unchanged and reuse focus handles for surviving occurrences.
        let mut child = self
            .ribbon
            .update(cx, |r, cx| {
                let view = &mut r.view;
                if let Some(inline) = view.inline.as_mut() {
                    inline.arranged = true;
                    // Collapse is terminal within a group's reduction sequence.
                    // In a single plan nested prefixes with the same collapsed
                    // count therefore have exactly the same mounted children.
                    let before = inline.collapsed.len();
                    if inline.fit(bounds, clip, &mut view.layout, &mut view.nodes, view.scale) {
                        if before != inline.collapsed.len() {
                            r.reconcile_focus(None, window, cx);
                            self.focused = r.focused_target(window);
                            r.set_keyboard_focus(self.focused.as_ref(), window);
                        } else {
                            r.invalidate_input();
                        }
                    }
                }
                r.tree(self.focused.as_ref(), cx).into_any_element()
            })
            .ok()?;
        child.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
        child.prepaint_at(bounds.origin, window, cx);
        let entity = self.ribbon.upgrade()?;
        if entity.read(cx).is_temporary_body_open() || entity.read(cx).transitions.closing() {
            let overlay = entity.update(cx, |r, cx| {
                let Some(body) = r.temporary_bounds(bounds, clip, window) else {
                    r.close_temporary_body(window, cx);
                    r.transitions = Default::default();
                    return None;
                };
                r.surfaces.temporary = Some((bounds, body));
                Some((
                    r.temporary_panel(body, self.focused.as_ref(), cx)
                        .into_any_element(),
                    body,
                ))
            });
            if let Some((mut panel, body)) = overlay {
                panel.layout_as_root(body.size.map(AvailableSpace::Definite), window, cx);
                window.defer_draw(panel, body.origin, 1, None);
            }
        } else if entity.read(cx).groups.open.is_some() {
            defer_flyout(&self.ribbon, self.focused.as_ref(), window, cx);
        }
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

pub(super) fn defer_flyout(
    ribbon: &WeakEntity<Ribbon>,
    focused: Option<&Target>,
    window: &mut Window,
    cx: &mut App,
) {
    let overlay = ribbon
        .update(cx, |r, cx| r.arrange_flyout(focused, window, cx))
        .ok()
        .flatten();
    if let Some((mut panel, bounds)) = overlay {
        panel.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
        window.defer_draw(panel, bounds.origin, 2, None);
    }
}
