use crate::Ribbon;
use gpui::{
    App, ClickEvent, Context, Div, KeyboardButton, MouseButton, Stateful, WeakEntity, Window,
    accesskit::Action, prelude::*,
};
use ribbonkit_core::Input;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    Mouse,
    Enter,
    Space,
}

struct Route {
    ribbon: WeakEntity<Ribbon>,
    generation: u64,
    input: Input,
}

impl Route {
    fn mouse_armed(&self, ribbon: &Ribbon) -> bool {
        self.generation == ribbon.generation
            && matches!(&ribbon.press, Some((input, Press::Mouse)) if input == &self.input)
    }

    fn arm(&self, press: Press, cx: &mut App) {
        let _ = self.ribbon.update(cx, |r, cx| {
            if !r.suspended && r.generation == self.generation {
                r.press = Some((self.input.clone(), press));
                cx.notify();
            }
        });
    }

    // GPUI pairs edges and checks focus generation. The ribbon also checks
    // the original route, which can change without changing an element ID.
    fn commit(&self, press: Option<Press>, window: &mut Window, cx: &mut App) {
        let delivery = self.ribbon.update(cx, |r, cx| {
            if r.suspended || r.generation != self.generation {
                return None;
            }
            let armed = r.press.take();
            if armed.is_some() {
                cx.notify();
            }
            if let Some(button) = press
                && armed != Some((self.input.clone(), button))
            {
                return None;
            }
            match &self.input {
                Input::SelectTab(id) => {
                    let _ = r.select_tab(id.clone(), window, cx);
                    None
                }
                Input::Activate(_) => {
                    let outcome = r.session.dispatch(self.input.clone()).ok()?;
                    if outcome.changed && armed.is_none() {
                        cx.notify();
                    }
                    Some((outcome.activation?, r.sink.clone()))
                }
            }
        });
        if let Ok(Some((activation, sink))) = delivery {
            sink(activation, window, cx);
        }
    }
}

impl Ribbon {
    pub(super) fn bind(
        &self,
        element: Stateful<Div>,
        input: Input,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let route = Rc::new(Route {
            ribbon: cx.weak_entity(),
            generation: self.generation,
            input,
        });
        let mouse = route.clone();
        let key = route.clone();
        let click = route.clone();
        element
            .cursor_pointer()
            .when(route.mouse_armed(self), |element| {
                let route = route.clone();
                element.on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    let _ = route.ribbon.update(cx, |r, cx| {
                        if route.mouse_armed(r) {
                            r.press = None;
                            cx.notify();
                        }
                    });
                })
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                mouse.arm(Press::Mouse, cx)
            })
            .on_key_down(move |event, _, cx| {
                if event.is_held || event.keystroke.modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" => key.arm(Press::Enter, cx),
                    "space" => key.arm(Press::Space, cx),
                    _ => {}
                }
            })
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
