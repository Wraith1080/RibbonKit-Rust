use crate::{Page, Palette, Showcase, control, eyebrow, logo, primary, views::page};
use gpui::{
    Context, Div, FontWeight, Role, Window, WindowBackgroundAppearance as Backdrop,
    WindowControlArea, div, prelude::*, px, rgb,
};

pub const BACKDROPS: [(&str, Backdrop); 5] = [
    ("Opaque", Backdrop::Opaque),
    ("Transparent", Backdrop::Transparent),
    ("Blurred", Backdrop::Blurred),
    ("Mica", Backdrop::MicaBackdrop),
    ("Mica Alt", Backdrop::MicaAltBackdrop),
];

impl Showcase {
    pub(super) fn titlebar(&self, p: Palette, window: &Window) -> Div {
        use WindowControlArea::*;
        let maximized = window.is_maximized();
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .id("drag")
                    .window_control_area(Drag)
                    .flex()
                    .h_full()
                    .flex_1()
                    .items_center()
                    .pl_5()
                    .gap_2()
                    .child(logo(23., p.accent))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16.))
                            .child("RibbonKit"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .ml_2()
                            .child("GPUI Showcase"),
                    ),
            )
            // The Windows backend handles non-client mouse releases, including restore.
            .children(
                [
                    (Min, "Minimize", "−"),
                    (
                        Max,
                        if maximized { "Restore" } else { "Maximize" },
                        if maximized { "❐" } else { "□" },
                    ),
                    (Close, "Close", "×"),
                ]
                .into_iter()
                .map(|(area, name, glyph)| {
                    div()
                        .id(name)
                        // The system already publishes the caption controls to UIA.
                        .window_control_area(area)
                        .w(px(46.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(18.))
                        .hover(move |s| {
                            if name == "Close" {
                                s.bg(rgb(0xbb2237)).text_color(rgb(0xffffff))
                            } else {
                                s.bg(p.hover)
                            }
                        })
                        .child(glyph)
                }),
            )
    }

    pub(super) fn tab(&self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup {
            let i = self
                .choices
                .iter()
                .position(|item| item.is_focused(window))
                .unwrap_or(0);
            let len = self.choices.len();
            let next = if backwards {
                (i + len - 1) % len
            } else {
                (i + 1) % len
            };
            window.focus(&self.choices[next], cx);
        } else if backwards {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
    }

    pub(super) fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup {
            self.popup = false;
            window.focus(&self.trigger, cx);
            cx.notify();
        }
    }

    pub(super) fn window_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        let selected = BACKDROPS
            .iter()
            .position(|(_, b)| *b == self.backdrop)
            .unwrap_or(0);
        let trigger = primary("Choose backdrop", p)
            .track_focus(&self.trigger)
            .aria_expanded(self.popup)
            .child("Choose backdrop  ▾")
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.popup {
                    this.close_popup(window, cx);
                } else {
                    this.popup = true;
                    window.focus(&this.choices[selected], cx);
                    cx.notify();
                }
            }));
        let bounds = std::rc::Rc::new(std::cell::Cell::new(None));
        let trigger = div().child(trigger).on_children_prepainted({
            let bounds = bounds.clone();
            move |children, _, _| bounds.set(children.first().copied())
        });
        let hint = "Drag the title bar, hover over maximize, or resize the window from an edge.";
        let note =
            "Look through the area below. Appearance depends on your OS and transparency settings.";
        let details = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_none()
            .bg(p.panel)
            .p_4()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .child(eyebrow("REQUESTED BACKDROP", p))
            .child(
                div()
                    .id("requested-backdrop")
                    .role(Role::Label)
                    .aria_value(format!("Requested {}", BACKDROPS[selected].0))
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(BACKDROPS[selected].0),
            )
            .child(
                div()
                    .id("backdrop-hint")
                    .role(Role::Label)
                    .aria_value(note)
                    .text_color(p.muted)
                    .child(note),
            );
        let caption = if self.custom_chrome {
            "Custom Windows title bar   /   Launch with --native for the system title bar."
        } else {
            "System title bar"
        };
        let footer = div()
            .id("caption-hint")
            .role(Role::Label)
            .aria_value(caption)
            .bg(p.panel)
            .p_3()
            .rounded(px(8.))
            .text_size(px(13.))
            .text_color(p.muted)
            .child(caption);
        let view = page(Page::Window, hint, trigger, p)
            .relative()
            .child(details)
            .child(
                div()
                    .flex_1()
                    .border_1()
                    .border_color(p.line)
                    .rounded(px(10.)),
            )
            .child(footer);
        if !self.popup {
            return view;
        }
        let options = BACKDROPS.iter().enumerate().map(|(i, &(name, value))| {
            control(name, p)
                .track_focus(&self.choices[i])
                .justify_start()
                .aria_selected(selected == i)
                .when(selected == i, |b| b.bg(p.tint).text_color(p.accent))
                .child(name)
                .on_click(cx.listener(move |this, _, window, cx| {
                    // GPUI uses separate accent and DWM paths on Windows.
                    // Reset a previous accent before requesting a DWM material.
                    if matches!(value, Backdrop::MicaBackdrop | Backdrop::MicaAltBackdrop)
                        && matches!(this.backdrop, Backdrop::Transparent | Backdrop::Blurred)
                    {
                        window.set_background_appearance(Backdrop::Opaque);
                    }
                    this.backdrop = value;
                    window.set_background_appearance(value);
                    this.close_popup(window, cx);
                }))
        });
        let popup = div()
            .id("backdrop-list")
            .occlude()
            .role(Role::Group)
            .aria_label("Backdrop options")
            .absolute()
            .right_4()
            .top(px(58.))
            .w(px(210.))
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(p.panel)
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .on_mouse_down_out(cx.listener(
                move |this, event: &gpui::MouseDownEvent, window, cx| {
                    if !bounds.get().is_some_and(|b| b.contains(&event.position)) {
                        this.close_popup(window, cx);
                    }
                },
            ))
            .children(options);
        view.child(popup)
    }
}
