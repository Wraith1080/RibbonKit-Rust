use crate::Ribbon;
use gpui::{
    App, ClickEvent, Context, Div, KeyDownEvent, KeyboardButton, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Stateful, Subscription, WeakEntity, Window, accesskit::Action,
    prelude::*,
};
use ribbonkit_core::{
    FieldValue, Input, ItemId, PlacementId, TabId, Target, ValueOutcome, ValueReason,
};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    Mouse,
    Enter,
    Space,
}

// GPUI pairs mouse and keyboard edges. Touch taps arrive complete, while
// a direct accessible tab selection must not expand a minimized body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Click {
    Paired(Press),
    Double,
    Touch,
    Direct,
}

impl Click {
    fn from_event(event: &ClickEvent) -> Option<Self> {
        Some(match event {
            ClickEvent::Mouse(m)
                if m.down.button == MouseButton::Left && m.up.button == MouseButton::Left =>
            {
                if m.down.click_count == 2 {
                    Self::Double
                } else {
                    Self::Paired(Press::Mouse)
                }
            }
            ClickEvent::Mouse(_) => return None,
            ClickEvent::Keyboard(k) => Self::Paired(match k.button {
                KeyboardButton::Enter => Press::Enter,
                KeyboardButton::Space => Press::Space,
            }),
            ClickEvent::Touch(_) => Self::Touch,
        })
    }

    fn press(self) -> Option<Press> {
        match self {
            Self::Paired(p) => Some(p),
            Self::Double => Some(Press::Mouse),
            Self::Direct | Self::Touch => None,
        }
    }
}

pub(super) struct Armed {
    /// None is the strip utility toggle, which has no authored ID.
    pub target: Option<Target>,
    pub button: Press,
    pub member: Option<ItemId>,
    ribbon: WeakEntity<Ribbon>,
    // Subscribe only for the duration of the press.
    _blur: Subscription,
    _bounds: Subscription,
    _shortcut: Subscription,
}

impl Armed {
    // A fresh down, even on the same ID, must survive an earlier deferred up.
    pub fn cancel_after_dispatch(press: std::rc::Weak<Self>, cx: &mut App) {
        cx.defer(move |cx| {
            if let Some(press) = press.upgrade() {
                let _ = press.ribbon.update(cx, |r, cx| r.cancel_press(cx));
            }
        });
    }
}

struct Route {
    member: Option<ItemId>,
    surface: Option<u64>,
    ribbon: WeakEntity<Ribbon>,
    generation: u64,
    target: Target,
    arrow: bool,
}

impl Route {
    fn live(&self, r: &Ribbon) -> bool {
        !r.suspended
            && self.generation == r.generation
            && r.part_handle(&self.target, self.arrow).is_some()
            && self
                .member
                .as_ref()
                .is_none_or(|id| r.radio_eligible(&self.target, id))
            && r.surface(&self.target).map(|f| f.epoch) == self.surface
    }

    fn request_focus(&self, window: &mut Window, cx: &mut App) {
        let _ = self.ribbon.update(cx, |r, cx| {
            if !self.live(r) {
                return;
            }
            // SetFocus can repeat after a manual pan. GPUI short-circuits
            // focus on an already focused handle, so request reveal explicitly.
            if let Some(f) = &r.groups.open
                && !f.contains(&self.target)
                && self.target != Target::Group(f.id.clone())
            {
                r.close_flyout(false, window, cx);
            }
            if matches!(self.target, Target::Tab(_)) {
                r.header_anchor = Default::default();
                r.strip.request_reveal();
            } else {
                r.viewport_for(&self.target).request_reveal();
            }
            if let Some(id) = &self.member {
                r.radio_focus = Some((self.target.clone(), id.clone()));
            }
            let handle = r.part_handle(&self.target, self.arrow).unwrap();
            if handle.is_focused(window) {
                cx.notify();
            } else {
                window.focus(handle, cx);
            }
        });
    }

    fn arm(
        target: Option<&Target>,
        member: Option<ItemId>,
        r: &mut Ribbon,
        button: Press,
        window: &mut Window,
        cx: &mut Context<Ribbon>,
    ) {
        // Freeze the row at the hit-tested position for the duration of the press.
        let handle = if let Some(target) = target {
            r.viewport_for(target).interrupt();
            &r.handles[target]
        } else {
            let Some(h) = &r.minimize.toggle else {
                return;
            };
            h
        };
        let owner = window.window_handle();
        r.press = Some(Rc::new(Armed {
            ribbon: cx.weak_entity(),
            target: target.cloned(),
            member,
            button,
            _blur: cx.on_blur(handle, window, |r, _, cx| {
                r.cancel_press(cx);
            }),
            _bounds: cx.observe_window_bounds(window, |r, _, cx| {
                r.cancel_press(cx);
            }),
            // GPUI resolves application bindings before raw key events.
            _shortcut: cx.observe_keystrokes(move |r, event, w, cx| {
                if event.action.is_some() && owner == w.window_handle() {
                    r.cancel_press(cx);
                }
            }),
        }));
        cx.notify();
    }

    fn key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let mut pick = None;
        let _ = self.ribbon.update(cx, |r, cx| {
            if !self.live(r)
                || !r
                    .part_handle(&self.target, self.arrow)
                    .is_some_and(|h| h.is_focused(window))
            {
                return;
            }
            let stroke = &event.keystroke;
            let m = stroke.modifiers;
            if let Target::Placement(id) = &self.target
                && r.menu_enabled(id)
                && ((!m.modified()
                    && (stroke.key == "f4"
                        || (self.arrow && matches!(stroke.key.as_str(), "enter" | "space"))
                        || (r.dropdown(&self.target)
                            && matches!(stroke.key.as_str(), "up" | "down"))))
                    || (m.alt && !m.control && !m.platform && !m.shift && stroke.key == "down"))
            {
                if !event.is_held {
                    r.show_menu(id, stroke.key == "up", window, cx);
                }
                cx.stop_propagation();
                return;
            }
            if stroke.modifiers.modified() {
                r.cancel_press(cx);
                return;
            }
            let key = stroke.key.as_str();
            if let (Some(member), Target::Placement(id)) = (&self.member, &self.target)
                && matches!(key, "left" | "right" | "up" | "down")
            {
                r.cancel_press(cx);
                let rtl = r.options.direction == ribbonkit_themes::Direction::Rtl;
                let reverse = key == "up" || (key == "left" && !rtl) || (key == "right" && rtl);
                let field = &r
                    .session
                    .definition()
                    .resolve(id)
                    .unwrap()
                    .field
                    .unwrap()
                    .id;
                pick = r.session.radio_neighbor(field, member, reverse);
                cx.stop_propagation();
                return;
            }
            let button = match key {
                "enter" => Some(Press::Enter),
                "space" => Some(Press::Space),
                _ => None,
            };
            if let Some(button) = button {
                if !event.is_held {
                    Self::arm(
                        Some(&self.target),
                        self.member.clone(),
                        r,
                        button,
                        window,
                        cx,
                    );
                }
                cx.stop_propagation();
                return;
            }
            if key != "escape" {
                r.cancel_press(cx);
            }
            if r.navigate(&self.target, key, window, cx) {
                cx.stop_propagation();
            }
        });
        if let (Some(next), Target::Placement(id)) = (pick, &self.target) {
            let _ = Ribbon::propose_value(
                &self.ribbon,
                id.clone(),
                FieldValue::Selected(next),
                ValueReason::Pick,
                window,
                cx,
            );
        }
    }

    fn new(ribbon: &gpui::Entity<Ribbon>, target: Target, cx: &App) -> Self {
        Self {
            surface: ribbon.read(cx).surface(&target).map(|f| f.epoch),
            generation: ribbon.read(cx).generation,
            member: None,
            ribbon: ribbon.downgrade(),
            arrow: false,
            target,
        }
    }

    // GPUI pairs edges and checks keyboard focus generation. Check our own
    // generation too, since the source behind a stable ID can change.
    fn commit(&self, click: Click, window: &mut Window, cx: &mut App) -> bool {
        let press = click.press();
        let mut proposal = None;
        #[cfg(feature = "popup-proof")]
        let mut branch = None;
        let delivery = self.ribbon.update(cx, |r, cx| {
            if !self.live(r) {
                return None;
            }
            if let Some(button) = press
                && (self.arrow
                    || !r.handles[&self.target].is_focused(window)
                    || !r.press.as_ref().is_some_and(|a| {
                        a.target.as_ref() == Some(&self.target)
                            && a.member == self.member
                            && a.button == button
                    }))
            {
                return None;
            }
            let released = r.cancel_press(cx);
            match &self.target {
                Target::Group(id) => {
                    if r.open_group_id() == Some(id) {
                        r.close_group(window, cx);
                    } else {
                        r.open_group(id, window, cx);
                    }
                    None
                }
                Target::Tab(id) => {
                    if click == Click::Double && r.is_minimizable() {
                        r.toggle_minimized(window, cx);
                    } else if r.is_minimized() && click != Click::Direct {
                        r.expand_tab(
                            id.clone(),
                            matches!(press, Some(Press::Enter | Press::Space)),
                            window,
                            cx,
                        );
                    } else {
                        let _ = r.select_tab(id.clone(), window, cx);
                    }
                    None
                }
                Target::Placement(id) => {
                    if self.arrow || r.dropdown(&self.target) {
                        if press != Some(Press::Mouse) {
                            if r.open_menu_id() == Some(id) {
                                r.close_menu(window, cx);
                            } else {
                                r.open_menu(id, window, cx);
                            }
                        }
                        return None;
                    }
                    #[cfg(feature = "popup-proof")]
                    {
                        branch = r.proof_path();
                    }
                    if r.open_menu_id() == Some(id) {
                        r.close_menu(window, cx);
                    }
                    if let Some(field) = r.session.definition().resolve(id)?.field {
                        let candidate = match r.session.value(&field.id)? {
                            FieldValue::ThreeState(state) => {
                                FieldValue::ThreeState(state.next_state())
                            }
                            _ => FieldValue::Selected(self.member.clone()?),
                        };
                        proposal = Some((id.clone(), candidate));
                        return None;
                    }
                    let outcome = r.session.dispatch(Input::Activate(id.clone())).ok()?;
                    if outcome.changed && !released {
                        cx.notify();
                    }
                    Some((outcome.activation?, r.sink.clone(), r.temporary_epoch()))
                }
                _ => unreachable!("only headers and placements receive clicks"),
            }
        });
        if let Some((id, value)) = proposal {
            let reason = if click == Click::Direct {
                ValueReason::Accessibility
            } else {
                ValueReason::Pick
            };
            return matches!(
                Ribbon::propose_value(&self.ribbon, id, value, reason, window, cx),
                Ok(ValueOutcome::Accepted(_) | ValueOutcome::Unchanged)
            );
        }
        if let Ok(Some((activation, sink, body))) = delivery {
            let dismiss = activation.dismissal == ribbonkit_core::Dismissal::CloseAncestors;
            sink(activation, window, cx);
            if dismiss && (body.is_some() || self.surface.is_some()) {
                let _ = self.ribbon.update(cx, |r, cx| {
                    #[cfg(feature = "popup-proof")]
                    if branch != r.proof_path() {
                        return;
                    }
                    if r.generation != self.generation
                        || r.open_menu_id().is_some()
                        || r.temporary_epoch() != body
                        || r.groups
                            .open
                            .as_ref()
                            .is_some_and(|f| Some(f.epoch) != self.surface)
                    {
                        return;
                    }
                    if body.is_some() {
                        r.close_temporary_body(window, cx);
                    } else if self.surface.is_some() {
                        r.close_group(window, cx);
                    }
                });
            }
            true
        } else {
            false
        }
    }
}

impl Ribbon {
    /// Focus and reveal an eligible header without selecting its tab.
    pub fn focus_tab(
        ribbon: &gpui::Entity<Self>,
        id: TabId,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        Self::focus_target(ribbon, Target::Tab(id), window, cx)
    }

    /// Focus and reveal an eligible placement on the selected tab.
    /// Returns false for an inactive mount or unavailable placement, including
    /// a child of a closed collapsed group or closed minimized body.
    pub fn focus_placement(
        ribbon: &gpui::Entity<Self>,
        id: PlacementId,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if let Some(route) = ribbon.read(cx).row_route(&id) {
            return ribbon.update(cx, |r, cx| r.focus_row(route, &id, window, cx));
        }
        Self::focus_target(ribbon, Target::Placement(id), window, cx)
    }

    fn focus_target(
        ribbon: &gpui::Entity<Self>,
        target: Target,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let mut route = Route::new(ribbon, target, cx);
        route.arrow = ribbon.read(cx).part_handle(&route.target, false).is_none();
        route.request_focus(window, cx);
        let r = ribbon.read(cx);
        route.live(r) && r.handles[&route.target].is_focused(window)
    }

    /// Deliver a direct primary or open menu row activation. Pure dropdowns
    /// require [Self::open_menu] and never dispatch a command themselves.
    /// Returns whether the host received a click, including event-only launchers.
    /// A placement in a closed group or minimized body is unavailable. Address the
    /// command directly in the host for an application-level shortcut.
    /// Call outside the host and ribbon updates so the sink can update either.
    pub fn activate_placement(
        ribbon: &gpui::Entity<Self>,
        id: PlacementId,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if let Some(route) = ribbon.read(cx).row_route(&id) {
            if ribbon.read(cx).menu_enabled(&id) {
                return false;
            }
            return Self::invoke_row(&ribbon.downgrade(), route, &id, false, window, cx);
        }
        let target = Target::Placement(id);
        if ribbon.read(cx).dropdown(&target) {
            return false;
        }
        Route::new(ribbon, target, cx).commit(Click::Direct, window, cx)
    }

    /// Select a member of a currently mounted radio set, using the same policy as pointer input.
    pub fn select_radio(
        ribbon: &gpui::Entity<Self>,
        id: PlacementId,
        member: ItemId,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let mut route = Route::new(ribbon, Target::Placement(id), cx);
        route.member = Some(member);
        route.commit(Click::Direct, window, cx)
    }

    /// Disarm without dispatching. Hosts receiving an external interruption
    /// (for example a native capture-loss notification) can forward it here.
    /// Returns whether a press was pending.
    pub fn cancel_press(&mut self, cx: &mut Context<Self>) -> bool {
        let armed = self.surfaces.cancel()
            | self.press.take().is_some()
            | self.strip.stop()
            | self.body.stop()
            | self.groups.open.as_ref().is_some_and(|f| f.scroll.stop());
        if armed {
            cx.notify();
        }
        armed
    }

    pub(super) fn bind(
        &self,
        element: Stateful<Div>,
        target: Target,
        rect: ribbonkit_themes::Rect,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.bind_part(element, target, rect, false, cx)
    }

    pub(super) fn bind_part(
        &self,
        element: Stateful<Div>,
        target: Target,
        rect: ribbonkit_themes::Rect,
        arrow: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.bind_option(element, target, rect, arrow, None, cx)
    }

    pub(super) fn bind_option(
        &self,
        element: Stateful<Div>,
        target: Target,
        rect: ribbonkit_themes::Rect,
        arrow: bool,
        member: Option<ItemId>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let route = Rc::new(Route {
            member,
            arrow,
            surface: self.surface(&target).map(|f| f.epoch),
            ribbon: cx.weak_entity(),
            generation: self.generation,
            target,
        });
        let mouse = route.clone();
        let key = route.clone();
        let click = route.clone();
        let focus = route.clone();
        let reveal = route.clone();
        let element = if arrow || self.dropdown(&route.target) {
            let expand = route.clone();
            let collapse = route.clone();
            let epoch = self.surfaces.epoch();
            element
                .on_a11y_action(Action::Expand, move |_, w, a| {
                    let _ = expand.ribbon.update(a, |r, cx| {
                        if expand.live(r)
                            && let Target::Placement(id) = &expand.target
                        {
                            r.open_menu(id, w, cx);
                        }
                    });
                })
                .on_a11y_action(Action::Collapse, move |_, w, a| {
                    let _ = collapse.ribbon.update(a, |r, cx| {
                        if collapse.live(r)
                            && epoch.is_some()
                            && r.surfaces.epoch() == epoch
                            && let Target::Placement(id) = &collapse.target
                            && r.open_menu_id() == Some(id)
                        {
                            r.close_menu(w, cx);
                        }
                    });
                })
        } else if let Target::Group(id) = &route.target {
            let expand = route.clone();
            let collapse = route.clone();
            let epoch = self
                .groups
                .open
                .as_ref()
                .filter(|f| &f.id == id)
                .map(|f| f.epoch);
            element
                .on_a11y_action(Action::Expand, move |_, w, a| {
                    let _ = expand.ribbon.update(a, |r, cx| {
                        if expand.live(r)
                            && let Target::Group(id) = &expand.target
                        {
                            r.open_group(id, w, cx);
                        }
                    });
                })
                .on_a11y_action(Action::Collapse, move |_, w, a| {
                    let _ = collapse.ribbon.update(a, |r, cx| {
                        if collapse.live(r)
                            && epoch.is_some()
                            && r.groups.open.as_ref().map(|f| f.epoch) == epoch
                        {
                            r.close_group(w, cx);
                        }
                    });
                })
        } else if self.is_minimized()
            && let Target::Tab(id) = &route.target
        {
            let epoch = self
                .temporary_epoch()
                .filter(|_| self.session.selected_tab() == Some(id));
            let expand = route.clone();
            let collapse = route.clone();
            element
                .aria_expanded(epoch.is_some())
                .on_a11y_action(Action::Expand, move |_, w, a| {
                    let _ = expand.ribbon.update(a, |r, cx| {
                        if expand.live(r)
                            && let Target::Tab(tab) = &expand.target
                        {
                            r.expand_tab(tab.clone(), false, w, cx);
                        }
                    });
                })
                .on_a11y_action(Action::Collapse, move |_, w, a| {
                    let _ = collapse.ribbon.update(a, |r, cx| {
                        if collapse.live(r) && epoch.is_some() && epoch == r.temporary_epoch() {
                            r.close_temporary_body(w, cx);
                        }
                    });
                })
        } else {
            element
        };
        element
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let _ = mouse.ribbon.update(cx, |r, cx| {
                    if mouse.live(r) {
                        if let Target::Placement(id) = &mouse.target
                            && (mouse.arrow || r.dropdown(&mouse.target))
                        {
                            window.prevent_default();
                            if r.open_menu_id() == Some(id) {
                                r.close_menu(window, cx);
                            } else {
                                r.open_menu(id, window, cx);
                            }
                        } else {
                            if matches!(&mouse.target, Target::Placement(id) if r.open_menu_id() == Some(id)) {
                                r.close_menu(window, cx);
                            }
                            if let Some(member)=&mouse.member {
                                // The roving handle is still on the previous row for this frame.
                                // Do not let the default mouse focus step blur it on release.
                                window.prevent_default();
                                r.radio_focus=Some((mouse.target.clone(),member.clone()));
                                window.focus(&r.handles[&mouse.target],cx);
                            }
                            Route::arm(Some(&mouse.target),mouse.member.clone(), r, Press::Mouse, window, cx);
                        }
                    } else {
                        // A stale GPUI hitbox must not take focus from the repaired target.
                        window.prevent_default();
                    }
                });
            })
            .on_key_down(move |event, window, cx| key.key_down(event, window, cx))
            .on_click(move |event, window, cx| {
                if let Some(input) = Click::from_event(event) {
                    click.commit(input, window, cx);
                }
            })
            .on_a11y_action(Action::Focus, move |_, window, cx| {
                focus.request_focus(window, cx)
            })
            .on_a11y_action(Action::ScrollIntoView, move |_, _, cx| {
                let _ = reveal.ribbon.update(cx, |r, cx| {
                    if reveal.live(r) {
                        let row = r.viewport_for(&reveal.target);
                        if row.stop() | row.reveal_item(rect) {
                            r.press = None;
                            cx.notify();
                        }
                    }
                });
            })
            .on_a11y_action(Action::Click, move |_, window, cx| {
                route.commit(Click::Direct, window, cx);
            })
    }

    pub(super) fn bind_minimize(&self, button: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let generation = self.generation;
        let live =
            move |r: &Ribbon| !r.suspended && r.is_minimizable() && generation == r.generation;
        let owner = cx.weak_entity();
        button
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |r, _, w, cx| {
                    if live(r) {
                        Route::arm(None, None, r, Press::Mouse, w, cx);
                    } else {
                        w.prevent_default();
                    }
                }),
            )
            .on_key_down(cx.listener(move |r, event: &KeyDownEvent, w, cx| {
                if !live(r) || !r.minimize.toggle.as_ref().is_some_and(|h| h.is_focused(w)) {
                    return;
                }
                if event.keystroke.modifiers.modified() {
                    r.cancel_press(cx);
                    return;
                }
                let button = match event.keystroke.key.as_str() {
                    "space" => Press::Space,
                    "enter" => Press::Enter,
                    "escape" => {
                        if !r.cancel_press(cx) && !r.close_temporary_body(w, cx) {
                            r.focus_entry(w, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => {
                        r.cancel_press(cx);
                        return;
                    }
                };
                if !event.is_held {
                    Route::arm(None, None, r, button, w, cx);
                }
                cx.stop_propagation();
            }))
            .on_click(cx.listener(move |r, event: &ClickEvent, w, cx| {
                if !live(r) {
                    return;
                }
                if let Some(input) = Click::from_event(event)
                    && input.press().is_none_or(|p| {
                        r.press
                            .as_ref()
                            .is_some_and(|a| a.target.is_none() && a.button == p)
                    })
                {
                    r.toggle_minimized(w, cx);
                }
            }))
            .on_a11y_action(Action::Click, move |_, w, a| {
                let _ = owner.update(a, |r, cx| {
                    if live(r) {
                        r.toggle_minimized(w, cx);
                    }
                });
            })
    }
}

// Observe once per mounted ribbon, including releases outside its hitboxes.
// Attach on every frame so a down and up before the next paint are covered.
pub(super) fn watch_pointer(ribbon: WeakEntity<Ribbon>, window: &mut Window) {
    let down = ribbon.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, w, cx| {
        if phase.capture() {
            let _ = down.update(cx, |r, cx| r.capture_press(event.position, w, cx));
        }
    });
    let motion = ribbon.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.capture()
            && let Some(entity) = motion.upgrade()
            && entity.read(cx).open_menu_id().is_some()
        {
            entity.update(cx, |r, cx| r.menu_motion(event, cx));
        }
        if phase.capture()
            && (event.pressed_button != Some(MouseButton::Left)
                || motion.upgrade().is_some_and(|entity| {
                    let r = entity.read(cx);
                    r.body.outside_held_button(event.position)
                        || r.strip.outside_held_button(event.position)
                        || r.groups
                            .open
                            .as_ref()
                            .is_some_and(|f| f.scroll.outside_held_button(event.position))
                }))
        {
            cancel_if_armed(&motion, cx, true);
        }
    });
    let exit = ribbon.clone();
    window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
        if phase.capture() && exit.upgrade().is_some_and(|r| r.read(cx).repeating()) {
            cancel_if_armed(&exit, cx, true);
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if !phase.capture() {
            return;
        }
        if let Some(entity) = ribbon.upgrade()
            && let Some(epoch) = entity.read(cx).surfaces.epoch()
        {
            let weak = ribbon.clone();
            cx.defer(move |a| {
                let _ = weak.update(a, |r, cx| {
                    if r.surfaces.epoch() == Some(epoch) && r.surfaces.cancel() {
                        cx.notify();
                    }
                });
            });
        }
        if event.button != MouseButton::Left
            || ribbon.upgrade().is_some_and(|r| r.read(cx).repeating())
        {
            cancel_if_armed(&ribbon, cx, true);
        } else if let Some(entity) = ribbon.upgrade()
            && let Some(armed) = &entity.read(cx).press
            && armed.button == Press::Mouse
        {
            // Give GPUI's bubble-phase click the first opportunity to commit.
            Armed::cancel_after_dispatch(Rc::downgrade(armed), cx);
        }
    });
}

fn cancel_if_armed(ribbon: &WeakEntity<Ribbon>, cx: &mut App, mouse_only: bool) {
    if let Some(entity) = ribbon.upgrade()
        && (entity.read(cx).repeating()
            || entity
                .read(cx)
                .press
                .as_ref()
                .is_some_and(|a| !mouse_only || a.button == Press::Mouse))
    {
        entity.update(cx, |r, cx| r.cancel_press(cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RibbonOptions;
    use gpui::{ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
    use ribbonkit_core::{Command, CommandKind, Group, Placement, RibbonDraft, RibbonSession, Tab};
    use std::cell::Cell;

    #[test]
    fn accessible_requests_reveal_again_cancel_pending_input_and_reject_stale_routes() {
        let mut app = TestAppContext::single();
        let clicks = Rc::new(Cell::new(0));
        let sink = clicks.clone();
        let (ribbon, cx) = app.add_window_view(|w, cx| {
            let mut group = Group::new("group", "Commands");
            group.items = (0..6)
                .map(|i| Placement::new(format!("item{i}"), "copy"))
                .collect();
            let mut tab = Tab::new("home", "Home");
            tab.groups.push(group);
            let def = RibbonDraft {
                fields: Vec::new(),
                tabs: vec![tab, Tab::new("view", "View")],
                commands: vec![Command::new("copy", "Copy", CommandKind::Action)],
            }
            .build()
            .unwrap();
            Ribbon::new(
                RibbonSession::new(def),
                RibbonOptions::try_new("test", "Commands").unwrap(),
                w,
                cx,
                move |_, _, _| sink.set(sink.get() + 1),
            )
        });
        cx.simulate_resize(size(px(140.), px(240.)));
        cx.run_until_parked();
        let (route, hit) = cx.update(|w, a| {
            w.draw(a).clear(a);
            let r = ribbon.read(a);
            let item = &r.view.layout.groups[0].items[0];
            (
                Route {
                    member: None,
                    arrow: false,
                    surface: None,
                    ribbon: ribbon.downgrade(),
                    generation: r.generation,
                    target: Target::Placement(item.id.clone()),
                },
                point(
                    px(item.target.start + item.target.width / 2.),
                    px(item.target.top + item.target.height / 2.),
                ),
            )
        });
        cx.update(|w, a| route.request_focus(w, a));
        cx.run_until_parked();
        cx.simulate_event(ScrollEvent {
            position: hit,
            delta: ScrollDelta::Pixels(point(px(-500.), px(0.))),
            ..Default::default()
        });
        cx.run_until_parked();
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert!(r.body.offset() > f32::from(hit.x));
            assert!(r.handles[&route.target].is_focused(w));
        });
        cx.update(|w, a| route.request_focus(w, a));
        cx.run_until_parked();
        cx.update(|_, a| {
            let r = ribbon.read(a);
            // At any positive offset the start arrow would cover this item.
            assert_eq!(r.body.offset(), 0.);
        });
        cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
        cx.update(|w, a| {
            assert!(
                ribbon
                    .read(a)
                    .press
                    .as_ref()
                    .is_some_and(|p| p.target.as_ref() == Some(&route.target))
            );
            route.commit(Click::Direct, w, a);
        });
        cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
        assert_eq!(clicks.get(), 1);
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                r.select_tab("view".into(), w, cx).unwrap();
                r.select_tab("home".into(), w, cx).unwrap();
            });
            route.request_focus(w, a);
            route.commit(Click::Direct, w, a);
            assert!(!ribbon.read(a).handles[&route.target].is_focused(w));
        });
        assert_eq!(clicks.get(), 1);
    }
}
