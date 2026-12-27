//! Persistent minimization belongs to the mount. A temporary body borrows
//! the same fitted panel, command routes and scroller as the dock.
use crate::Ribbon;
use gpui::{App, Bounds, Context, EventEmitter, FocusHandle, Pixels, Subscription, Window};
use ribbonkit_core::{TabId, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinimizedChanged {
    pub minimized: bool,
}

impl EventEmitter<MinimizedChanged> for Ribbon {}

pub(super) struct Minimize {
    pub toggle: Option<FocusHandle>,
    minimized: bool,
    next_epoch: u64,
    temporary: Option<Temporary>,
}

struct Temporary {
    tab: TabId,
    epoch: u64,
    _keys: Subscription,
}

impl Minimize {
    pub fn new(enabled: bool, cx: &mut App) -> Self {
        Self {
            toggle: enabled.then(|| cx.focus_handle().tab_stop(true)),
            minimized: false,
            next_epoch: 0,
            temporary: None,
        }
    }
}

impl Ribbon {
    /// Whether the dock is minimized, including during temporary expansion.
    pub fn is_minimized(&self) -> bool {
        self.minimize.minimized
    }

    /// Whether this mount accepts user requests to minimize or restore.
    pub fn is_minimizable(&self) -> bool {
        self.minimize.toggle.is_some()
    }

    /// Change the available gestures without changing the persistent state.
    pub fn set_minimizable(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if enabled == self.is_minimizable() {
            return false;
        }
        if let Some(handle) = self.minimize.toggle.take()
            && handle.is_focused(window)
            && !self.focus_entry(window, cx)
        {
            self.exit(window, cx);
        }
        self.minimize.toggle = enabled.then(|| cx.focus_handle().tab_stop(true));
        self.transitions = Default::default();
        self.invalidate_input();
        cx.notify();
        true
    }

    /// Host writes are independent of the gesture option. Only an actual
    /// persistent change emits [MinimizedChanged].
    pub fn set_minimized(
        &mut self,
        minimized: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.is_minimized() == minimized {
            return false;
        }
        self.close_menu(window, cx);
        self.close_flyout(true, window, cx);
        let owned = self.body_owns_focus(window);
        self.minimize.temporary = None;
        self.minimize.minimized = minimized;
        self.transitions = Default::default();
        if owned {
            self.focus_entry(window, cx);
        }
        self.reconcile_focus(None, window, cx);
        cx.emit(MinimizedChanged { minimized });
        cx.notify();
        true
    }

    pub(super) fn toggle_minimized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.suspended && self.is_minimizable() {
            self.set_minimized(!self.is_minimized(), window, cx);
        }
    }

    pub fn is_temporary_body_open(&self) -> bool {
        self.minimize.temporary.is_some()
    }

    pub(super) fn temporary_epoch(&self) -> Option<u64> {
        self.minimize.temporary.as_ref().map(|t| t.epoch)
    }

    pub(super) fn body_visible(&self) -> bool {
        self.view.panel.is_some() && (!self.is_minimized() || self.is_temporary_body_open())
    }

    pub(super) fn dock_height(&self) -> f32 {
        let layout = &self.view.layout;
        if self.is_minimized() {
            layout.strip.height + self.options.theme.metrics().minimized_divider_height()
        } else {
            layout.height()
        }
    }

    fn body_owns_focus(&self, w: &Window) -> bool {
        self.handles
            .iter()
            .any(|(t, h)| !matches!(t, Target::Tab(_)) && h.is_focused(w))
    }

    /// Select a visible, enabled header on a minimized ribbon and enter its body.
    /// Plain host selection through [Self::select_tab] never opens a surface.
    pub fn open_temporary_body(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.expand_tab(id, true, window, cx)
    }

    pub(super) fn expand_tab(
        &mut self,
        id: TabId,
        enter: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let header = Target::Tab(id.clone());
        if !self.is_minimized() || self.suspended || !self.handles.contains_key(&header) {
            return false;
        }
        if self.select_tab(id.clone(), window, cx).is_err() || self.view.panel.is_none() {
            return false;
        }
        if !self.is_temporary_body_open() {
            self.body.request_reveal();
            self.transitions.popup(true, self.motion_start(cx));
            self.minimize.next_epoch = self.minimize.next_epoch.wrapping_add(1);
            let epoch = self.minimize.next_epoch;
            let owner = cx.weak_entity();
            let handle = window.window_handle();
            // GPUI processes the host's bindings before leaf key events.
            // Let the innermost group handle its own traversal and Escape.
            let keys = cx.intercept_keystrokes(move |event, w, a| {
                let key = &event.keystroke;
                let m = key.modifiers;
                if w.window_handle() != handle
                    || m.control
                    || m.platform
                    || m.alt
                    || m.function
                    || !matches!(key.key.as_str(), "tab" | "escape")
                {
                    return;
                }
                let _ = owner.update(a, |r, cx| {
                    if r.temporary_epoch() != Some(epoch) || r.groups.open.is_some() {
                        return;
                    }
                    let Some(current) = r.focused_target(w) else {
                        return;
                    };
                    let handled = if key.key == "tab" {
                        r.temporary_tab(current, m.shift, w, cx)
                    } else {
                        !m.shift && (r.cancel_press(cx) || r.dismiss_temporary(true, w, cx))
                    };
                    if handled {
                        cx.stop_propagation();
                    }
                });
            });
            self.minimize.temporary = Some(Temporary {
                tab: id,
                epoch,
                _keys: keys,
            });
            self.reconcile_focus(None, window, cx);
            cx.notify();
        }
        let target = enter
            .then(|| self.body_stops().next())
            .flatten()
            .unwrap_or(&header);
        window.focus(&self.handles[target], cx);
        true
    }

    fn body_stops(&self) -> impl DoubleEndedIterator<Item = &Target> {
        self.view
            .order
            .iter()
            .filter(|t| !matches!(t, Target::Tab(_)) && self.handles.contains_key(t))
    }

    fn temporary_tab(
        &mut self,
        current: Target,
        reverse: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.cancel_press(cx);
        let next = if matches!(current, Target::Tab(_)) {
            if reverse {
                self.dismiss_temporary(false, w, cx);
                return false;
            }
            self.body_stops().next()
        } else if reverse {
            self.body_stops()
                .rev()
                .skip_while(|t| **t != current)
                .nth(1)
        } else {
            self.body_stops().skip_while(|t| **t != current).nth(1)
        };
        if let Some(next) = next {
            w.focus(&self.handles[next], cx);
        } else {
            // Deferred children are painted last. Resume host traversal at
            // the strip's position, not at the end of the window's tab list.
            self.dismiss_temporary(true, w, cx);
            if !reverse {
                if let Some(toggle) = self.minimize.toggle.as_ref() {
                    w.focus(toggle, cx);
                }
                w.focus_next(cx);
                if w.focused(cx).is_none() {
                    self.exit(w, cx);
                }
            }
        }
        true
    }

    /// Close the temporary body and its child, returning owned focus to the header.
    pub fn close_temporary_body(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.dismiss_temporary(true, w, cx)
    }

    pub(super) fn dismiss_temporary(
        &mut self,
        restore: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.minimize.temporary.take().is_none() {
            return false;
        }
        self.close_menu(w, cx);
        self.surfaces.temporary = None;
        self.transitions.popup(false, self.motion_start(cx));
        self.close_flyout(restore, w, cx);
        if self.body_owns_focus(w) && (!restore || !self.focus_entry(w, cx)) {
            w.blur(cx);
        }
        self.reconcile_focus(None, w, cx);
        cx.notify();
        true
    }

    // Called while rebuilding the focus set, before retaining any body handles.
    pub(super) fn retire_invalid_body(&mut self) {
        if self.minimize.temporary.as_ref().is_some_and(|t| {
            self.view.panel.is_none()
                || self.session.selected_tab() != Some(&t.tab)
                || !self
                    .session
                    .state(&Target::Tab(t.tab.clone()))
                    .is_ok_and(|s| s.enabled && s.visible)
        }) {
            self.minimize.temporary = None;
            self.transitions = Default::default();
        }
    }

    pub(super) fn temporary_bounds(
        &self,
        dock: Bounds<Pixels>,
        clip: Bounds<Pixels>,
        w: &Window,
    ) -> Option<Bounds<Pixels>> {
        use gpui::{point, px, size};
        let client = w.viewport_size();
        let visible = dock
            .intersect(&clip)
            .intersect(&Bounds::new(Default::default(), client));
        if visible.size.width <= px(0.) || visible.size.height <= px(0.) {
            return None;
        }
        let width = dock.size.width.min(client.width);
        let full = px(self.view.layout.body.height);
        let above = visible.top();
        let below = client.height - visible.bottom();
        let height = full.min(above.max(below));
        let m = self.options.theme.metrics();
        if height
            <= px(m.body_margin.top
                + m.body_margin.bottom
                + 2. * m.body_border
                + m.row_margin.top
                + m.row_margin.bottom)
        {
            return None;
        }
        let y = if below < full && above > below {
            visible.top() - height
        } else {
            visible.bottom()
        };
        let x = dock.left().clamp(px(0.), client.width - width);
        Some(Bounds::new(point(x, y), size(width, height)))
    }
}
