//! A flyout borrows its commands from the existing session. The dock owns
//! the group opener. Only this surface mounts that group's Full occurrences.
pub(super) mod geometry;
#[cfg(test)]
mod tests;
use crate::{Ribbon, viewport::Scroll};
use gpui::{AnyElement, Bounds, Context, Pixels, Subscription, Window, prelude::*};
use ribbonkit_core::{GroupId, PlacementId, Target};
use ribbonkit_themes::layout::GroupBox;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Groups {
    pub open: Option<Flyout>,
    pub remembered: HashMap<GroupId, PlacementId>,
    #[cfg(feature = "popup-proof")]
    pub proof_target: Option<PlacementId>,
    epoch: u64,
}

pub(crate) struct Flyout {
    pub id: GroupId,
    pub epoch: u64,
    pub content: GroupBox,
    pub scroll: Scroll,
    pub bounds: Bounds<Pixels>,
    pub anchor: Bounds<Pixels>,
    #[cfg(feature = "popup-proof")]
    pub proof: Option<crate::popup_proof::Proof>,
    _keys: Subscription,
}

impl Flyout {
    pub fn owns_point(&self, p: gpui::Point<Pixels>) -> bool {
        #[cfg(feature = "popup-proof")]
        if self
            .proof
            .as_ref()
            .is_some_and(|proof| proof.hit(p).is_some())
        {
            return true;
        }
        self.bounds.contains(&p)
    }

    pub fn owns_extra_focus(&self, _w: &Window) -> bool {
        #[cfg(feature = "popup-proof")]
        if let Some(proof) = &self.proof {
            return proof.focused(_w);
        }
        false
    }

    fn targets(&self) -> impl DoubleEndedIterator<Item = Target> + '_ {
        self.content
            .items
            .iter()
            .map(|b| &b.id)
            .chain(self.content.launcher.iter().map(|b| &b.id))
            .map(|id| Target::Placement(id.clone()))
    }

    pub fn contains(&self, key: &Target) -> bool {
        let Target::Placement(id) = key else {
            return false;
        };
        self.content.items.iter().any(|b| &b.id == id)
            || self.content.launcher.as_ref().is_some_and(|b| &b.id == id)
    }
}

impl Ribbon {
    /// The group whose Full contents are currently hosted in a flyout.
    pub fn open_group_id(&self) -> Option<&GroupId> {
        self.groups.open.as_ref().map(|f| &f.id)
    }

    pub(super) fn surface(&self, target: &Target) -> Option<&Flyout> {
        self.groups.open.as_ref().filter(|f| f.contains(target))
    }

    pub(super) fn viewport_for(&self, target: &Target) -> &Scroll {
        if matches!(target, Target::Tab(_)) {
            &self.strip
        } else if let Some(f) = self.surface(target) {
            &f.scroll
        } else {
            &self.body
        }
    }

    pub(super) fn flyout_edge(&self, last: bool) -> Option<Target> {
        let mut eligible = self
            .groups
            .open
            .as_ref()?
            .targets()
            .filter(|t| self.handles.contains_key(t));
        if last {
            eligible.next_back()
        } else {
            eligible.next()
        }
    }

    fn cycle_group(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(f) = &self.groups.open else {
            return false;
        };
        let Some(current) = self.focused_target(window) else {
            return false;
        };
        if !f.contains(&current) && current != Target::Group(f.id.clone()) {
            return false;
        }
        let mut children = f
            .targets()
            .filter(|key| self.handles.contains_key(key))
            .collect::<Vec<_>>();
        if reverse {
            children.reverse();
        }
        let Some(next) = children
            .iter()
            .skip_while(|t| **t != current)
            .nth(1)
            .or(children.first())
        else {
            return false;
        };
        self.cancel_press(cx);
        window.focus(&self.handles[next], cx);
        true
    }

    /// Open a mounted, enabled collapsed group and focus its first eligible item.
    /// Returns false when this request is unavailable or already open.
    pub fn open_group(&mut self, id: &GroupId, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.show_group(id, false, w, cx)
    }

    pub(super) fn show_group(
        &mut self,
        id: &GroupId,
        last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let opener = Target::Group(id.clone());
        if self.suspended || !self.handles.contains_key(&opener) || self.open_group_id() == Some(id)
        {
            return false;
        }
        let Some(content) = self.view.inline.as_ref().and_then(|i| i.full(id)) else {
            return false;
        };
        self.dismiss_menu(false, window, cx);
        self.close_flyout(false, window, cx);
        self.groups.epoch = self.groups.epoch.wrapping_add(1);
        let epoch = self.groups.epoch;
        let owner = cx.weak_entity();
        let handle = window.window_handle();
        // Hosts often bind Tab globally. Scope interception to this surface,
        // this window and a focused member, and drop it on close.
        let keys = cx.intercept_keystrokes(move |event, w, a| {
            let key = &event.keystroke;
            let m = key.modifiers;
            if handle != w.window_handle()
                || m.control
                || m.alt
                || m.platform
                || m.function
                || !matches!(key.key.as_str(), "tab" | "escape")
            {
                return;
            }
            let _ = owner.update(a, |r, cx| {
                let Some(f) = r.groups.open.as_ref().filter(|f| f.epoch == epoch) else {
                    return;
                };
                #[cfg(feature = "popup-proof")]
                if f.owns_extra_focus(w) {
                    if key.key == "tab" {
                        r.leave_proof(w, cx);
                        if !m.shift {
                            r.cycle_group(false, w, cx);
                        }
                    } else if !m.shift {
                        r.proof_escape(w, cx);
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                    return;
                }
                if !r
                    .focused_target(w)
                    .is_some_and(|t| f.contains(&t) || t == Target::Group(f.id.clone()))
                {
                    return;
                }
                let handled = if key.key == "tab" {
                    r.cycle_group(m.shift, w, cx)
                } else {
                    !m.shift && (r.cancel_press(cx) || r.close_flyout(true, w, cx))
                };
                if handled {
                    cx.stop_propagation();
                }
            });
        });
        self.groups.open = Some(Flyout {
            id: id.clone(),
            epoch,
            #[cfg(feature = "popup-proof")]
            proof: self
                .groups
                .proof_target
                .as_ref()
                .filter(|id| content.items.iter().any(|b| &b.id == *id))
                .map(|id| crate::popup_proof::Proof::new(id.clone(), cx)),
            content,
            scroll: Scroll::default(),
            bounds: Bounds::default(),
            anchor: Bounds::default(),
            _keys: keys,
        });
        self.body.request_reveal();
        self.reconcile_focus(None, window, cx);
        let next = self.flyout_edge(last).unwrap_or(opener);
        window.focus(&self.handles[&next], cx);
        cx.notify();
        true
    }

    /// Dismiss the current group, returning focus if the flyout owned it.
    pub fn close_group(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.close_flyout(true, window, cx)
    }

    pub(super) fn close_flyout(
        &mut self,
        restore: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.groups.open.is_some() {
            self.close_menu(window, cx);
        }
        let Some(f) = self.groups.open.take() else {
            return false;
        };
        f.scroll.interrupt();
        let mut owned = f.owns_extra_focus(window);
        for target in f.targets() {
            let main = self.handles.remove(&target);
            let arrow = self.arrows.remove(&target);
            if main.iter().chain(&arrow).any(|h| h.is_focused(window)) {
                owned = true;
                if let Target::Placement(id) = target {
                    self.groups.remembered.insert(f.id.clone(), id);
                }
            }
        }
        if self
            .press
            .as_ref()
            .is_some_and(|p| p.target.as_ref().is_some_and(|t| f.contains(t)))
        {
            self.press = None;
        }
        if owned {
            if restore && let Some(h) = self.handles.get(&Target::Group(f.id.clone())) {
                window.focus(h, cx);
            } else {
                window.blur(cx);
            }
        }
        cx.notify();
        true
    }

    pub(super) fn arrange_flyout(
        &mut self,
        focused: Option<&Target>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Bounds<Pixels>)> {
        let id = self.open_group_id()?.clone();
        let rtl = self.options.direction == ribbonkit_themes::Direction::Rtl;
        let m = self.options.theme.metrics();
        let row = m.frame(&self.view.layout, self.view.layout.body.width).row;
        let anchor = self.body.anchor(self.opener(&id)?.target, row.top, rtl);
        let f = self.groups.open.as_mut()?;
        let Some((anchor, bounds)) =
            geometry::place(anchor, f.content.bounds, w.viewport_size(), m.flyout, rtl)
        else {
            // The current tree has already painted the opener. Retire now,
            // then refresh its Toggle state outside the layout traversal.
            self.close_group(w, cx);
            return None;
        };
        if f.bounds != bounds || f.anchor != anchor {
            f.scroll.interrupt();
            if self
                .press
                .as_ref()
                .is_some_and(|p| p.target.as_ref().is_some_and(|t| f.contains(t)))
            {
                self.press = None;
            }
        }
        f.bounds = bounds;
        f.anchor = anchor;
        Some((self.flyout_panel(focused, cx).into_any_element(), bounds))
    }
}
