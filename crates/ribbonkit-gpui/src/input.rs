use crate::Ribbon;
use gpui::{
    App, ClickEvent, Context, Div, KeyDownEvent, KeyboardButton, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Stateful, Subscription, WeakEntity, Window, accesskit::Action,
    prelude::*,
};
use ribbonkit_core::{Input, Target};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    Mouse,
    Enter,
    Space,
}

pub(super) struct Armed {
    pub target: Target,
    pub button: Press,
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
    ribbon: WeakEntity<Ribbon>,
    generation: u64,
    target: Target,
}

impl Route {
    fn live(&self, r: &Ribbon) -> bool {
        !r.suspended && self.generation == r.generation && r.handles.contains_key(&self.target)
    }

    fn arm(&self, r: &mut Ribbon, button: Press, window: &mut Window, cx: &mut Context<Ribbon>) {
        let handle = &r.handles[&self.target];
        let owner = window.window_handle();
        r.press = Some(Rc::new(Armed {
            ribbon: self.ribbon.clone(),
            target: self.target.clone(),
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
        let _ = self.ribbon.update(cx, |r, cx| {
            if !self.live(r) || !r.handles[&self.target].is_focused(window) {
                return;
            }
            let stroke = &event.keystroke;
            if stroke.modifiers.modified() {
                r.cancel_press(cx);
                return;
            }
            let key = stroke.key.as_str();
            let button = match key {
                "enter" => Some(Press::Enter),
                "space" => Some(Press::Space),
                _ => None,
            };
            if let Some(button) = button {
                if !event.is_held {
                    self.arm(r, button, window, cx);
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
    }

    // GPUI pairs edges and checks keyboard focus generation. Check our own
    // generation too, since the source behind a stable ID can change.
    fn commit(&self, press: Option<Press>, window: &mut Window, cx: &mut App) {
        let delivery = self.ribbon.update(cx, |r, cx| {
            if !self.live(r) {
                return None;
            }
            if let Some(button) = press
                && (!r.handles[&self.target].is_focused(window)
                    || !r
                        .press
                        .as_ref()
                        .is_some_and(|a| a.target == self.target && a.button == button))
            {
                return None;
            }
            let released = r.cancel_press(cx);
            match &self.target {
                Target::Tab(id) => {
                    let _ = r.select_tab(id.clone(), window, cx);
                    None
                }
                Target::Placement(id) => {
                    let outcome = r.session.dispatch(Input::Activate(id.clone())).ok()?;
                    if outcome.changed && !released {
                        cx.notify();
                    }
                    Some((outcome.activation?, r.sink.clone()))
                }
                _ => unreachable!("only headers and placements receive clicks"),
            }
        });
        if let Ok(Some((activation, sink))) = delivery {
            sink(activation, window, cx);
        }
    }
}

impl Ribbon {
    /// Disarm without dispatching. Hosts receiving an external interruption
    /// (for example a native capture-loss notification) can forward it here.
    /// Returns whether a press was pending.
    pub fn cancel_press(&mut self, cx: &mut Context<Self>) -> bool {
        let armed = self.press.take().is_some();
        if armed {
            cx.notify();
        }
        armed
    }

    pub(super) fn bind(
        &self,
        element: Stateful<Div>,
        target: Target,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let route = Rc::new(Route {
            ribbon: cx.weak_entity(),
            generation: self.generation,
            target,
        });
        let mouse = route.clone();
        let key = route.clone();
        let click = route.clone();
        element
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let _ = mouse.ribbon.update(cx, |r, cx| {
                    if mouse.live(r) {
                        mouse.arm(r, Press::Mouse, window, cx);
                    } else {
                        // A stale GPUI hitbox must not take focus from the repaired target.
                        window.prevent_default();
                    }
                });
            })
            .on_key_down(move |event, window, cx| key.key_down(event, window, cx))
            .on_click(move |event, window, cx| {
                let press = match event {
                    ClickEvent::Mouse(m)
                        if m.down.button == MouseButton::Left
                            && m.up.button == MouseButton::Left =>
                    {
                        Some(Press::Mouse)
                    }
                    ClickEvent::Mouse(_) => return,
                    ClickEvent::Keyboard(k) => Some(match k.button {
                        KeyboardButton::Enter => Press::Enter,
                        KeyboardButton::Space => Press::Space,
                    }),
                    ClickEvent::Touch(_) => None,
                };
                click.commit(press, window, cx);
            })
            .on_a11y_action(Action::Click, move |_, window, cx| {
                route.commit(None, window, cx)
            })
    }
}

// Observe once per mounted ribbon, including releases outside its hitboxes.
// Attach on every frame so a down and up before the next paint are covered.
pub(super) fn watch_pointer(ribbon: WeakEntity<Ribbon>, window: &mut Window) {
    let down = ribbon.clone();
    window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
        if phase.capture() {
            cancel_if_armed(&down, cx, false);
        }
    });
    let motion = ribbon.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.capture() && event.pressed_button != Some(MouseButton::Left) {
            cancel_if_armed(&motion, cx, true);
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if !phase.capture() {
            return;
        }
        if event.button != MouseButton::Left {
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
        && entity
            .read(cx)
            .press
            .as_ref()
            .is_some_and(|a| !mouse_only || a.button == Press::Mouse)
    {
        entity.update(cx, |r, cx| r.cancel_press(cx));
    }
}
