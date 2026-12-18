use crate::{Page, Palette, SIDEBAR, Showcase, control, eyebrow, logo, motion, primary};
use gpui::{
    Bounds, Context, Div, FontWeight, PathBuilder, Role, ScrollDelta, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, px, rgb, size,
};

pub(super) fn page(
    name: Page,
    description: &'static str,
    action: impl IntoElement,
    p: Palette,
) -> Div {
    div().size_full().flex().flex_col().gap_4().child(
        div()
            .flex()
            .flex_col()
            .gap_4()
            .flex_none()
            .when(name == Page::Window, |header| {
                header.bg(p.panel).rounded(px(10.)).p_4()
            })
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
                            .aria_label(name.name())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(25.))
                            .child(name.name()),
                    )
                    .child(action),
            )
            .child(
                div()
                    .id("instructions")
                    .role(Role::Label)
                    .aria_value(description)
                    .text_color(p.muted)
                    .text_size(px(14.))
                    .child(description),
            ),
    )
}

fn stat(label: &'static str, value: impl Into<String>, p: Palette) -> impl IntoElement {
    let value = value.into();
    div()
        .id(label)
        .role(Role::Label)
        .aria_value(format!("{label} {value}"))
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(eyebrow(label, p))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(16.))
                .child(value),
        )
}

fn stats(p: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(10.))
        .bg(p.panel)
        .border_1()
        .border_color(p.line)
        .p_4()
        .gap_3()
}

// A vector silhouette drawn in actual canvas coordinates. No framebuffer sampling.
fn waves(t: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let pt = |u: f32, v: f32| {
                point(
                    bounds.origin.x + bounds.size.width * u,
                    bounds.origin.y + bounds.size.height * v,
                )
            };
            for x in 1..32 {
                for y in 1..16 {
                    window.paint_quad(fill(
                        Bounds::new(pt(x as f32 / 32., y as f32 / 16.), size(px(1.), px(1.))),
                        rgb(0xffffff).alpha(0.22),
                    ));
                }
            }
            for (i, (a, b)) in [
                (0x306fef, 0x9c70fa),
                (0x12d2d1, 0x498bff),
                (0x1257b3, 0x38389a),
            ]
            .into_iter()
            .enumerate()
            {
                let offset = i as f32 * 0.17;
                let mut path = PathBuilder::fill();
                path.move_to(pt(-0.1, 0.32 + offset));
                path.cubic_bezier_to(
                    pt(1.1, 0.08 + offset),
                    pt(0.32, -0.6 + offset + t * 0.6),
                    pt(0.54, 1.55 + offset - t * 0.7),
                );
                path.line_to(pt(1.1, 1.1));
                path.line_to(pt(-0.1, 1.1));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(
                        path,
                        linear_gradient(
                            110.,
                            linear_color_stop(rgb(a), 0.),
                            linear_color_stop(rgb(b), 1.),
                        ),
                    );
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl Showcase {
    pub(super) fn motion_view(
        &self,
        p: Palette,
        t: f32,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let stage_width =
            f32::from(self.preview.unwrap_or_else(|| window.viewport_size()).width) - SIDEBAR - 52.;
        let (x, width) = motion::card_geometry(stage_width, t);
        let ink = rgb(0x2357b0).blend(rgb(0x6a35be).alpha(t));
        let moving = self.motion.running() || self.probe.is_some();
        let summary = if moving {
            None
        } else {
            self.motion.frames.summary()
        };
        let duration = motion::DURATION.as_millis();
        let button = primary("Play transition", p)
            .gap_3()
            .child("Play transition")
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(0xdbeaff))
                    .child("Ctrl+R"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.replay(window, cx)));
        page(
            Page::Motion,
            "Watch the panel move and expand. Play again mid-transition to reverse it.",
            button,
            p,
        )
        .child(
            div()
                .relative()
                .overflow_hidden()
                .flex_1()
                .min_h_0()
                .rounded_t(px(14.))
                .bg(linear_gradient(
                    120.,
                    linear_color_stop(rgb(0x102d61), 0.),
                    linear_color_stop(rgb(0x332865), 1.),
                ))
                .child(waves(t))
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .w(px(width))
                                .h(px(125. + t * 28.))
                                .overflow_hidden()
                                .opacity(0.84 + t * 0.16)
                                .rounded(px(16.))
                                .bg(rgb(0xffffff).alpha(0.88))
                                .border_1()
                                .border_color(rgb(0xffffff))
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .p_5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .child(logo(30., ink))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_size(px(22.))
                                                .text_color(rgb(0x122b54))
                                                .child("RibbonKit"),
                                        ),
                                )
                                .child(div().h(px(6.)).rounded_full().bg(ink))
                                .child(
                                    div()
                                        .h(px(6.))
                                        .w(px(82. + t * 70.))
                                        .rounded_full()
                                        .bg(ink.alpha(0.32)),
                                ),
                        ),
                ),
        )
        .child(
            stats(p)
                .child(stat("DURATION", format!("{duration} ms"), p))
                .child(stat(
                    "INTERVALS",
                    if moving {
                        "Playing".to_string()
                    } else {
                        summary.map_or("Ready".into(), |s| s.count.to_string())
                    },
                    p,
                ))
                .child(stat(
                    "MEDIAN",
                    summary.map_or("-".into(), |s| format!("{:.1} ms", s.median_ms)),
                    p,
                ))
                .child(stat(
                    "P95",
                    summary.map_or("-".into(), |s| format!("{:.1} ms", s.p95_ms)),
                    p,
                )),
        )
        .child(
            div().text_size(px(12.)).text_color(p.muted).child(
                "Intervals measure view renders. Display timing requires a separate capture.",
            ),
        )
    }

    pub(super) fn scroll_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        let reset = control("Reset scroll", p)
            .border_color(p.line)
            .bg(p.panel)
            .child("Reset position")
            .on_click(cx.listener(|this, _, _, cx| {
                this.scroll.set_offset(point(px(0.), px(0.)));
                this.last_input = "Position reset".into();
                cx.notify();
            }));
        page(
            Page::Scroll,
            "Pan the grid with a wheel or two fingers. Try diagonal movement and momentum.",
            reset,
            p,
        )
        .child(
            div()
                .id("grid")
                .role(Role::ScrollView)
                .aria_label("Two-axis scroll sample")
                .flex_1()
                .min_h_0()
                .rounded(px(10.))
                .border_1()
                .border_color(p.line)
                .overflow_scroll()
                .track_scroll(&self.scroll)
                .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, _, cx| {
                    this.last_input = match event.delta {
                        ScrollDelta::Pixels(d) => format!(
                            "Pixels     X   {:.1}      Y   {:.1}",
                            f32::from(d.x),
                            f32::from(d.y)
                        ),
                        ScrollDelta::Lines(d) => {
                            format!("Lines     X   {:.2}      Y   {:.2}", d.x, d.y)
                        }
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(1600.))
                        .flex_none()
                        .children((0..40).map(|row| {
                            div()
                                .flex()
                                .h(px(42.))
                                .flex_none()
                                .children((0..10).map(move |col| {
                                    let marked = (row + col) % 6 == 0;
                                    div()
                                        .w(px(160.))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .px_4()
                                        .bg(if marked { p.tint } else { p.panel })
                                        .text_color(if marked { p.accent } else { p.muted })
                                        .border_b_1()
                                        .border_r_1()
                                        .border_color(p.line)
                                        .child(format!(
                                            "{}   /   {:02}",
                                            (b'A' + col) as char,
                                            row + 1
                                        ))
                                }))
                        })),
                ),
        )
        .child(stats(p).child(stat("LAST INPUT", self.last_input.clone(), p)))
    }

    pub(super) fn type_view(&self, p: Palette, window: &Window, cx: &Context<Self>) -> Div {
        let ts = window.text_system();
        let font = ts.resolve_font(&window.text_style().font());
        let sample_size = px(19.);
        let ascent = f32::from(ts.ascent(font, sample_size));
        let descent = f32::from(ts.descent(font, sample_size));
        let baseline = f32::from(ts.baseline_offset(font, sample_size, px(32.)));
        let switch = control("Mirror sample layout", p)
            .aria_label(if self.rtl {
                "Use LTR layout"
            } else {
                "Use RTL layout"
            })
            .border_color(p.line)
            .bg(p.panel)
            .child(if self.rtl {
                "Use LTR layout"
            } else {
                "Use RTL layout"
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.rtl = !this.rtl;
                cx.notify();
            }));
        let samples = div()
            .id("samples")
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.panel)
            .children(
                [
                    ("English", "File    Insert    Review    View"),
                    ("Indonesia", "Berkas    Sisipkan    Tinjau    Tampilan"),
                    ("العربية", "ملف    إدراج    مراجعة    عرض"),
                    ("עברית", "קובץ    הוספה    סקירה    תצוגה"),
                    ("日本語", "ファイル    挿入    校閲    表示"),
                    ("Mixed", "Ångström   0123   東京   مرحبا   ✓   😀"),
                ]
                .into_iter()
                .map(|(locale, sample)| {
                    div()
                        .id(locale)
                        .role(Role::Label)
                        .aria_value(format!("{locale} {sample}"))
                        .flex()
                        .items_center()
                        .px_4()
                        .min_h(px(54.))
                        .border_b_1()
                        .border_color(p.line)
                        .when(self.rtl, |row| row.flex_row_reverse().text_right())
                        .child(
                            div()
                                .w(px(105.))
                                .text_color(p.muted)
                                .text_size(px(13.))
                                .child(locale),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(sample_size)
                                .line_height(px(32.))
                                .child(sample),
                        )
                }),
            );
        let description =
            "Compare shaping and font fallback at 19 logical pixels. Mirror the sample rows.";
        page(Page::Type, description, switch, p)
            .child(samples)
            .child(
                stats(p)
                    .child(stat("ASCENT", format!("{ascent:.2} px"), p))
                    .child(stat("DESCENT", format!("{descent:.2} px"), p))
                    .child(stat("BASELINE / 32 PX", format!("{baseline:.2} px"), p)),
            )
    }
}
