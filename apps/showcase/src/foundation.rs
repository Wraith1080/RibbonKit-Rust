//! The showcase owns the frame, settings and diagnostics around the reusable ribbon.
mod demo;
mod languages;
mod mount;
use crate::{Page, Palette, Showcase, eyebrow};
use demo::{Demo, Setting};
use gpui::{
    Context, Div, Entity, FontWeight, Rgba, Role, SharedString, Stateful, Toggled, div, prelude::*,
    px, rgb,
};
use languages::Language;
pub(crate) use mount::Assets;
use ribbonkit_gpui::Ribbon;
use ribbonkit_themes::{ControlSize, Rgb};

fn color(Rgb(r, g, b): Rgb) -> Rgba {
    rgb(u32::from_be_bytes([0, r, g, b]))
}

fn toggle(value: bool) -> Toggled {
    if value { Toggled::True } else { Toggled::False }
}

pub(super) struct Foundation {
    demo: Demo,
    ribbon: Entity<Ribbon>,
}

impl Foundation {
    pub(crate) fn ribbon(&self) -> Entity<Ribbon> {
        self.ribbon.clone()
    }

    pub(crate) fn counts(&self) -> (u32, u32) {
        (self.demo.log.clicks, self.demo.log.executions)
    }

    fn row(&self) -> Div {
        div()
            .flex()
            .items_center()
            .when(self.demo.rtl, |r| r.flex_row_reverse())
    }

    pub(crate) fn probe_resources(
        &mut self,
        alternate: bool,
        w: &mut gpui::Window,
        a: &mut gpui::App,
    ) {
        self.ribbon.update(a, |r, cx| {
            self.demo.set_language(
                if alternate {
                    Language::Indonesian
                } else {
                    Language::English
                },
                r,
                w,
                cx,
            );
            if self.demo.selected_for(Setting::Touch, r.session()) != alternate {
                self.demo.toggle(Setting::Touch, r, w, cx);
            }
        });
    }

    fn frame(&self, constrained: bool, probe_width: Option<f32>, cx: &gpui::App) -> Div {
        let c = self.demo.theme.colors();
        let m = self.demo.theme.metrics();
        let frame = div()
            .flex()
            .flex_col()
            .flex_none()
            .bg(color(c.surround))
            .rounded(px(m.body_radius))
            .overflow_hidden()
            .border_1()
            .border_color(color(c.body_border))
            .child(
                self.row()
                    .h(px(30.))
                    .justify_center()
                    .gap_2()
                    .bg(color(c.title_background))
                    .text_color(color(c.title_text))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(crate::logo(15., color(c.title_text)))
                    .child("Project brief"),
            );
        frame
            // Leave room for side panels so the resize sweep crosses the body extent.
            .when(constrained, |f| f.mx(px(108.)))
            .when_some(
                probe_width.or_else(|| self.demo.width.limit(self.ribbon.read(cx))),
                |f, width| f.w(px(width)).max_w_full().self_center(),
            )
            .when(self.demo.narrow, |f| f.w(px(224.)).self_center())
            .child(self.ribbon.clone())
    }
}

impl Showcase {
    fn option(&self, option: Setting, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let demo = &self.foundation().demo;
        let session = self.foundation().session(cx);
        let on = demo.selected_for(option, session);
        let (key, label) = match option {
            Setting::Controls => ("controls", "Controls".into()),
            Setting::Adaptive => ("adaptive", "Adaptive".into()),
            Setting::ReduceMotion => ("reduce-motion", "Reduce motion".into()),
            Setting::InlineOnly => ("inline-only", "Inline only".into()),
            Setting::Width => (
                "width",
                if !demo.inline_only && demo.width == demo::PreviewWidth::Minimum {
                    "Width · Collapsed".into()
                } else {
                    format!("Width · {}", demo.width.label())
                },
            ),
            Setting::Inspect => ("inspect", "Inspect".into()),
            Setting::Narrow => ("narrow", "Narrow".into()),
            Setting::Language => ("language", demo.language.button().to_owned()),
            Setting::LockHome => ("lock-home", "Lock Home".into()),
            Setting::LockClipboard => ("lock-clipboard", "Lock Clipboard".into()),
            Setting::Direction => ("direction", "RTL".into()),
            Setting::Touch => ("density", "Touch".into()),
            Setting::Accent => ("accent", "Teal accent".into()),
            Setting::Title => ("title", "Color title".into()),
            Setting::Disable => (
                "disable",
                format!("Disable {}", demo.toggle_source(session).0),
            ),
            Setting::Check => ("check", format!("Check {}", demo.toggle_source(session).0)),
            Setting::TabVisibility => ("visibility", demo.tab_action(session)),
        };
        let id = SharedString::from(format!("foundation.{key}"));
        div()
            .id(id.clone())
            .accessibility_id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .when(
                !matches!(
                    option,
                    Setting::Language | Setting::TabVisibility | Setting::Width | Setting::Inspect
                ),
                |b| b.aria_toggled(toggle(on)),
            )
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .h(px(31.))
            .px(px(11.))
            .when(
                demo.adaptive
                    && matches!(
                        option,
                        Setting::Adaptive | Setting::InlineOnly | Setting::Width | Setting::Inspect
                    ),
                |b| b.px(px(7.)),
            )
            .rounded(px(6.))
            .border_1()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .bg(if on { p.tint } else { p.panel })
            .text_color(if on { p.accent } else { p.text })
            .border_color(if on { p.accent } else { p.line })
            .hover(move |s| s.bg(p.hover))
            .focus_visible(move |s| s.border_color(p.text))
            .child(label)
            .on_click(cx.listener(move |this, _, w, cx| {
                if this.page == Page::Foundation {
                    this.foundation_mut().toggle(option, w, cx);
                    cx.notify();
                }
            }))
    }

    pub(super) fn foundation_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        use Setting::*;
        let heading = "Foundations";
        let demo = &self.foundation().demo;
        let c = demo.theme.colors();
        let m = demo.theme.metrics();
        let last = demo.log.last.as_deref().unwrap_or("None");
        let checked = demo.toggle_state(self.foundation().session(cx)).checked == Some(true);
        let summary = match demo.log.executions {
            1 => "1 execution".to_owned(),
            n => format!("{n} executions"),
        };
        let result = format!(
            "{summary}, last activation {last}, checked {checked}, clicks {}",
            demo.log.clicks
        );
        let row_label = if m.minimum_target() > 0. {
            "Min row"
        } else {
            "Row"
        };
        let dimensions = format!(
            "{row_label} {:.0}   /   Icons {:.0}, {:.0} px",
            m.groups_row_height(0.),
            m.icon_size(ControlSize::Small),
            m.icon_size(ControlSize::Large)
        );
        let row = |title, options: [Setting; 4]| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(eyebrow(title, p).w(px(97.)))
                .children(options.map(|o| self.option(o, p, cx)))
        };
        let swatch = |label: &'static str, value: Rgb| {
            let Rgb(r, g, b) = value;
            let code = format!("#{r:02X}{g:02X}{b:02X}");
            div()
                .id(label)
                .role(Role::Label)
                .aria_value(format!("{label} {code}"))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(
                    div()
                        .size(px(14.))
                        .bg(color(value))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(p.line),
                )
                .child(label)
                .child(div().text_color(p.muted).child(code))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .child(
                        div()
                            .id("heading")
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(24.))
                            .child(heading),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.option(ReduceMotion, p, cx))
                            .child(self.option(LockHome, p, cx))
                            .child(self.option(Language, p, cx))
                            .child(self.option(Direction, p, cx)),
                    ),
            )
            .child(self.foundation().frame(
                self.workload.is_some_and(|w| w.constrained()),
                self.probe.as_ref().and_then(|p| p.child_width),
                cx,
            ))
            .child(
                div()
                    .id("result")
                    .accessibility_id("foundation.result")
                    .role(Role::Label)
                    .aria_value(result)
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(26.))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(eyebrow("LAST CLICK", p))
                            .child(last.to_owned()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().rounded_full().size(px(7.)).bg(if checked {
                                p.accent
                            } else {
                                p.muted
                            }))
                            .child(if checked { "Checked" } else { "Unchecked" }),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child(summary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_2()
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(12.))
                    .child(row("HOST", [Disable, Check, TabVisibility, Narrow]))
                    .child(row("OFFICE 2024", [Accent, Title, Touch, LockClipboard])),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(8.))
                    .child(self.option(Adaptive, p, cx))
                    .when(!demo.inline_only, |bar| {
                        bar.child(self.option(Controls, p, cx))
                    })
                    .when(!demo.adaptive, |bar| {
                        bar.child(swatch("Marker", c.selected_tab_underline))
                            .child(swatch("Check", c.checked))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(dimensions),
                            )
                    })
                    .when(demo.adaptive, |bar| {
                        if self.foundation().ribbon.read(cx).inline_widths().is_none() {
                            return bar.child("Select Home for inline sizing");
                        }
                        bar.when(!demo.controls, |bar| {
                            bar.child(self.option(InlineOnly, p, cx))
                        })
                        .child(self.option(Width, p, cx))
                        .child(self.option(Inspect, p, cx))
                        .child(
                            div()
                                .id("fit")
                                .accessibility_id("foundation.fit")
                                .role(Role::Label)
                                .when_some(demo.report.clone(), |label, report| {
                                    label.aria_value(report)
                                })
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(demo.report.clone().unwrap_or_else(|| {
                                    if demo.inline_only {
                                        "Resize and scroll"
                                    } else {
                                        "Click a collapsed group"
                                    }
                                    .into()
                                })),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests;
