use super::{Scroll, State, Viewport};
use crate::{Ribbon, ScrollAction, view::ink};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Context, MouseButton, Pixels, Role, Subscription,
    Task, WeakEntity, Window, accesskit::Action, div, prelude::*, px, svg,
};
use std::time::{Duration, Instant};

const LEFT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 12"><path d="M6.25 1.5 1.75 6 6.25 10.5" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
const RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 12"><path d="M1.75 1.5 6.25 6 1.75 10.5" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub(super) struct Hold {
    action: ScrollAction,
    bounds: Bounds<Pixels>,
    _task: Task<()>,
    _keys: Subscription,
    _bounds: Subscription,
}

impl State {
    fn available(&self, action: ScrollAction) -> bool {
        let (start, end) = self.axis.insets(self.offset);
        if action.start() { start > 0. } else { end > 0. }
    }

    fn can_repeat(&self, action: ScrollAction) -> bool {
        if action.start() {
            self.target() > 0.
        } else {
            self.target() < self.axis.limit
        }
    }

    fn advance(&mut self, action: ScrollAction, now: Option<Instant>) -> bool {
        let step = self.axis.step();
        self.available(action) && self.step_by(if action.start() { -step } else { step }, now)
    }
}

impl Scroll {
    pub(crate) fn stop(&self) -> bool {
        self.0.borrow_mut().hold.take().is_some()
    }

    pub(crate) fn holding(&self) -> bool {
        self.0.borrow().hold.is_some()
    }

    pub(crate) fn outside_held_button(&self, position: gpui::Point<Pixels>) -> bool {
        self.0
            .borrow()
            .hold
            .as_ref()
            .is_some_and(|h| !h.bounds.contains(&position))
    }
}

impl Ribbon {
    fn scroller(&self, action: ScrollAction, surface: Option<u64>) -> Option<&Scroll> {
        if let Some(token) = surface {
            return self
                .groups
                .open
                .as_ref()
                .filter(|f| f.epoch == token)
                .map(|f| &f.scroll);
        }
        Some(if action.strip() {
            &self.strip
        } else {
            &self.body
        })
    }

    pub(crate) fn repeating(&self) -> bool {
        self.strip.holding()
            || self.body.holding()
            || self
                .groups
                .open
                .as_ref()
                .is_some_and(|f| f.scroll.holding())
    }
}

#[derive(Clone)]
struct Route {
    surface: Option<u64>,
    owner: WeakEntity<Ribbon>,
    generation: u64,
    action: ScrollAction,
    bounds: Bounds<Pixels>,
}

impl Route {
    fn invoke(&self, hold: bool, window: &mut Window, cx: &mut App) {
        let action = self.action;
        let generation = self.generation;
        let bounds = self.bounds;
        let _ = self.owner.update(cx, |r, cx| {
            if r.suspended || r.generation != generation {
                return;
            }
            let Some(scroll) = r.scroller(action, self.surface).cloned() else {
                return;
            };
            if !scroll.0.borrow_mut().advance(action, r.motion_start(cx)) {
                return;
            }
            r.press = None;
            scroll.stop();
            if hold && scroll.0.borrow().can_repeat(action) {
                scroll.0.borrow_mut().hold =
                    Some(repeat(action, generation, self.surface, bounds, window, cx));
            }
            cx.notify();
        });
    }
}

// The row owns the cancellable task. The task keeps only weak window/entity
// references and never asks for animation frames between ticks.
fn repeat(
    action: ScrollAction,
    generation: u64,
    surface: Option<u64>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut Context<Ribbon>,
) -> Hold {
    let owner = window.window_handle();
    let keys = cx.observe_keystrokes(move |r, _, w, cx| {
        if owner == w.window_handle() && r.scroller(action, surface).is_some_and(Scroll::stop) {
            cx.notify();
        }
    });
    let resize = cx.observe_window_bounds(window, |r, _, cx| {
        r.cancel_press(cx);
    });
    let task = cx.spawn_in(window, async move |weak, cx| {
        let mut delay = 300;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            let again = weak.update_in(cx, |r, w, cx| {
                let Some(row) = r.scroller(action, surface) else {
                    return false;
                };
                let mut state = row.0.borrow_mut();
                if !state
                    .hold
                    .as_ref()
                    .is_some_and(|h| h.action == action && h.bounds == bounds)
                {
                    return false;
                }
                let more = !r.suspended
                    && w.is_window_active()
                    && r.generation == generation
                    && bounds.contains(&w.mouse_position())
                    && state.advance(action, r.motion_start(cx))
                    && state.can_repeat(action);
                if !more {
                    state.hold = None;
                }
                cx.notify();
                more
            });
            if !matches!(again, Ok(true)) {
                break;
            }
            delay = 60;
        }
    });
    Hold {
        action,
        bounds,
        _task: task,
        _keys: keys,
        _bounds: resize,
    }
}

impl Viewport {
    pub(super) fn button_at(
        &self,
        rect: Bounds<Pixels>,
        left: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        use ScrollAction::*;
        let action = match (self.strip, left != self.rtl) {
            (true, true) => StripStart,
            (true, false) => StripEnd,
            (false, true) if self.surface.is_some() => FlyoutStart,
            (false, false) if self.surface.is_some() => FlyoutEnd,
            (false, true) => BodyStart,
            (false, false) => BodyEnd,
        };
        let entity = self.owner.upgrade()?;
        let r = entity.read(cx);
        let theme = &r.options.theme;
        let colors = theme.colors();
        let classic = theme.classic_colors();
        let surface = if self.strip {
            classic.strip_scroll
        } else {
            classic.body_scroll
        };
        let held = self
            .scroll
            .0
            .borrow()
            .hold
            .as_ref()
            .is_some_and(|h| h.action == action);
        let mut label = r.options.resources.scroll_label(action);
        let id = if self.surface.is_some() {
            let f = r.groups.open.as_ref()?;
            let name = &r.view.nodes[&ribbonkit_core::Target::Group(f.id.clone())].name;
            label = format!("{name} — {label}").into();
            let prefix = r.options.ids.node("scroll/flyout", f.id.as_str());
            format!("{prefix}/{}", if action.start() { "start" } else { "end" }).into()
        } else {
            r.options.ids.node(
                if self.strip {
                    "scroll/strip"
                } else {
                    "scroll/body"
                },
                if action.start() { "start" } else { "end" },
            )
        };
        let route = Route {
            surface: self.surface,
            owner: self.owner.clone(),
            generation: r.generation,
            action,
            bounds: rect.intersect(&window.content_mask().bounds),
        };
        if route.bounds.size.width <= px(0.) || route.bounds.size.height <= px(0.) {
            return None;
        }
        // A raised temporary row can start above its fixed panel. Keep the
        // button's AccessKit rectangle inside the same clip as its hit area.
        let rect = if !self.strip && self.surface.is_none() && r.is_minimized() {
            route.bounds
        } else {
            rect
        };
        let mouse = route.clone();
        let tap = route.clone();
        let mut button = div()
            .id(id.clone())
            .size_full()
            .p(px(theme.metrics().scroll_button_margin()))
            .bg(ink(if self.strip {
                colors.tab_strip
            } else {
                colors.body
            }))
            .when(!self.closing, |b| {
                b.accessibility_id(id.clone())
                    .role(Role::Button)
                    .aria_label(label)
                    .group(id.clone())
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        mouse.invoke(true, window, cx);
                    })
                    .on_click(move |event, window, cx| {
                        if matches!(event, gpui::ClickEvent::Touch(_)) {
                            tap.invoke(false, window, cx);
                        }
                    })
                    .on_a11y_action(Action::Click, move |_, window, cx| {
                        route.invoke(false, window, cx)
                    })
            })
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(theme.metrics().control_radius))
                    .border_1()
                    .border_color(ink(colors.body_border))
                    .bg(ink(surface))
                    .when(!self.closing, |d| {
                        d.group_hover(id, |style| {
                            style.bg(ink(if held { colors.pressed } else { colors.hover }))
                        })
                    })
                    .child(
                        svg()
                            .data(if left { LEFT } else { RIGHT })
                            .w(px(8.))
                            .h(px(12.))
                            .text_color(ink(colors.primary_text)),
                    ),
            )
            .into_any_element();
        button.layout_as_root(rect.size.map(AvailableSpace::Definite), window, cx);
        button.prepaint_at(rect.origin, window, cx);
        Some(button)
    }
}
