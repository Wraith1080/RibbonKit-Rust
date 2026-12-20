//! Scripted GPUI input. Timers deliver the next gesture or inspect a settled
//! state, never drive the animation or request a frame.
use super::{Samples, Showcase};
use gpui::{
    App, AsyncWindowContext, Entity, InputEvent, MouseButton, MouseDownEvent, MouseUpEvent,
    ScrollDelta, ScrollEvent, WeakEntity, Window, point, px,
};
use ribbonkit_gpui::{Ribbon, ScrollPosition, ScrollState};
use std::time::{Duration, Instant};

fn press(row: ScrollPosition, forward: bool, w: &mut Window, a: &mut App) {
    let b = row.bounds;
    let x = if forward {
        b.right() - px(9.)
    } else {
        b.left() + px(9.)
    };
    let position = point(x, b.center().y);
    let button = MouseButton::Left;
    w.dispatch_event(
        MouseDownEvent {
            position,
            button,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
        a,
    );
    w.dispatch_event(
        MouseUpEvent {
            position,
            button,
            modifiers: Default::default(),
            click_count: 1,
        }
        .to_platform_input(),
        a,
    );
}

fn pan(row: ScrollPosition, delta: f32, w: &mut Window, a: &mut App) {
    w.dispatch_event(
        ScrollEvent {
            position: row.bounds.center(),
            delta: ScrollDelta::Pixels(point(px(-delta), px(0.))),
            ..Default::default()
        }
        .to_platform_input(),
        a,
    );
}

fn resting(s: ScrollState) -> bool {
    s.strip.offset == s.strip.target && s.body.offset == s.body.target
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Strip,
    Body,
    Retarget,
    Reverse,
    Pan,
    Header,
    Control,
    Reset,
}

const STEPS: [(u64, Step); 8] = [
    (0, Step::Strip),
    (55, Step::Body),
    (55, Step::Retarget),
    (70, Step::Reverse),
    (60, Step::Pan),
    (250, Step::Header),
    (85, Step::Control),
    (85, Step::Reset),
];

#[derive(Default)]
struct Cycle {
    instant: bool,
    reversed: Option<Instant>,
    pan_to: f32,
    settle: Duration,
}

impl Cycle {
    fn issue(
        &mut self,
        step: Step,
        ribbon: &Entity<Ribbon>,
        w: &mut Window,
        a: &mut App,
    ) -> Duration {
        use Step::*;
        let before = ribbon.read(a).scroll_state();
        // The next action after the final reversal is a body pan. Sample the
        // instant path before that pan can overwrite the render timestamp.
        let checkpoint = if self.instant { Pan } else { Header };
        if step == checkpoint {
            let last = ribbon.read(a).diagnostics().unwrap().last_render.unwrap();
            self.settle = last
                .checked_duration_since(self.reversed.unwrap())
                .expect("reversal did not render");
        }
        let start = Instant::now();
        match step {
            Strip => {
                assert_eq!((before.strip.offset, before.body.offset), (0., 0.));
                press(before.strip, true, w, a);
            }
            Body => press(before.body, true, w, a),
            Retarget | Reverse => {
                if !self.instant {
                    assert!(
                        before.strip.offset < before.strip.target
                            && before.body.offset < before.body.target
                    );
                }
                press(before.strip, step == Retarget, w, a);
                press(before.body, step == Retarget, w, a);
                if step == Reverse {
                    self.reversed = Some(start);
                }
            }
            Pan => {
                if !self.instant {
                    assert!(
                        before.strip.offset > before.strip.target
                            && before.body.offset > before.body.target
                    );
                }
                self.pan_to = before.body.offset + 9.;
                pan(before.body, 9., w, a);
            }
            Header => {
                assert!(resting(before));
                assert_eq!(
                    (before.strip.offset, before.body.offset),
                    (72., self.pan_to)
                );
                assert!(Ribbon::focus_tab(ribbon, "tab.help".into(), w, a));
            }
            Control => {
                assert!(resting(before) && before.strip.offset > 144.);
                assert!(Ribbon::focus_placement(
                    ribbon,
                    "editing.select".into(),
                    w,
                    a
                ));
            }
            Reset => {
                assert!(resting(before) && before.body.offset > self.pan_to);
                pan(before.body, -before.body.offset, w, a);
            }
        }
        let duration = start.elapsed();
        let s = ribbon.read(a).scroll_state();
        if self.instant {
            assert!(resting(s));
        }
        match step {
            Strip => assert_eq!((s.strip.target, s.body.target), (72., 0.)),
            Body | Reverse => assert_eq!((s.strip.target, s.body.target), (72., 72.)),
            Retarget => assert_eq!((s.strip.target, s.body.target), (144., 144.)),
            Pan => assert_eq!((s.body.offset, s.body.target), (self.pan_to, self.pan_to)),
            Header | Control | Reset => {}
        }
        duration
    }
}

pub(super) async fn run(
    host: &WeakEntity<Showcase>,
    cx: &mut AsyncWindowContext,
) -> gpui::Result<()> {
    let ribbon = host.update_in(cx, |h, _, _| h.foundation().ribbon())?;
    let snapshot = |cx: &mut AsyncWindowContext| {
        host.update_in(cx, |h, _, a| {
            let d = ribbon.read(a).diagnostics().unwrap();
            (
                h.probe.as_ref().unwrap().renders,
                d.renders,
                d.motion_requests,
            )
        })
    };
    let mut log = Vec::new();
    let mut handler = Samples::default();
    let mut idle = (0, 0, 0);
    for (mode, cycles) in [("animated", 4), ("instant", 2)] {
        let instant = mode == "instant";
        let requests = snapshot(cx)?.2;
        cx.update(|_, a| ribbon.update(a, |r, cx| r.set_reduce_motion(instant, cx)))?;
        for cycle in 1..=cycles {
            host.update_in(cx, |h, _, _| {
                let probe = h.probe.as_mut().unwrap();
                probe.samples.pause();
                probe.sampling = !instant;
            })?;
            let mut sequence = Cycle {
                instant,
                ..Cycle::default()
            };
            for (delay, step) in STEPS {
                if delay > 0 {
                    cx.background_executor()
                        .timer(Duration::from_millis(delay))
                        .await;
                }
                if step == Step::Header {
                    host.update_in(cx, |h, _, _| h.probe.as_mut().unwrap().sampling = false)?;
                }
                cx.update(|w, a| {
                    handler.duration(sequence.issue(step, &ribbon, w, a));
                    if cycle == 1 {
                        let s = ribbon.read(a).scroll_state();
                        log.push(format!(
                            "scroll={mode} action={step:?} displayed={:.2}/{:.2} target={:.2}/{:.2}",
                            s.strip.offset, s.body.offset, s.strip.target, s.body.target
                        ));
                    }
                })?;
            }
            log.push(format!(
                "scroll={mode} cycle={cycle} last_render_after_reverse_ms={:.2}",
                sequence.settle.as_secs_f64() * 1000.
            ));
            cx.background_executor()
                .timer(Duration::from_millis(115))
                .await;
            let before = snapshot(cx)?;
            cx.background_executor()
                .timer(Duration::from_millis(230))
                .await;
            let after = snapshot(cx)?;
            idle.0 += after.0 - before.0;
            idle.1 += after.1 - before.1;
            idle.2 += after.2 - before.2;
        }
        let count = snapshot(cx)?.2 - requests;
        log.push(format!(
            "scroll_mode={mode} cycles={cycles} motion_requests={count} idle_ms=230"
        ));
    }
    for line in log {
        println!("{line}");
    }
    let s = handler.summary().unwrap();
    println!(
        "timing=handler count={} p50_us={:.1} p95_us={:.1} p99_us={:.1} max_us={:.1}",
        s.count,
        s.median_ms * 1000.,
        s.p95_ms * 1000.,
        s.p99_ms * 1000.,
        s.max_ms * 1000.
    );
    host.update_in(cx, |h, _, a| {
        let selected = ribbon.read(a).session().selected_tab().unwrap();
        assert_eq!(selected.as_str(), "tab.home");
        let (clicks, executions) = h.foundation().counts();
        assert_eq!(executions, 0);
        let selections = h.probe.as_ref().unwrap().selections;
        println!(
            "settled_samples=6 root_renders={} ribbon_renders={} motion_requests={} clicks={clicks} selections={selections}",
            idle.0, idle.1, idle.2
        );
    })
}
