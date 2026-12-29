#![forbid(unsafe_code)]

#[cfg(feature = "visual-tests")]
mod capture;
#[path = "../../../fixtures/editor.rs"]
mod editor;
mod foundation;
mod motion;
mod palette;
mod popup_proof;
mod probe;
mod views;
mod window;

use gpui::{
    App, Bounds, Div, FocusHandle, FontWeight, KeyBinding, QuitMode, Role, ScrollHandle, Stateful,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, actions, div,
    prelude::*, px, rgb, size, svg,
};
use motion::Motion;
use palette::Palette;
use probe::{Probe, Workload};
use std::time::Instant;

const LOGO: &[u8] = include_bytes!("../../../assets/icons/ribbon.svg");
const BUILD: &str = if cfg!(debug_assertions) {
    "Debug"
} else {
    "Release"
};
const TITLE: &str = "RibbonKit · GPUI Showcase";
const SIDEBAR: f32 = 190.;

actions!(
    showcase,
    [
        Next,
        Previous,
        Dismiss,
        Replay,
        Theme,
        ShowMotion,
        ShowScroll,
        ShowType,
        ShowWindow,
        ShowFoundation
    ]
);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Motion,
    Scroll,
    Type,
    Window,
    Foundation,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Motion,
        Self::Scroll,
        Self::Type,
        Self::Window,
        Self::Foundation,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Motion => "Motion & layers",
            Self::Scroll => "Scrolling",
            Self::Type => "Typography",
            Self::Window => "Window & effects",
            Self::Foundation => "Foundations",
        }
    }
}

struct Showcase {
    root: FocusHandle,
    navigation: Vec<FocusHandle>,
    trigger: FocusHandle,
    choices: Vec<FocusHandle>,
    page: Page,
    dark: bool,
    rtl: bool,
    custom_chrome: bool,
    popup: bool,
    backdrop: WindowBackgroundAppearance,
    motion: Motion,
    foundation: Option<foundation::Foundation>,
    proof: Option<popup_proof::ProofScene>,
    scroll: ScrollHandle,
    last_input: String,
    adapter: String,
    probe: Option<Probe>,
    workload: Option<Workload>,
    // A fixed logical viewport for the optional DPI captures.
    preview: Option<gpui::Size<gpui::Pixels>>,
}

impl Showcase {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        started: Instant,
        custom_chrome: bool,
        workload: Option<Workload>,
    ) -> Self {
        let root = cx.focus_handle();
        window.focus(&root, cx);
        let gpu = window.gpu_specs();
        let adapter = gpu
            .as_ref()
            .map(|g| g.device_name.clone())
            .unwrap_or_else(|| "Unknown adapter".into());
        // Stable fields for the measurement script. The filename alone cannot identify the GPU.
        if let Some(gpu) = gpu {
            println!("gpu_device={}", gpu.device_name);
            println!("gpu_software={}", gpu.is_software_emulated);
            println!("gpu_driver={} {}", gpu.driver_name, gpu.driver_info);
        }
        println!("scale={}", window.scale_factor());
        window.on_next_frame(move |_, _| {
            println!(
                "first_callback_ms={:.2}",
                started.elapsed().as_secs_f64() * 1000.
            )
        });
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.popup {
                this.close_popup(window, cx);
            }
        })
        .detach();
        let mut app = Self {
            root,
            navigation: Page::ALL
                .iter()
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
            trigger: cx.focus_handle().tab_stop(true),
            choices: window::BACKDROPS
                .iter()
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
            page: match workload {
                Some(Workload::Scroll) => Page::Scroll,
                Some(w) if w.foundation() => Page::Foundation,
                _ => Page::Motion,
            },
            dark: false,
            rtl: false,
            custom_chrome,
            popup: false,
            backdrop: WindowBackgroundAppearance::Opaque,
            motion: Motion::default(),
            foundation: None,
            proof: None,
            scroll: ScrollHandle::new(),
            last_input: "Waiting for wheel or touchpad input".into(),
            adapter,
            probe: None,
            workload,
            preview: None,
        };
        if app.page == Page::Foundation {
            app.mount_foundation(window, cx);
        }
        if let Some(workload) = workload {
            app.schedule_probe(workload, window, cx);
        }
        app
    }

    fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.page != page;
        if changed {
            if page == Page::Foundation {
                self.mount_foundation(window, cx);
            } else if self.page == Page::Foundation {
                self.foundation().suspend(true, window, cx);
            }
        }
        let popup = std::mem::take(&mut self.popup);
        self.page = page;
        if changed || popup || !self.root.contains_focused(window, cx) {
            window.focus(&self.navigation[page as usize], cx);
        }
        cx.notify();
    }

    fn replay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Page::Motion, window, cx);
        self.motion.play(Instant::now());
    }

    fn theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dark = !self.dark;
        if let Some(foundation) = &mut self.foundation {
            foundation.set_dark(self.dark, window, cx);
        }
        cx.notify();
    }

    fn sidebar(&self, p: Palette, window: &Window, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SIDEBAR))
            .h_full()
            .px_3()
            .py_6()
            .gap_1()
            .bg(p.panel)
            .border_r_1()
            .border_color(p.line)
            .child(eyebrow("EXPERIMENTS", p).ml_3().mb_2())
            .children(Page::ALL.into_iter().enumerate().map(|(i, page)| {
                let selected = self.page == page;
                control(page.name(), p)
                    .role(Role::Tab)
                    .track_focus(&self.navigation[i])
                    .aria_selected(selected)
                    .h(px(40.))
                    .justify_start()
                    .gap_2()
                    .when(selected, |b| b.bg(p.tint).text_color(p.accent))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if selected { p.accent } else { p.muted })
                            .child(format!("0{}", i + 1)),
                    )
                    .child(page.name())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.navigate(page, window, cx)),
                    )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .mx_3()
                    .py_4()
                    .border_t_1()
                    .border_color(p.line)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .id("environment")
                    .role(Role::Label)
                    .aria_value(format!(
                        "{} {} at {:.0}% scale",
                        self.adapter,
                        BUILD,
                        window.scale_factor() * 100.
                    ))
                    .child(eyebrow("ENVIRONMENT", p))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.adapter.clone()),
                    )
                    .child(div().text_color(p.muted).text_size(px(12.)).child(format!(
                        "{}   /   {:.0}% scale",
                        BUILD,
                        window.scale_factor() * 100.
                    ))),
            )
            .child(
                control("Switch color mode", p)
                    .aria_label(if self.dark { "Light mode" } else { "Dark mode" })
                    .border_color(p.line)
                    .child(if self.dark { "Light mode" } else { "Dark mode" })
                    .on_click(cx.listener(|this, _, w, cx| this.theme(w, cx))),
            )
    }
}

fn button(name: &'static str) -> Stateful<Div> {
    div()
        .id(name)
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(name)
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .rounded(px(7.))
        .px_3()
        .h(px(35.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
}

fn control(name: &'static str, p: Palette) -> Stateful<Div> {
    button(name)
        .hover(move |s| s.bg(p.hover))
        .focus_visible(move |s| s.border_color(p.accent))
}

fn primary(name: &'static str, p: Palette) -> Stateful<Div> {
    button(name)
        .bg(p.button)
        .text_color(rgb(0xffffff))
        .hover(|s| s.bg(rgb(0x104aa8)))
        .focus_visible(|s| s.border_color(rgb(0xffbf47)).border_2())
}

fn eyebrow(label: &'static str, p: Palette) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(label)
}

fn logo(w: f32, color: gpui::Rgba) -> impl IntoElement {
    svg().data(LOGO).size(px(w)).text_color(color)
}

impl Render for Showcase {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(proof) = &self.proof {
            return proof.view(self, cx);
        }
        let p = Palette::new(self.dark);
        let now = Instant::now();
        let progress = self
            .tick_probe(now, window, cx)
            .unwrap_or_else(|| self.motion.sample(now));
        if self.page == Page::Motion && self.motion.running() {
            window.request_animation_frame();
        }
        let content = match self.page {
            Page::Motion => self.motion_view(p, progress, window, cx),
            Page::Scroll => self.scroll_view(p, cx),
            Page::Type => self.type_view(p, window, cx),
            Page::Window => self.window_view(p, cx),
            Page::Foundation => self.foundation_view(p, cx),
        };
        // Leave the test area translucent only on the backdrop page.
        let backdrop =
            self.page == Page::Window && self.backdrop != WindowBackgroundAppearance::Opaque;
        div()
            .id("root")
            .role(Role::Application)
            .aria_label(TITLE)
            .track_focus(&self.root)
            .on_action(cx.listener(|this, _: &Next, window, cx| this.tab(false, window, cx)))
            .on_action(cx.listener(|this, _: &Previous, window, cx| this.tab(true, window, cx)))
            .when(self.popup, |root| root.key_context("ShowcasePopup"))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close_popup(window, cx)))
            .on_action(cx.listener(|this, _: &Replay, window, cx| this.replay(window, cx)))
            .on_action(cx.listener(|this, _: &Theme, w, cx| this.theme(w, cx)))
            .on_action(
                cx.listener(|this, _: &ShowMotion, w, cx| this.navigate(Page::Motion, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowScroll, w, cx| this.navigate(Page::Scroll, w, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowType, w, cx| this.navigate(Page::Type, w, cx)))
            .on_action(
                cx.listener(|this, _: &ShowWindow, w, cx| this.navigate(Page::Window, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowFoundation, w, cx| {
                    this.navigate(Page::Foundation, w, cx)
                }),
            )
            .size_full()
            .when_some(self.preview, |root, size| root.w(size.width).h(size.height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_size(px(14.))
            .text_color(p.text)
            .bg(p.base.alpha(if backdrop { 0.32 } else { 1. }))
            .when(self.custom_chrome, |root| {
                root.child(self.titlebar(p, window))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(p, window, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(if self.page == Page::Foundation {
                                18.
                            } else {
                                26.
                            }))
                            .child(content),
                    ),
            )
    }
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
        KeyBinding::new("escape", Dismiss, Some("ShowcasePopup")),
        KeyBinding::new("ctrl-r", Replay, None),
        KeyBinding::new("ctrl-d", Theme, None),
        KeyBinding::new("ctrl-1", ShowMotion, None),
        KeyBinding::new("ctrl-2", ShowScroll, None),
        KeyBinding::new("ctrl-3", ShowType, None),
        KeyBinding::new("ctrl-4", ShowWindow, None),
        KeyBinding::new("ctrl-5", ShowFoundation, None),
    ]);
}

fn main() {
    #[cfg(feature = "visual-tests")]
    match std::env::args().nth(1).as_deref() {
        Some("--capture") => return capture::run(capture::Set::Default),
        Some("--capture-foundation") => return capture::run(capture::Set::Foundation),
        Some("--capture-options") => return capture::run(capture::Set::Options),
        Some("--capture-split") => return capture::run(capture::Set::Split),
        Some("--capture-branches") => return capture::run(capture::Set::Branches),
        Some("--capture-menu") => return capture::run(capture::Set::Menu),
        Some("--capture-popup") => return capture::run(capture::Set::Popup),
        _ => {}
    }
    let started = Instant::now();
    let mut custom_chrome = cfg!(target_os = "windows");
    let mut workload = None;
    let mut proof = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--popup-proof" => {
                proof = true;
                custom_chrome = false;
            }
            "--native" => custom_chrome = false,
            _ if arg.starts_with("--probe=") => workload = Some(Workload::parse(&arg[8..])),
            _ => {
                panic!(
                    "Use --native, --popup-proof or --probe=<workload>. See README.md for the measurement workloads."
                )
            }
        }
    }
    let app = gpui_platform::application().with_assets(foundation::Assets);
    app.with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1000.), px(650.)), cx);
            cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some(TITLE.into()),
                        appears_transparent: custom_chrome,
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(765.), px(540.))),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let mut demo = Showcase::new(window, cx, started, custom_chrome, workload);
                        if proof {
                            demo.proof = Some(popup_proof::ProofScene::new(window, cx));
                        }
                        demo
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
