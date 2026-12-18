//! Finite, opt-in runs for measuring render callbacks separately from screen presents.
use crate::{
    Showcase,
    motion::{Samples, ping_pong},
};
use gpui::{Context, Window, point, px, size};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Workload {
    Idle,
    Motion,
    Scroll,
    Resize,
}

impl Workload {
    pub fn parse(name: &str) -> Self {
        match name {
            "idle" => Self::Idle,
            "motion" => Self::Motion,
            "scroll" => Self::Scroll,
            "resize" => Self::Resize,
            _ => panic!("Expected --probe=idle, motion, scroll or resize"),
        }
    }
}

pub struct Probe {
    workload: Workload,
    start: Instant,
    renders: usize,
    samples: Samples,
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
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let Ok(original_size) = view.update_in(cx, |this, window, cx| {
                this.probe = Some(Probe {
                    workload,
                    start: Instant::now(),
                    renders: 0,
                    samples: Samples::default(),
                    min_width: f32::MAX,
                    max_width: 0.,
                    max_scroll: (0., 0.),
                });
                println!("probe_start={workload:?}");
                if workload != Workload::Idle {
                    cx.notify();
                }
                window.viewport_size()
            }) else {
                return;
            };
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = view.update_in(cx, |this, window, _| {
                if let Some(probe) = this.probe.take() {
                    println!(
                        "elapsed_s={:.3} renders={}",
                        probe.start.elapsed().as_secs_f64(),
                        probe.renders
                    );
                    if probe.renders > 0 {
                        println!(
                            "width_px={:.1}..{:.1} max_scroll_px={:.1},{:.1}",
                            probe.min_width,
                            probe.max_width,
                            probe.max_scroll.0,
                            probe.max_scroll.1
                        );
                    }
                    if let Some(s) = probe.samples.summary() {
                        println!(
                            "intervals={} p50_ms={:.2} p95_ms={:.2} p99_ms={:.2} max_ms={:.2}",
                            s.count, s.median_ms, s.p95_ms, s.p99_ms, s.max_ms
                        );
                    }
                }
                if workload == Workload::Resize {
                    window.resize(original_size);
                    println!("resize_recovery_start=true");
                }
            });
            // Leave the same process idle so the sampler can observe retained memory.
            if workload == Workload::Resize {
                cx.background_executor().timer(Duration::from_secs(6)).await;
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
        let width = f32::from(window.viewport_size().width);
        probe.min_width = probe.min_width.min(width);
        probe.max_width = probe.max_width.max(width);
        let offset = self.scroll.offset();
        probe.max_scroll.0 = probe.max_scroll.0.max(f32::from(offset.x).abs());
        probe.max_scroll.1 = probe.max_scroll.1.max(f32::from(offset.y).abs());
        probe.renders += 1;
        probe.samples.record(now);
        let t = ping_pong(now.duration_since(probe.start));
        match probe.workload {
            Workload::Idle => return None,
            Workload::Motion => (),
            Workload::Scroll => self.scroll.set_offset(point(px(-480. * t), px(-880. * t))),
            Workload::Resize => {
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
