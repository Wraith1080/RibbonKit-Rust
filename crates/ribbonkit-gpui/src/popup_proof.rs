//! M4-A diagnostic only. Two fixed descendants on one real flyout placement.
//! The mount is identified by WeakEntity, the openings by their epochs.
use crate::{Ribbon, accessibility::Control, view::ink};
use gpui::{
    AvailableSpace, Bounds, Context, Div, FocusHandle, Pixels, Point, Role, Stateful, Window,
    accesskit::Action, canvas, div, point, prelude::*, px, size,
};
use ribbonkit_core::{PlacementId, Target};
use ribbonkit_themes::{Rect, layout::ButtonBox};
use std::{cell::Cell, rc::Rc};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Path {
    generation: u64,
    body: Option<u64>,
    group: u64,
    cards: Vec<u64>,
}

impl Path {
    fn contains(&self, ancestor: &Self) -> bool {
        self.generation == ancestor.generation
            && self.body == ancestor.body
            && self.group == ancestor.group
            && self.cards.starts_with(&ancestor.cards)
    }
}

type BoxPx = Bounds<Pixels>;

struct Level {
    epoch: u64,
    focus: FocusHandle,
    bounds: Rc<Cell<BoxPx>>,
}

impl Level {
    fn new(epoch: u64, cx: &Context<Ribbon>) -> Self {
        Self {
            epoch,
            focus: cx.focus_handle(),
            bounds: Rc::default(),
        }
    }
}

pub(super) struct Proof {
    target: PlacementId,
    // Zero is the arrow. Each additional row owns a separate deferred draw.
    levels: Vec<Level>,
    next: u64,
}

fn top_hit(
    rects: impl DoubleEndedIterator<Item = BoxPx> + ExactSizeIterator,
    p: Point<Pixels>,
) -> Option<usize> {
    rects
        .enumerate()
        .rev()
        .find(|(_, b)| b.contains(&p))
        .map(|(i, _)| i)
}

impl Proof {
    pub fn new(target: PlacementId, cx: &Context<Ribbon>) -> Self {
        Self {
            target,
            levels: vec![Level::new(0, cx)],
            next: 1,
        }
    }

    pub fn hit(&self, p: Point<Pixels>) -> Option<usize> {
        top_hit(self.levels.iter().map(|l| l.bounds.get()), p)
    }

    pub fn focused(&self, w: &Window) -> bool {
        self.levels.iter().any(|l| l.focus.is_focused(w))
    }
}

impl Ribbon {
    /// Opt-in showcase experiment. Configure once before mounting.
    #[doc(hidden)]
    pub fn enable_popup_proof(&mut self, target: PlacementId) {
        self.groups.proof_target = Some(target);
    }

    /// Diagnostic readback independent of the HWND's foreground status.
    #[doc(hidden)]
    pub fn popup_proof_focus(&self, w: &Window) -> Option<&'static str> {
        if let Some(proof) = self.proof()
            && let Some(index) = proof.levels.iter().position(|l| l.focus.is_focused(w))
        {
            return Some(["arrow", "more", "run"][index]);
        }
        match self.focused_target(w)? {
            Target::Group(_) => Some("group"),
            Target::Tab(_) => Some("tab"),
            Target::Placement(_) => Some("placement"),
            _ => None,
        }
    }

    fn proof(&self) -> Option<&Proof> {
        self.groups.open.as_ref()?.proof.as_ref()
    }

    pub(super) fn proof_path(&self) -> Option<Path> {
        let f = self.groups.open.as_ref()?;
        let proof = f.proof.as_ref()?;
        Some(Path {
            generation: self.generation,
            body: self.temporary_epoch(),
            group: f.epoch,
            cards: proof.levels.iter().skip(1).map(|l| l.epoch).collect(),
        })
    }

    fn proof_live(&self, path: &Path) -> bool {
        !self.suspended
            && self.proof_path().is_some_and(|live| live.contains(path))
            && self.proof().is_some_and(|p| {
                self.handles
                    .contains_key(&Target::Placement(p.target.clone()))
            })
    }

    fn set_depth(&mut self, depth: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.cancel_press(cx);
        let Some(p) = self.groups.open.as_mut().and_then(|f| f.proof.as_mut()) else {
            return;
        };
        p.levels.truncate(depth + 1);
        while p.levels.len() <= depth {
            p.levels.push(Level::new(p.next, cx));
            p.next += 1;
        }
        w.focus(&p.levels[depth].focus, cx);
        cx.notify();
    }

    pub(super) fn proof_escape(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let depth = self.proof().unwrap().levels.len() - 1;
        if depth == 0 {
            self.close_group(w, cx);
        } else {
            self.set_depth(depth - 1, w, cx);
        }
    }

    pub(super) fn leave_proof(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let primary = Target::Placement(self.proof().unwrap().target.clone());
        self.set_depth(0, w, cx);
        if let Some(handle) = self.handles.get(&primary) {
            w.focus(handle, cx);
        }
    }

    pub(super) fn proof_split(
        &self,
        item: &ButtonBox,
        parent: Rect,
        cx: &Context<Self>,
    ) -> Option<Control> {
        let proof = self.proof().filter(|p| p.target == item.id)?;
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let rect = item.target;
        let width = rect.width - 24.;
        if width <= 0. || !self.handles.contains_key(&key) {
            return None;
        }
        let primary = Rect { width, ..rect };
        let arrow = Rect {
            start: rect.start + width,
            width: 24.,
            ..rect
        };
        let c = self.options.theme.colors();
        let rtl = self.options.direction == ribbonkit_themes::Direction::Rtl;
        let mut leaf = self.leaf(&key, primary, rect, cx);
        let primary_path = self.proof_path()?;
        let metrics = self.options.theme.metrics();
        let font = metrics.font;
        leaf.button = leaf
            .button
            .font_family(font.family)
            .text_size(px(font.size))
            .flex()
            .justify_center()
            .items_center()
            .on_key_down(cx.listener(move |r, ev: &gpui::KeyDownEvent, w, cx| {
                if ev.keystroke.key == "f4"
                    && !ev.keystroke.modifiers.modified()
                    && r.proof_live(&primary_path)
                {
                    r.set_depth(1, w, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                self.chrome(&key, primary, primary, metrics.control_radius)
                    .when(rtl, |d| d.rounded_l(px(0.)))
                    .when(!rtl, |d| d.rounded_r(px(0.))),
            )
            .child(div().child(node.name.clone()));
        let leaf = self.outline(leaf, &key, primary, primary, metrics.control_radius);
        let path = self.proof_path()?;
        let button = self
            .proof_button(proof, 0, self.place(arrow, rect), cx)
            .when(rtl, |d| d.rounded_r(px(0.)))
            .when(!rtl, |d| d.rounded_l(px(0.)))
            .child(
                div()
                    .absolute()
                    .when(rtl, |d| d.right_0())
                    .when(!rtl, |d| d.left_0())
                    .top(px(3.))
                    .bottom(px(3.))
                    .w(px(1.))
                    .bg(ink(c.body_border)),
            )
            .on_mouse_down_out(cx.listener(move |r, ev: &gpui::MouseDownEvent, w, cx| {
                // An ordinary group item gets this same press. Retire only the
                // descendants before its listener takes focus.
                if !path.cards.is_empty()
                    && r.proof_path().as_ref() == Some(&path)
                    && r.groups
                        .open
                        .as_ref()
                        .is_some_and(|f| f.bounds.contains(&ev.position))
                    && r.proof().unwrap().hit(ev.position).is_none()
                {
                    r.set_depth(0, w, cx);
                }
            }));
        Some(Control::new(
            self.place(rect, parent)
                .id(format!("{}/split", node.id))
                .child(leaf)
                .child(button),
            true,
        ))
    }

    fn proof_button(
        &self,
        proof: &Proof,
        depth: usize,
        base: Div,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let level = &proof.levels[depth];
        let key = Target::Placement(proof.target.clone());
        let node = &self.view.nodes[&key];
        let id = format!("{}/{}", node.id, ["arrow", "more", "run"][depth]);
        let name = match depth {
            0 => format!("{} options", node.name),
            1 => "More options".to_string(),
            _ => node.name.to_string(),
        };
        let c = self.options.theme.colors();
        let mut path = self.proof_path().unwrap();
        path.cards.truncate(depth);
        let owner = cx.weak_entity();
        let route = path.clone();
        let activate = move |w: &mut Window, a: &mut gpui::App| {
            let Some(entity) = owner.upgrade() else {
                return;
            };
            let r = entity.read(a);
            if !r.proof_live(&route) {
                return;
            }
            if depth == 2 {
                let target = r.proof().unwrap().target.clone();
                Ribbon::activate_placement(&entity, target, w, a);
            } else {
                let expanded = r.proof().unwrap().levels.len() > depth + 1;
                entity.update(a, |r, cx| {
                    r.set_depth(if expanded { depth } else { depth + 1 }, w, cx)
                });
            }
        };
        let click = activate.clone();
        let focus = path.clone();
        let owner = cx.weak_entity();
        let mut button = base
            .id(format!("{id}/{}/{}", path.group, level.epoch))
            .accessibility_id(id)
            .role(Role::Button)
            .aria_label(name.clone())
            .track_focus(&level.focus)
            .flex()
            .items_center()
            .justify_center()
            .text_color(ink(c.primary_text))
            .cursor_pointer()
            .rounded(px(self.options.theme.metrics().control_radius))
            .when(proof.levels.len() > depth + 1, |s| s.bg(ink(c.pressed)))
            .hover(move |s| s.bg(ink(c.hover)))
            .active(move |s| s.bg(ink(c.pressed)))
            .focus_visible(move |s| s.border_1().border_color(ink(c.primary_text)))
            .child(match depth {
                0 => "▸".to_string(),
                1 => format!("{name}    ›"),
                _ => name,
            })
            .on_click(move |_, w, a| click(w, a))
            .on_a11y_action(Action::Click, move |_, w, a| activate(w, a))
            .on_a11y_action(Action::Focus, move |_, w, a| {
                let _ = owner.update(a, |r, cx| {
                    if r.proof_live(&focus) {
                        w.focus(&r.proof().unwrap().levels[depth].focus, cx);
                    }
                });
            });
        if depth < 2 {
            let expand = path;
            let collapse = self.proof_path().unwrap();
            let expanded = proof.levels.len() > depth + 1;
            let owner = cx.weak_entity();
            let close = owner.clone();
            button = button
                .aria_expanded(expanded)
                .on_a11y_action(Action::Expand, move |_, w, a| {
                    let _ = owner.update(a, |r, cx| {
                        if r.proof_live(&expand) && r.proof().unwrap().levels.len() == depth + 1 {
                            r.set_depth(depth + 1, w, cx);
                        }
                    });
                })
                .on_a11y_action(Action::Collapse, move |_, w, a| {
                    let _ = close.update(a, |r, cx| {
                        if expanded && r.proof_path().as_ref() == Some(&collapse) {
                            r.set_depth(depth, w, cx);
                        }
                    });
                });
        }
        let bounds = level.bounds.clone();
        let child = (proof.levels.len() > depth + 1).then(|| {
            // Keep the card's border, padding and shadow outside the interactive row.
            let m = self.options.theme.metrics().flyout;
            let row = self.proof_button(proof, depth + 1, div().relative().size_full(), cx);
            let surface = self
                .flyout_surface()
                .border(px(m.border))
                .border_color(ink(self.options.theme.classic_colors().flyout_border))
                .p(px(m.padding.start))
                .child(row);
            (
                surface.into_any_element(),
                proof.levels[depth + 1].bounds.clone(),
            )
        });
        button.child(
            canvas(
                move |rect, w, a| {
                    if depth == 0 {
                        bounds.set(rect);
                    }
                    if let Some((mut panel, panel_bounds)) = child {
                        let anchor = bounds.get();
                        // Deliberate overlap tests paint and input ordering at the seam.
                        let client = w.viewport_size();
                        let extent = size(px(166.).min(client.width), px(42.).min(client.height));
                        let origin = point(
                            (anchor.right() - px(6.))
                                .min(client.width - extent.width)
                                .max(px(0.)),
                            (anchor.top() + px(4.))
                                .min(client.height - extent.height)
                                .max(px(0.)),
                        );
                        // A press in the margin belongs to the popup, never to a row behind it.
                        panel_bounds.set(BoxPx::new(origin, extent));
                        panel.layout_as_root(extent.map(AvailableSpace::Definite), w, a);
                        w.defer_draw(panel, origin, 3 + depth, None);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
    }
}
