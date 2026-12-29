//! One capture decision per mount. An overlay can extend outside both ancestors.
mod panel;
mod row;
#[cfg(test)]
mod tests;

use crate::{Ribbon, presentation::MenuNodes};
use gpui::{App, Bounds, Context, FocusHandle, Pixels, Point, Subscription, Window};
use ribbonkit_core::{Dismissal, Input, MAX_MENU_DEPTH, PlacementId, RibbonSession, Target};
use ribbonkit_themes::layout::MenuLayout;
use std::collections::HashMap;

type BoxPx = Bounds<Pixels>;

#[derive(Default)]
pub(super) struct Surfaces {
    pub temporary: Option<(BoxPx, BoxPx)>,
    next: u64,
    menus: Vec<Open>,
    keys: Option<Subscription>,
}

struct Open {
    owner: PlacementId,
    return_to_arrow: bool,
    epoch: u64,
    body: Option<u64>,
    group: Option<u64>,
    rows: Vec<(PlacementId, FocusHandle)>,
    // A menu consisting entirely of disabled commands can still receive Escape.
    panel: FocusHandle,
    reveal: bool,
    offset: f32,
    frame: Option<Frame>,
    gesture: Option<Gesture>,
}

struct Frame {
    generation: u64,
    client: BoxPx,
    anchor: BoxPx,
    card: BoxPx,
    layout: MenuLayout,
    nodes: MenuNodes,
}

enum Gesture {
    Row(PlacementId, Pixels),
    Pan(Pixels),
    Thumb(Pixels, f32),
}

impl Surfaces {
    pub fn handles(&self) -> usize {
        self.menus.iter().map(|menu| 1 + menu.rows.len()).sum()
    }

    pub fn cancel(&mut self) -> bool {
        self.menus.iter_mut().any(|m| m.gesture.take().is_some())
    }

    pub fn focused(&self, w: &Window) -> bool {
        self.menus.iter().any(|m| m.focused(w))
    }

    pub fn row(&self, w: &Window) -> Option<Target> {
        self.menus
            .iter()
            .rev()
            .find_map(|m| Some(Target::Placement(m.rows[m.index(w)?].0.clone())))
    }

    pub fn epoch(&self) -> Option<u64> {
        self.menus.first().map(|m| m.epoch)
    }

    fn truncate(&mut self, depth: usize) {
        while self.menus.len() > depth {
            self.menus.pop();
        }
        if depth == 0 {
            self.keys = None;
        }
    }
}

impl Open {
    fn index(&self, w: &Window) -> Option<usize> {
        self.rows.iter().position(|(_, h)| h.is_focused(w))
    }
    fn focused(&self, w: &Window) -> bool {
        self.panel.is_focused(w) || self.index(w).is_some()
    }

    fn enter(&mut self, i: usize, w: &mut Window, cx: &mut App) {
        self.gesture = None;
        self.reveal = true;
        w.focus(self.rows.get(i).map_or(&self.panel, |(_, h)| h), cx);
    }
    fn refresh(&mut self, session: &RibbonSession, w: &mut Window, cx: &mut App) {
        let current = self.index(w);
        let owned = self.focused(w);
        let mut old = std::mem::take(&mut self.rows)
            .into_iter()
            .collect::<HashMap<_, _>>();
        let menu = session
            .definition()
            .resolve(&self.owner)
            .unwrap()
            .placement
            .menu()
            .unwrap();
        self.rows = menu
            .rows()
            .filter(|row| {
                session
                    .placement_state(&row.id)
                    .is_ok_and(|s| s.enabled && s.visible)
            })
            .map(|row| {
                (
                    row.id.clone(),
                    old.remove(&row.id).unwrap_or_else(|| cx.focus_handle()),
                )
            })
            .collect();
        if owned && self.index(w).is_none() {
            self.enter(
                current.unwrap_or(0).min(self.rows.len().saturating_sub(1)),
                w,
                cx,
            );
        }
    }
}

#[derive(PartialEq, Debug)]
enum Hit {
    Menu(usize),
    Group,
    Body,
    Outside,
}

impl Ribbon {
    fn hit_surface(&self, p: Point<Pixels>) -> Hit {
        // A child can overlap any ancestor after edge flipping. Its card
        // wins, then its opener (so the matching click can toggle it closed).
        for (depth, menu) in self.surfaces.menus.iter().enumerate().rev() {
            if let Some(f) = &menu.frame
                && (f.card.contains(&p) || f.anchor.contains(&p))
            {
                return Hit::Menu(depth);
            }
        }
        if self
            .groups
            .open
            .as_ref()
            .is_some_and(|f| f.owns_point(p) || f.anchor.contains(&p))
        {
            return Hit::Group;
        }
        if self.is_temporary_body_open()
            && self
                .surfaces
                .temporary
                .is_some_and(|(dock, body)| dock.contains(&p) || body.contains(&p))
        {
            return Hit::Body;
        }
        Hit::Outside
    }

    pub(super) fn capture_press(
        &mut self,
        p: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_press(cx);
        let hit = self.hit_surface(p);
        if let Hit::Menu(depth) = hit {
            self.retire_menus(depth + 1, true, w, cx);
            return;
        }
        self.dismiss_menu(hit != Hit::Outside, w, cx);
        if hit == Hit::Group {
            return;
        }
        self.close_flyout(hit == Hit::Body, w, cx);
        if hit == Hit::Outside {
            self.dismiss_temporary(false, w, cx);
        }
    }

    /// The ribbon placement owning the root menu, even inside a branch.
    pub fn open_menu_id(&self) -> Option<&PlacementId> {
        self.surfaces.menus.first().map(|m| &m.owner)
    }

    /// Open menu owners from the ribbon placement to the deepest branch.
    pub fn menu_path(&self) -> impl ExactSizeIterator<Item = &PlacementId> {
        self.surfaces.menus.iter().map(|m| &m.owner)
    }

    pub(super) fn dropdown(&self, target: &Target) -> bool {
        matches!(target,Target::Placement(id) if self.session.definition().resolve(id).is_some_and(|r| r.command.is_none() && r.placement.menu().is_some()))
    }

    pub(super) fn menu_enabled(&self, id: &PlacementId) -> bool {
        self.session
            .menu_state(id)
            .is_ok_and(|s| s.is_some_and(|s| s.visible && s.enabled))
    }

    /// Open a mounted dropdown, split menu or eligible branch of an open menu.
    pub fn open_menu(&mut self, id: &PlacementId, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.show_menu(id, false, w, cx)
    }

    pub(super) fn show_menu(
        &mut self,
        id: &PlacementId,
        last: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = Target::Placement(id.clone());
        if self.suspended || !self.menu_enabled(id) || self.menu_path().any(|open| open == id) {
            return false;
        }
        let depth = if self.handles.contains_key(&key) {
            0
        } else if let Some(parent) = self
            .surfaces
            .menus
            .iter()
            .position(|m| m.rows.iter().any(|(row, _)| row == id))
        {
            parent + 1
        } else {
            return false;
        };
        if depth >= MAX_MENU_DEPTH {
            return false;
        }
        self.cancel_press(cx);
        self.retire_menus(depth, false, w, cx);
        if depth == 0 {
            if self.surface(&key).is_none() {
                self.close_flyout(false, w, cx);
            }
            self.viewport_for(&key).interrupt();
        } else {
            self.surfaces.menus[depth - 1].reveal = true;
        }
        self.surfaces.next = self.surfaces.next.wrapping_add(1);
        let epoch = self.surfaces.next;
        if depth == 0 {
            // A single listener per chain prevents the same key from reaching
            // a newly exposed parent as a child is removed.
            let owner = cx.weak_entity();
            let window = w.window_handle();
            self.surfaces.keys = Some(cx.intercept_keystrokes(move |event, w, a| {
                let k = &event.keystroke;
                let m = k.modifiers;
                if window != w.window_handle()
                    || m.control
                    || m.platform
                    || m.alt
                    || m.function
                    || (m.shift && k.key != "tab")
                {
                    return;
                }
                let _ = owner.update(a, |r, cx| {
                    if r.surfaces.epoch() == Some(epoch) && r.menu_key(&k.key, m.shift, w, cx) {
                        cx.stop_propagation();
                    }
                });
            }));
        }
        let mut menu = Open {
            owner: id.clone(),
            return_to_arrow: self.arrows.get(&key).is_some_and(|h| h.is_focused(w)),
            epoch,
            body: self.temporary_epoch(),
            group: self
                .surfaces
                .menus
                .first()
                .map_or_else(|| self.surface(&key).map(|f| f.epoch), |m| m.group),
            rows: vec![],
            panel: cx.focus_handle(),
            reveal: true,
            offset: 0.,
            frame: None,
            gesture: None,
        };
        menu.refresh(&self.session, w, cx);
        menu.enter(
            if last {
                menu.rows.len().saturating_sub(1)
            } else {
                0
            },
            w,
            cx,
        );
        self.surfaces.menus.push(menu);
        cx.notify();
        true
    }

    fn menu_key(&mut self, key: &str, shift: bool, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(depth) = self.surfaces.menus.iter().rposition(|m| m.focused(w)) else {
            return false;
        };
        let menu = &self.surfaces.menus[depth];
        let n = menu.rows.len().max(1);
        let i = menu.index(w).unwrap_or(0);
        let rtl = self.options.direction == ribbonkit_themes::Direction::Rtl;
        let next = match key {
            "escape" => {
                if !self.cancel_press(cx) {
                    self.retire_menus(self.surfaces.menus.len() - 1, true, w, cx);
                }
                return true;
            }
            "left" | "right" if (key == "left") == rtl => {
                if let Some((id, _)) = menu.rows.get(i) {
                    self.open_menu(&id.clone(), w, cx);
                }
                return true;
            }
            "left" | "right" => {
                if depth > 0 {
                    self.retire_menus(depth, true, w, cx);
                }
                return true;
            }
            "tab" if n == 1 => {
                // A singleton or disabled list has nowhere else to cycle.
                self.close_menu(w, cx);
                if shift {
                    w.focus_prev(cx);
                } else {
                    w.focus_next(cx);
                }
                return true;
            }
            "home" => 0,
            "end" => n - 1,
            "up" => (i + n - 1) % n,
            "tab" if shift => (i + n - 1) % n,
            "down" | "tab" => (i + 1) % n,
            _ => return false,
        };
        self.retire_menus(depth + 1, false, w, cx);
        self.surfaces.menus[depth].enter(next, w, cx);
        cx.notify();
        true
    }

    /// Dismiss the entire chain and return owned focus to its ribbon opener.
    pub fn close_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.dismiss_menu(true, w, cx)
    }

    pub(super) fn dismiss_menu(
        &mut self,
        restore: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.retire_menus(0, restore, w, cx)
    }

    fn retire_menus(
        &mut self,
        depth: usize,
        restore: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let menus = &self.surfaces.menus;
        if depth >= menus.len() {
            return false;
        }
        let menu = &menus[depth];
        if menus[depth..].iter().any(|m| m.focused(w)) {
            let key = Target::Placement(menu.owner.clone());
            let handle = if depth == 0 {
                self.arrows
                    .get(&key)
                    .filter(|_| menu.return_to_arrow)
                    .or_else(|| self.handles.get(&key))
            } else {
                let parent = &menus[depth - 1];
                Some(
                    parent
                        .rows
                        .iter()
                        .find(|(id, _)| id == &menu.owner)
                        .map_or(&parent.panel, |(_, h)| h),
                )
            };
            if restore && let Some(h) = handle {
                w.focus(h, cx);
            } else {
                w.blur(cx);
            }
        }
        self.surfaces.truncate(depth);
        cx.notify();
        true
    }

    pub(super) fn reconcile_menu(
        &mut self,
        old: &HashMap<Target, FocusHandle>,
        w: &mut Window,
        cx: &mut App,
    ) {
        let Some(root) = self.surfaces.menus.first() else {
            return;
        };
        let key = Target::Placement(root.owner.clone());
        if !self.handles.contains_key(&key)
            || root.body != self.temporary_epoch()
            || root.group != self.surface(&key).map(|f| f.epoch)
            || !self.menu_enabled(&root.owner)
        {
            if self.surfaces.focused(w)
                && let Some(h) = old.get(&key).or_else(|| self.handles.get(&key))
            {
                w.focus(h, cx);
            }
            self.surfaces.truncate(0);
            return;
        }
        for depth in 0..self.surfaces.menus.len() {
            if depth > 0 && !self.menu_enabled(&self.surfaces.menus[depth].owner) {
                let owned = self.surfaces.menus[depth..].iter().any(|m| m.focused(w));
                self.surfaces.truncate(depth);
                if owned {
                    self.surfaces.menus[depth - 1].enter(0, w, cx);
                }
                break;
            }
            self.surfaces.menus[depth].refresh(&self.session, w, cx);
        }
    }

    pub(super) fn row_route(&self, id: &PlacementId) -> Option<(u64, u64)> {
        let menu = self
            .surfaces
            .menus
            .iter()
            .find(|m| m.rows.iter().any(|(row, _)| row == id))?;
        Some((self.generation, menu.epoch))
    }

    pub(super) fn focus_row(
        &mut self,
        route: (u64, u64),
        id: &PlacementId,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(depth) = self.menu_depth(route)
            && let Some(i) = self.surfaces.menus[depth]
                .rows
                .iter()
                .position(|(row, _)| row == id)
        {
            self.retire_menus(depth + 1, false, w, cx);
            self.surfaces.menus[depth].enter(i, w, cx);
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn invoke_row(
        entity: &gpui::WeakEntity<Ribbon>,
        route: (u64, u64),
        id: &PlacementId,
        mouse: bool,
        w: &mut Window,
        a: &mut App,
    ) -> bool {
        let delivery = entity.update(a, |r, cx| {
            let menu = r.live_menu(route)?;
            if !menu.rows.iter().any(|(row, _)| row == id) {
                return None;
            }
            if mouse && !matches!(menu.gesture.take(), Some(Gesture::Row(ref pressed, _)) if pressed == id) {
                return None;
            }
            if r.menu_enabled(id) {
                if let Some(depth) = r.surfaces.menus.iter().position(|m| &m.owner == id) {
                    r.retire_menus(depth, true, w, cx);
                } else {
                    r.open_menu(id, w, cx);
                }
                return None;
            }
            let result = r.session.dispatch(Input::Activate(id.clone())).ok()?;
            cx.notify();
            // A host may replace a descendant during delivery while keeping
            // the root and the invoking row alive. Only close the same chain.
            let opening = r.surfaces.menus.last()?.epoch;
            Some((result.activation?, r.sink.clone(), opening))
        });
        let Ok(Some((activation, sink, opening))) = delivery else {
            return false;
        };
        let dismiss = activation.dismissal == Dismissal::CloseAncestors;
        sink(activation, w, a);
        if dismiss {
            let _ = entity.update(a, |r, cx| {
                let Some(menu) = r
                    .surfaces
                    .menus
                    .last()
                    .filter(|m| m.epoch == opening && r.generation == route.0)
                else {
                    return;
                };
                let (body, group) = (menu.body, menu.group);
                r.close_menu(w, cx);
                if body.is_some() {
                    r.close_temporary_body(w, cx);
                } else if group.is_some() {
                    r.close_group(w, cx);
                }
            });
        }
        true
    }

    fn menu_depth(&self, (generation, epoch): (u64, u64)) -> Option<usize> {
        if self.generation != generation || self.suspended {
            return None;
        }
        self.surfaces.menus.iter().position(|m| m.epoch == epoch)
    }

    fn live_menu(&mut self, route: (u64, u64)) -> Option<&mut Open> {
        let depth = self.menu_depth(route)?;
        self.surfaces.menus.get_mut(depth)
    }
}
