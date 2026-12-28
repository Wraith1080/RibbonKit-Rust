//! One capture decision per mount. An overlay can extend outside both ancestors.
mod panel;
#[cfg(test)]
mod tests;

use crate::{Ribbon, presentation::Node};
use gpui::{App, Bounds, Context, FocusHandle, Pixels, Point, Subscription, Window};
use ribbonkit_core::{Dismissal, Input, MenuEntry, PlacementId, RibbonSession, Target};
use ribbonkit_themes::layout::MenuLayout;
use std::collections::HashMap;

type BoxPx = Bounds<Pixels>;

pub(super) fn supported(session: &RibbonSession, id: &PlacementId) -> bool {
    session
        .definition()
        .resolve(id)
        .and_then(|r| r.placement.menu())
        .is_some_and(|m| {
            m.entries.iter().all(|entry| match entry {
                MenuEntry::Separator => true,
                MenuEntry::Row(row) => {
                    row.menu().is_none()
                        && row.help.is_none()
                        && row.slot.is_none()
                        && row.large_icon.is_none()
                }
                _ => false,
            })
        })
}

#[derive(Default)]
pub(super) struct Surfaces {
    pub temporary: Option<(BoxPx, BoxPx)>,
    next: u64,
    menu: Option<Open>,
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
    _keys: Subscription,
}

struct Frame {
    generation: u64,
    client: BoxPx,
    anchor: BoxPx,
    card: BoxPx,
    layout: MenuLayout,
    nodes: HashMap<Target, Node>,
}

enum Gesture {
    Row(PlacementId, Pixels),
    Pan(Pixels),
    Thumb(Pixels, f32),
}

impl Surfaces {
    pub fn cancel(&mut self) -> bool {
        self.menu.as_mut().and_then(|m| m.gesture.take()).is_some()
    }

    pub fn focused(&self, w: &Window) -> bool {
        self.menu.as_ref().is_some_and(|m| m.focused(w))
    }

    pub fn row(&self, w: &Window) -> Option<Target> {
        let m = self.menu.as_ref()?;
        Some(Target::Placement(m.rows[m.index(w)?].0.clone()))
    }

    pub fn epoch(&self) -> Option<u64> {
        self.menu.as_ref().map(|m| m.epoch)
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
    Menu,
    Group,
    Body,
    Outside,
}

impl Ribbon {
    fn hit_surface(&self, p: Point<Pixels>) -> Hit {
        if let Some(frame) = self.surfaces.menu.as_ref().and_then(|m| m.frame.as_ref())
            && (frame.card.contains(&p) || frame.anchor.contains(&p))
        {
            return Hit::Menu;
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
        if hit == Hit::Menu {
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

    /// The placement owning the currently open list, if any.
    pub fn open_menu_id(&self) -> Option<&PlacementId> {
        self.surfaces.menu.as_ref().map(|m| &m.owner)
    }

    pub(super) fn dropdown(&self, target: &Target) -> bool {
        matches!(target,Target::Placement(id) if self.session.definition().resolve(id).is_some_and(|r| r.command.is_none() && r.placement.menu().is_some()))
    }

    pub(super) fn menu_enabled(&self, id: &PlacementId) -> bool {
        self.session
            .menu_state(id)
            .is_ok_and(|s| s.is_some_and(|s| s.visible && s.enabled))
    }

    /// Open a mounted dropdown and focus the first eligible row. Geometry is
    /// revalidated in prepaint, including after clipping or a client resize.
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
        if self.suspended
            || !self.handles.contains_key(&key)
            || !self.menu_enabled(id)
            || self.open_menu_id() == Some(id)
        {
            return false;
        }
        self.cancel_press(cx);
        self.dismiss_menu(false, w, cx);
        if self.surface(&key).is_none() {
            self.close_flyout(false, w, cx);
        }
        self.viewport_for(&key).interrupt();
        self.surfaces.next = self.surfaces.next.wrapping_add(1);
        let epoch = self.surfaces.next;
        let owner = cx.weak_entity();
        let window = w.window_handle();
        let keys = cx.intercept_keystrokes(move |event, w, a| {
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
                let Some(menu) = r
                    .surfaces
                    .menu
                    .as_mut()
                    .filter(|menu| menu.epoch == epoch && menu.focused(w))
                else {
                    return;
                };
                let n = menu.rows.len().max(1);
                let i = menu.index(w).unwrap_or(0);
                let next = match k.key.as_str() {
                    "escape" => {
                        if !r.cancel_press(cx) {
                            r.close_menu(w, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    "home" => 0,
                    "end" => n - 1,
                    "up" => (i + n - 1) % n,
                    "tab" if m.shift => (i + n - 1) % n,
                    "down" | "tab" => (i + 1) % n,
                    _ => return,
                };
                menu.enter(next, w, cx);
                cx.notify();
                cx.stop_propagation();
            });
        });
        let mut menu = Open {
            owner: id.clone(),
            return_to_arrow: self.arrows.get(&key).is_some_and(|h| h.is_focused(w)),
            epoch,
            body: self.temporary_epoch(),
            group: self.surface(&key).map(|f| f.epoch),
            rows: vec![],
            panel: cx.focus_handle(),
            reveal: true,
            offset: 0.,
            frame: None,
            gesture: None,
            _keys: keys,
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
        self.surfaces.menu = Some(menu);
        cx.notify();
        true
    }

    /// Close one menu, returning owned focus to the dropdown.
    pub fn close_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.dismiss_menu(true, w, cx)
    }

    pub(super) fn dismiss_menu(
        &mut self,
        restore: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.surfaces.menu.take() else {
            return false;
        };
        if menu.focused(w) {
            let key = Target::Placement(menu.owner);
            let arrow = self.arrows.get(&key).filter(|_| menu.return_to_arrow);
            if restore && let Some(h) = arrow.or_else(|| self.handles.get(&key)) {
                w.focus(h, cx);
            } else {
                w.blur(cx);
            }
        }
        cx.notify();
        true
    }

    pub(super) fn reconcile_menu(
        &mut self,
        old: &HashMap<Target, FocusHandle>,
        w: &mut Window,
        cx: &mut App,
    ) {
        let Some(menu) = &self.surfaces.menu else {
            return;
        };
        let key = Target::Placement(menu.owner.clone());
        if !self.handles.contains_key(&key)
            || !self.menu_enabled(&menu.owner)
            || menu.body != self.temporary_epoch()
            || menu.group != self.surface(&key).map(|f| f.epoch)
        {
            // Let normal sibling repair see the disappearing owner's focus.
            if menu.focused(w)
                && let Some(h) = old.get(&key).or_else(|| self.handles.get(&key))
            {
                w.focus(h, cx);
            }
            self.surfaces.menu = None;
        } else if let Some(menu) = &mut self.surfaces.menu {
            menu.refresh(&self.session, w, cx);
        }
    }

    pub(super) fn row_route(&self, id: &PlacementId) -> Option<(u64, u64)> {
        let menu = self.surfaces.menu.as_ref()?;
        menu.rows
            .iter()
            .any(|(row, _)| row == id)
            .then_some((self.generation, menu.epoch))
    }

    pub(super) fn focus_row(
        &mut self,
        route: (u64, u64),
        id: &PlacementId,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(menu) = self.live_menu(route)
            && let Some(i) = menu.rows.iter().position(|(row, _)| row == id)
        {
            menu.enter(i, w, cx);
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
            let result = r.session.dispatch(Input::Activate(id.clone())).ok()?;
            cx.notify();
            Some((result.activation?, r.sink.clone()))
        });
        let Ok(Some((activation, sink))) = delivery else {
            return false;
        };
        let dismiss = activation.dismissal == Dismissal::CloseAncestors;
        sink(activation, w, a);
        if dismiss {
            let _ = entity.update(a, |r, cx| {
                let Some(menu) = r.live_menu(route) else {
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

    fn live_menu(&mut self, (generation, epoch): (u64, u64)) -> Option<&mut Open> {
        self.surfaces
            .menu
            .as_mut()
            .filter(|m| m.epoch == epoch && self.generation == generation && !self.suspended)
    }
}
