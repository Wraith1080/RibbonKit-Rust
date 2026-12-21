//! Finite, opt-in runs for measuring render callbacks separately from screen presents.
mod adaptive;
mod ribbon;
mod scroll;
use crate::{
    Showcase,
    motion::{Samples, ping_pong},
};
use gpui::{App, Bounds, Context, FocusHandle, Pixels, Point, Window, point, px, size};
use ribbon::Active;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Workload {
    Idle,
    Foundation,
    Motion,
    Scroll,
    Resize,
    Ribbon,
    RibbonScroll,
    RibbonResize,
    RibbonRetention,
    AdaptiveResize,
    RibbonSurfaces,
    AdaptiveRetention,
}

impl Workload {
    const ALL: [Self; 12] = [
        Self::Idle,
        Self::Foundation,
        Self::Motion,
        Self::Scroll,
        Self::Resize,
        Self::Ribbon,
        Self::RibbonScroll,
        Self::RibbonResize,
        Self::RibbonRetention,
        Self::AdaptiveResize,
        Self::RibbonSurfaces,
        Self::AdaptiveRetention,
    ];

    pub fn parse(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|w| w.name() == name)
            .expect("unknown probe workload")
    }

    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Foundation => "foundation",
            Self::Motion => "motion",
            Self::Scroll => "scroll",
            Self::Resize => "resize",
            Self::Ribbon => "ribbon",
            Self::RibbonScroll => "ribbon-scroll",
            Self::RibbonResize => "ribbon-resize",
            Self::RibbonRetention => "ribbon-retention",
            Self::AdaptiveResize => "adaptive-resize",
            Self::RibbonSurfaces => "ribbon-surfaces",
            Self::AdaptiveRetention => "adaptive-retention",
        }
    }

    pub fn foundation(self) -> bool {
        matches!(self, Self::Foundation | Self::Ribbon | Self::RibbonScroll)
            || self.constrained()
            || self.adaptive()
    }
    pub fn adaptive(self) -> bool {
        matches!(
            self,
            Self::AdaptiveResize | Self::RibbonSurfaces | Self::AdaptiveRetention
        )
    }
    pub fn constrained(self) -> bool {
        matches!(self, Self::RibbonResize | Self::RibbonRetention)
    }
    fn idle(self) -> bool {
        matches!(self, Self::Idle | Self::Foundation)
    }
    fn resize(self) -> bool {
        matches!(self, Self::Resize | Self::RibbonResize)
    }
}

// Sample only at the start and on existing render callbacks. No polling,
// global input hooks or logging of coordinates or keys.
struct IdleSnapshot {
    pointer: Point<Pixels>,
    hovered: bool,
    focus: Option<FocusHandle>,
    active: bool,
    visible: bool,
    bounds: Bounds<Pixels>,
    scale: f32,
}

impl IdleSnapshot {
    fn read(window: &Window, cx: &App) -> Self {
        Self {
            pointer: window.mouse_position(),
            hovered: window.is_window_hovered(),
            focus: window.focused(cx),
            active: window.is_window_active(),
            visible: window.is_visible(),
            bounds: window.bounds(),
            scale: window.scale_factor(),
        }
    }

    fn trace(&mut self, elapsed: Duration, window: &Window, cx: &App) {
        let next = Self::read(window, cx);
        println!(
            "idle_render_ms={} pointer_changed={} hover_changed={} focus_changed={} activation_changed={} visibility_changed={} bounds_changed={} scale_changed={}",
            elapsed.as_millis(),
            self.pointer != next.pointer,
            self.hovered != next.hovered,
            self.focus != next.focus,
            self.active != next.active,
            self.visible != next.visible,
            self.bounds != next.bounds,
            self.scale != next.scale
        );
        *self = next;
    }
}

pub struct Probe {
    pub(crate) child_width: Option<f32>,
    sweep: Option<adaptive::Sweep>,
    pub(crate) notifications: usize,
    pub(crate) selections: usize,
    active: Option<Active>,
    clipped: usize,
    fits: usize,
    ribbon: Option<ribbonkit_gpui::RibbonDiagnostics>,
    previous: Option<IdleSnapshot>,
    workload: Workload,
    start: Instant,
    renders: usize,
    samples: Samples,
    sampling: bool,
    min_width: f32,
    max_width: f32,
    max_scroll: (f32, f32),
}

impl Showcase {
    pub fn schedule_probe(
        &mut self,
        workload: Workload,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |view, cx| {
            let retention = matches!(
                workload,
                Workload::RibbonRetention | Workload::AdaptiveRetention
            );
            let phases = if workload == Workload::RibbonRetention {
                &[Workload::Ribbon, Workload::RibbonResize][..]
            } else {
                std::slice::from_ref(&workload)
            };
            let mut baseline = None;
            for cycle in 1..=if retention { 5 } else { 1 } {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                for &mode in phases {
                    let Ok(original_size) = view.update_in(cx, |this, window, cx| {
                        if mode == Workload::Ribbon {
                            Active::schedule(cx.entity(), window);
                        }
                        this.probe = Some(Probe {
                            child_width: None,
                            sweep: None,
                            active: (mode == Workload::Ribbon).then(|| Active::new(this)),
                            notifications: 0,
                            selections: 0,
                            clipped: 0,
                            fits: 0,
                            ribbon: this.ribbon_diagnostics(cx),
                            previous: (mode.idle()
                                && std::env::var_os("RIBBONKIT_TRACE_IDLE").is_some())
                            .then(|| IdleSnapshot::read(window, cx)),
                            workload: mode,
                            start: Instant::now(),
                            renders: 0,
                            samples: Samples::default(),
                            sampling: mode != Workload::RibbonScroll && !mode.adaptive(),
                            min_width: f32::MAX,
                            max_width: 0.,
                            max_scroll: (0., 0.),
                        });
                        if cycle == 1 && mode == phases[0] {
                            println!("probe_start={}", workload.name());
                        }
                        if retention {
                            println!("cycle={cycle} phase={}", mode.name());
                        }
                        if !mode.idle()
                            && !mode.adaptive()
                            && !matches!(mode, Workload::Ribbon | Workload::RibbonScroll)
                        {
                            cx.notify();
                        }
                        window.viewport_size()
                    }) else {
                        return;
                    };
                    if mode.adaptive() {
                        if adaptive::run(&view, cx, mode, &mut baseline).await.is_err() {
                            return;
                        }
                    } else if mode == Workload::RibbonScroll {
                        if scroll::run(&view, cx).await.is_err() {
                            return;
                        }
                    } else {
                        cx.background_executor().timer(Duration::from_secs(6)).await;
                    }
                    if view
                        .update_in(cx, |this, window, cx| {
                            let probe = this.probe.take().unwrap();
                            probe.report(this, cx);
                            if retention && mode == Workload::Ribbon {
                                ribbon::restore(this, window, cx);
                            }
                            if mode.resize() {
                                window.resize(original_size);
                                println!("resize_recovery_start=true");
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                    if mode.resize() {
                        cx.background_executor().timer(Duration::from_secs(6)).await;
                        if mode == Workload::RibbonResize {
                            let _ = view.update_in(cx, |this, window, cx| {
                                let d = this.ribbon_diagnostics(cx).unwrap();
                                let width = f32::from(window.viewport_size().width);
                                println!(
                                    "restored_width={width:.1} clipped={} entries={} handles={}",
                                    d.body_clipped, d.entries, d.handles
                                );
                                assert!(
                                    (width - f32::from(original_size.width)).abs() < 2.
                                        && !d.body_clipped
                                );
                            });
                        }
                    }
                }
            }
            let _ = view.update_in(cx, |_, window, _| window.remove_window());
        })
        .detach();
    }

    pub fn tick_probe(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<f32> {
        let probe = self.probe.as_mut()?;
        if probe.workload == Workload::RibbonResize {
            // The previous prepaint knows the actual body viewport and content extent.
            let stats = self
                .foundation
                .as_ref()
                .unwrap()
                .ribbon()
                .read(cx)
                .diagnostics()
                .unwrap();
            if stats.body_clipped {
                probe.clipped += 1;
            } else {
                probe.fits += 1;
            }
        }
        let width = f32::from(window.viewport_size().width);
        probe.min_width = probe.min_width.min(width);
        probe.max_width = probe.max_width.max(width);
        let offset = self.scroll.offset();
        probe.max_scroll.0 = probe.max_scroll.0.max(f32::from(offset.x).abs());
        probe.max_scroll.1 = probe.max_scroll.1.max(f32::from(offset.y).abs());
        probe.renders += 1;
        if probe.sampling {
            probe.samples.record(now);
        }
        let elapsed = now.duration_since(probe.start);
        if let Some(previous) = &mut probe.previous {
            previous.trace(elapsed, window, cx);
        }
        let t = ping_pong(elapsed);
        match probe.workload {
            Workload::AdaptiveResize | Workload::AdaptiveRetention | Workload::RibbonSurfaces => {
                if let Some(sweep) = &mut probe.sweep {
                    probe.child_width = sweep.next(
                        &self
                            .foundation
                            .as_ref()
                            .unwrap()
                            .ribbon()
                            .read(cx)
                            .inline_fit()
                            .unwrap(),
                    );
                    if probe.child_width.is_some() {
                        window.request_animation_frame();
                    } else {
                        probe.sweep = None;
                        probe.sampling = false;
                    }
                }
                return None;
            }
            Workload::Idle | Workload::Foundation | Workload::Ribbon | Workload::RibbonScroll => {
                return None;
            }
            Workload::RibbonRetention => unreachable!(),
            Workload::Motion => (),
            Workload::Scroll => self.scroll.set_offset(point(px(-480. * t), px(-880. * t))),
            Workload::Resize | Workload::RibbonResize => {
                // Resize outside the render pass to avoid re-entering layout.
                cx.on_next_frame(window, move |this, window, _| {
                    if this.probe.is_some() {
                        window.resize(size(px(820. + 180. * t), px(560. + 90. * t)));
                    }
                });
            }
        }
        window.request_animation_frame();
        Some(t)
    }
}

impl Probe {
    fn report(self, host: &Showcase, cx: &App) {
        let elapsed = self.start.elapsed().as_secs_f64();
        if let (Some(start), Some(end)) = (self.ribbon, host.ribbon_diagnostics(cx)) {
            println!(
                "ribbon_renders={} projections={} intrinsic_requests={} intrinsic_misses={} arrangements={} entries={} handles={} notifications={}",
                end.renders - start.renders,
                end.projections - start.projections,
                end.requests - start.requests,
                end.misses - start.misses,
                end.arrangements - start.arrangements,
                end.entries,
                end.handles,
                self.notifications
            );
        }
        println!("elapsed_s={elapsed:.3} renders={}", self.renders);
        if self.renders > 0 {
            println!(
                "width_px={:.1}..{:.1} max_scroll_px={:.1},{:.1}",
                self.min_width, self.max_width, self.max_scroll.0, self.max_scroll.1
            );
        }
        if let Some(s) = self.samples.summary() {
            println!(
                "intervals={} p50_ms={:.2} p95_ms={:.2} p99_ms={:.2} max_ms={:.2}",
                s.count, s.median_ms, s.p95_ms, s.p99_ms, s.max_ms
            );
            for (i, ms) in self.samples.long_intervals() {
                println!("long_interval={i} ms={ms:.2}");
            }
        }
        if let Some(active) = self.active {
            active.finish(host, self.selections, cx);
        }
        if self.workload == Workload::RibbonResize {
            println!(
                "clipped_samples={} fitting_samples={}",
                self.clipped, self.fits
            );
            assert!(
                self.clipped > 0 && self.fits > 0 && self.min_width < 830. && self.max_width > 990.
            );
        }
    }
}

#[test]
fn workload_arguments_round_trip_on_the_wire() {
    for mode in Workload::ALL {
        assert_eq!(Workload::parse(mode.name()), mode);
    }
    assert_eq!(Workload::RibbonResize.name(), "ribbon-resize");
    assert!(Workload::RibbonResize.resize());
    assert!(Workload::RibbonScroll.foundation());
    assert!(!Workload::RibbonScroll.resize());
    assert!(!Workload::Resize.foundation());
    for mode in [
        Workload::AdaptiveResize,
        Workload::RibbonSurfaces,
        Workload::AdaptiveRetention,
    ] {
        assert!(mode.foundation() && mode.adaptive() && !mode.resize());
    }
}
