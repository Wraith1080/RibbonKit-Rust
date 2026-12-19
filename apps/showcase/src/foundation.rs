//! Diagnostic host for the core and Office 2024 contracts. The controls here are
//! sample buttons. Adaptive group layout and reusable presenters come later.
mod accessible;
mod demo;
mod languages;
mod preview;
use crate::{Page, Palette, Showcase, eyebrow};
use accessible::Control;
use demo::{Demo, Setting};
use gpui::{
    App, Context, Div, FocusHandle, FontWeight, Rgba, Role, SharedString, Stateful, Toggled,
    Window, div, prelude::*, px, rgb, svg, transparent_black,
};
use languages::Language;
pub(crate) use preview::Assets;
use ribbonkit_core::{Group, Input, PlacementId, PlacementRef, Tab, Target};
use ribbonkit_themes::{ButtonState, ControlSize, Rgb};

const BOLD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill-rule="evenodd" d="M5 3h8a5 5 0 0 1 3 9 5 5 0 0 1-2 9H5zM9 6v4.5h3.5a2.25 2.25 0 0 0 0-4.5zM9 13.5V18h4a2.25 2.25 0 0 0 0-4.5z"/></svg>"#;
const PASTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.6" stroke-linejoin="round" fill="none"><path d="M7 5H4v16h16V5h-3M9 2h6v5H9zM8 12h8m-8 4h6"/></svg>"#;
const LAUNCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" stroke="black" stroke-width="1.4" fill="none"><path d="M2 10V2h8M5 5l7 7m-5 0h5V7"/></svg>"#;

fn color(Rgb(r, g, b): Rgb) -> Rgba {
    rgb(u32::from_be_bytes([0, r, g, b]))
}

fn toggle(value: bool) -> Toggled {
    if value { Toggled::True } else { Toggled::False }
}

pub(super) struct Foundation {
    demo: Demo,
    mounted: Option<gpui::Entity<ribbonkit_gpui::Ribbon>>,
    language: Language,
    focus: Vec<(Target, FocusHandle)>,
}

impl Foundation {
    pub fn new(cx: &App) -> Self {
        let demo = Demo::default();
        let mut focus = Vec::new();
        let mut retain = |target| focus.push((target, cx.focus_handle().tab_stop(true)));
        for tab in demo.session.definition().tabs() {
            retain(Target::Tab(tab.id.clone()));
            for group in &tab.groups {
                for item in &group.items {
                    retain(Target::Placement(item.id.clone()));
                }
                if let Some(launcher) = &group.launcher {
                    retain(Target::Placement(launcher.id.clone()));
                }
            }
        }
        Self {
            demo,
            focus,
            mounted: None,
            language: Language::English,
        }
    }

    fn handle(&self, key: &Target) -> &FocusHandle {
        &self
            .focus
            .iter()
            .find(|(target, _)| target == key)
            .expect("fixture focus handle")
            .1
    }

    fn recover(&self, fallback: &FocusHandle, window: &mut Window, cx: &mut App) {
        let Some(index) = self.focus.iter().position(|(_, h)| h.is_focused(window)) else {
            return;
        };
        if self.demo.eligible(&self.focus[index].0) {
            return;
        }
        let neighbor = self.focus[index + 1..]
            .iter()
            .chain(self.focus[..index].iter().rev())
            .find(|(target, _)| self.demo.eligible(target));
        window.focus(neighbor.map_or(fallback, |(_, h)| h), cx);
    }

    pub fn set_dark(&mut self, dark: bool, window: &mut Window, cx: &mut App) {
        self.demo.set_dark(dark);
        if let Some(ribbon) = &self.mounted {
            ribbon.update(cx, |r, cx| r.set_theme(self.demo.theme.clone(), window, cx));
        }
    }

    #[cfg(feature = "visual-tests")]
    pub fn capture(&mut self, dark: bool) {
        self.demo = Demo::default();
        self.demo.set_dark(dark);
        if dark {
            for setting in [
                Setting::Direction,
                Setting::Touch,
                Setting::Language,
                Setting::Check,
            ] {
                self.demo.toggle(setting);
            }
        }
    }

    fn row(&self) -> Div {
        div()
            .flex()
            .items_center()
            .when(self.demo.rtl, |r| r.flex_row_reverse())
    }

    fn action(&self, input: Input, label: &str, cx: &Context<Showcase>) -> Stateful<Div> {
        let (target, id) = match &input {
            Input::Activate(id) => (Target::Placement(id.clone()), id.as_str()),
            Input::SelectTab(id) => (Target::Tab(id.clone()), id.as_str()),
        };
        let key = SharedString::from(format!("foundation.{id}"));
        let theme = &self.demo.theme;
        let colors = theme.colors();
        let enabled = self.demo.eligible(&target);
        let base = div()
            .id(key.clone())
            .accessibility_id(key)
            .role(Role::Button)
            .aria_label(label.to_owned())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(color(colors.primary_text))
            .rounded(px(theme.metrics().control_radius))
            .border_1()
            .border_color(transparent_black())
            .opacity(theme.control_opacity(enabled));
        if !enabled {
            return base;
        }
        let hover = color(colors.hover);
        let press = color(colors.pressed);
        let focus = color(colors.primary_text);
        base.track_focus(self.handle(&target))
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(press))
            .focus_visible(move |s| s.border_color(focus))
            .on_click(cx.listener(move |this, _, w, cx| {
                if this.page == Page::Foundation && this.foundation.demo.input(input.clone()) {
                    this.foundation_changed(w, cx);
                }
            }))
    }

    fn tab(&self, tab: &Tab, cx: &Context<Showcase>) -> impl IntoElement {
        let active = self.demo.session.selected_tab() == Some(&tab.id);
        let colors = self.demo.theme.colors();
        let m = self.demo.theme.metrics();
        let p = m.tab_padding;
        let label = &tab.label.fallback;
        let button = self
            .action(Input::SelectTab(tab.id.clone()), label, cx)
            .role(Role::Tab)
            .aria_selected(active)
            .relative()
            .min_w(px(m.minimum_target()))
            .min_h(px(m.minimum_target()))
            .pl(px(p.start - 1.))
            .pr(px(p.end - 1.))
            .pt(px(p.top - 1.))
            .pb(px(p.bottom - 1.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .child(label.clone())
            .when(active, |tab| {
                tab.text_color(color(colors.selected_tab_text)).child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(9.))
                        .right(px(9.))
                        .h(px(3.))
                        .rounded(px(2.))
                        .bg(color(colors.selected_tab_underline)),
                )
            });
        Control {
            button,
            enabled: self.demo.eligible(&Target::Tab(tab.id.clone())),
        }
    }

    fn item(&self, id: &PlacementId, cx: &Context<Showcase>) -> Option<Control> {
        let session = &self.demo.session;
        let state = session.placement_state(id).ok()?;
        if !state.visible {
            return None;
        }
        let route = session.definition().resolve(id)?;
        let colors = self.demo.theme.colors();
        let m = self.demo.theme.metrics();
        let input = Input::Activate(id.clone());
        let item = match route.placement {
            PlacementRef::Launcher(launcher) => {
                return Some(Control {
                    enabled: state.enabled,
                    button: self
                        .action(input, launcher.label.accessible_text(None), cx)
                        .w(px(m.launcher.width))
                        .h(px(m.launcher.height))
                        .child(
                            svg()
                                .data(LAUNCH)
                                .size(px(12.))
                                .text_color(color(colors.secondary_text)),
                        ),
                });
            }
            PlacementRef::Item(item) => item,
        };
        let label = &route.command?.label;
        let localized = self.demo.localized(label);
        let large = item.size == ControlSize::Large;
        let ink = color(colors.primary_text);
        let icon = match item.icon_for(item.size) {
            Some("bold.svg" | "compact-bold.svg") => BOLD,
            _ => PASTE,
        };
        let fill = colors
            .button_layers(ButtonState {
                checked: state.checked.unwrap_or(false),
                ..Default::default()
            })
            .fill();
        Some(Control {
            enabled: state.enabled,
            button: self
                .action(input, label.accessible_text(localized), cx)
                .when_some(state.checked, |b, v| b.aria_toggled(toggle(v)))
                .when_some(fill, |b, c| b.bg(color(c)))
                .when(large, |b| b.flex_col())
                .when(!large && self.demo.rtl, |b| b.flex_row_reverse())
                .h(px(if large {
                    m.groups_row_height(0.) - 30.
                } else {
                    m.minimum_target().max(34.)
                }))
                .min_w(px(if large { 72. } else { m.minimum_target() }))
                .mx(px(m.chrome_margin))
                .gap(px(4.))
                .px(px(10.))
                .child(
                    svg()
                        .data(icon)
                        .size(px(m.icon_size(item.size)))
                        .text_color(ink),
                )
                .child(localized.unwrap_or(&label.fallback).to_owned()),
        })
    }

    fn group(&self, group: &Group, cx: &Context<Showcase>) -> Div {
        let m = self.demo.theme.metrics();
        let launcher = group.launcher.as_ref().and_then(|l| self.item(&l.id, cx));
        // Preserve the M1 diagnostic's original target-only spacer.
        let spacer = if launcher.is_some() {
            m.launcher.width
        } else {
            0.
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .child(
                self.row().flex_1().gap_2().justify_center().children(
                    group
                        .items
                        .iter()
                        .filter_map(|item| self.item(&item.id, cx)),
                ),
            )
            .child(
                self.row()
                    .h(px(21.))
                    .px(px(5.))
                    .child(div().w(px(spacer)))
                    .child(
                        div()
                            .flex_1()
                            .text_center()
                            .text_size(px(11.))
                            .text_color(color(self.demo.theme.colors().secondary_text))
                            .child(group.label.fallback.clone()),
                    )
                    .children(launcher),
            )
    }

    fn preview(&self, cx: &Context<Showcase>) -> Div {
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
        if let Some(ribbon) = &self.mounted {
            return frame
                .when(self.demo.narrow, |f| f.w(px(224.)).self_center())
                .child(ribbon.clone());
        }
        let s = &self.demo.session;
        let selected = s
            .selected_tab()
            .and_then(|id| s.definition().tab(id))
            .unwrap();
        let tabs = s
            .definition()
            .tabs()
            .iter()
            .filter(|t| s.state(&Target::Tab(t.id.clone())).unwrap().visible);
        let mut body = self
            .row()
            .justify_center()
            .h(px(m.groups_row_height(0.) + 2. * m.body_border))
            .border(px(m.body_border))
            .border_color(color(c.body_border))
            .rounded(px(m.body_radius))
            .bg(color(c.body))
            .text_color(color(c.secondary_text));
        for (i, group) in selected.groups.iter().enumerate() {
            if i > 0 {
                body = body.child(
                    div()
                        .w(px(1.))
                        .h(px(m.groups_row_height(0.) - 28.))
                        .bg(color(c.group_separator)),
                );
            }
            body = body.child(self.group(group, cx));
        }
        if selected.groups.is_empty() {
            let hint = if self.demo.selected(Setting::TabVisibility) {
                "Choose Show Home, then select Home to return."
            } else {
                "Select Home to try the commands."
            };
            body = body.child(div().text_size(px(13.)).child(hint));
        }
        frame
            .child(
                self.row()
                    .px_2()
                    .bg(color(c.tab_strip))
                    .children(tabs.map(|t| self.tab(t, cx))),
            )
            .child(div().px(px(7.)).pb(px(7.)).child(body))
    }
}

impl Showcase {
    #[cfg(feature = "visual-tests")]
    pub(super) fn check_foundation_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let primary = Target::Placement("bold.primary".into());
        let launcher = Target::Placement("font.launcher".into());
        let view = Target::Tab("tab.view".into());
        window.focus(self.foundation.handle(&primary), cx);
        for (setting, expected) in [
            (Setting::Language, primary),
            (Setting::Disable, launcher),
            (Setting::TabVisibility, view),
        ] {
            self.foundation.demo.toggle(setting);
            self.foundation_changed(window, cx);
            assert!(
                self.foundation.handle(&expected).is_focused(window),
                "focus after {setting:?}"
            );
        }
        window.focus(&self.root, cx);
    }

    fn foundation_changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.foundation
            .recover(&self.navigation[Page::Foundation as usize], window, cx);
        cx.notify();
    }

    fn option(&self, option: Setting, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let demo = &self.foundation.demo;
        let session = self.foundation.session(cx);
        let preview_language =
            self.foundation.mounted.is_some() && matches!(option, Setting::Language);
        let on = !preview_language && demo.selected_for(option, session);
        let (key, label) = match option {
            Setting::Narrow => ("narrow", "Narrow".into()),
            Setting::Language if preview_language => {
                ("language", self.foundation.language.button().to_owned())
            }
            Setting::Language => ("language", "Bold / Tebal".to_owned()),
            Setting::LockHome => ("lock-home", "Lock Home".into()),
            Setting::LockClipboard => ("lock-clipboard", "Lock Clipboard".into()),
            Setting::Direction => ("direction", "RTL".into()),
            Setting::Touch => ("density", "Touch".into()),
            Setting::Accent => ("accent", "Teal accent".into()),
            Setting::Title => ("title", "Color title".into()),
            Setting::Disable => ("disable", "Disable Bold".into()),
            Setting::Check => ("check", "Check Bold".into()),
            Setting::TabVisibility => ("visibility", demo.tab_action(session)),
        };
        let id = SharedString::from(format!("foundation.{key}"));
        div()
            .id(id.clone())
            .accessibility_id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .when(
                !preview_language && !matches!(option, Setting::TabVisibility),
                |b| b.aria_toggled(toggle(on)),
            )
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .h(px(31.))
            .px(px(11.))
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
                if this.page == Page::Foundation && this.foundation.toggle(option, w, cx) {
                    this.foundation_changed(w, cx);
                }
            }))
    }

    pub(super) fn foundation_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        use Setting::*;
        let preview = self.foundation.mounted.is_some();
        let heading = if preview {
            "Ribbon preview"
        } else {
            "Ribbon foundations"
        };
        let demo = &self.foundation.demo;
        let c = demo.theme.colors();
        let m = demo.theme.metrics();
        let last = demo.log.last.as_deref().unwrap_or("None");
        let checked = demo.bold(self.foundation.session(cx)).checked == Some(true);
        let summary = match demo.log.executions {
            1 => "1 execution".to_owned(),
            n => format!("{n} executions"),
        };
        let mut result = format!("{summary}, last activation {last}, checked {checked}");
        if preview {
            result.push_str(&format!(", clicks {}", demo.log.clicks));
        }
        let row_label = if preview && m.minimum_target() > 0. {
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
        let row = |title, options: [Setting; 3]| {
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
            .gap(px(if preview { 6. } else { 12. }))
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
                            .when(preview, |buttons| {
                                buttons.child(self.option(LockHome, p, cx))
                            })
                            .child(self.option(Language, p, cx))
                            .child(self.option(Direction, p, cx)),
                    ),
            )
            .child(self.foundation.preview(cx))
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
                    .child(
                        row("HOST", [Disable, Check, TabVisibility])
                            .when(preview, |r| r.child(self.option(Narrow, p, cx))),
                    )
                    .child(
                        row("OFFICE 2024", [Accent, Title, Touch])
                            .when(preview, |r| r.child(self.option(LockClipboard, p, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(11.))
                    .child(swatch("Marker", c.selected_tab_underline))
                    .child(swatch("Check", c.checked))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(dimensions),
                    ),
            )
    }
}
