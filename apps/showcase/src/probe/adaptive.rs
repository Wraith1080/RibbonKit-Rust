//! Adaptive probes run the same mounted editor as Foundations. Read each
//! arranged width on the next render, after the preceding prepaint has run.
use super::{Samples, Showcase, Workload};
use gpui::{AsyncWindowContext, Entity, WeakEntity};
use ribbonkit_core::{GroupTier, Target};
use ribbonkit_gpui::{Ribbon, RibbonFit};
use std::time::{Duration, Instant};

pub(super) struct Sweep {
    widths: Vec<u32>,
    expected: Vec<RibbonFit>,
    choices: usize,
    rounds: usize,
    step: usize,
    overflow: usize,
}

impl Sweep {
    fn new(thresholds: &[f32], rounds: usize) -> Self {
        // The host frame adds a border on either side. Include a point
        // inside every measured tier even when two breaks are close.
        let wide = thresholds[0].ceil() as u32 + 14;
        let narrow = thresholds.last().unwrap().ceil() as u32 - 48;
        let mut widths: Vec<_> = (0..=60).map(|i| wide - i * (wide - narrow) / 60).collect();
        for pair in thresholds.windows(2) {
            widths.push(((pair[0] + pair[1]) / 2.).round() as u32 + 2);
        }
        widths.sort_unstable_by(|a, b| b.cmp(a));
        widths.dedup();
        Self {
            widths,
            expected: Vec::new(),
            choices: thresholds.len(),
            rounds,
            step: 0,
            overflow: 0,
        }
    }

    pub(super) fn next(&mut self, fit: &RibbonFit) -> Option<f32> {
        let end = self.widths.len() - 1;
        let index = |i: usize| end - (i % (2 * end)).abs_diff(end);
        if self.step > 0 {
            let at = index(self.step - 1);
            if let Some(previous) = self.expected.get(at) {
                assert_eq!(
                    fit.groups, previous.groups,
                    "history changed the selected tiers"
                );
                assert_eq!(
                    (fit.viewport, fit.extent),
                    (previous.viewport, previous.extent)
                );
            } else {
                if let Some(prev) = self.expected.last() {
                    assert!(fit.viewport < prev.viewport, "child width did not shrink");
                }
                self.expected.push(fit.clone());
            }
            self.overflow += usize::from(fit.extent > fit.viewport);
        }
        if self.step > 2 * end * self.rounds {
            let mut distinct = self.expected.clone();
            distinct.dedup_by(|a, b| a.groups == b.groups);
            assert_eq!(distinct.len(), self.choices, "missed adaptive tiers");
            assert!(self.overflow > 0);
            assert!(fit.groups.iter().all(|(_, t)| *t == GroupTier::Full));
            let first = self
                .expected
                .iter()
                .find(|f| f.groups.iter().any(|(_, t)| *t == GroupTier::Collapsed))
                .expect("no collapse");
            println!(
                "sweep_widths={} visits={} choices={} reversals={} first_collapse_px={:.1} overflow={} identical=true",
                self.widths.len(),
                self.step,
                distinct.len(),
                self.rounds * 2 - 1,
                first.viewport,
                self.overflow
            );
            return None;
        }
        let width = self.widths[index(self.step)];
        self.step += 1;
        Some(width as f32)
    }
}

async fn delay(cx: &AsyncWindowContext, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}

type Host = WeakEntity<Showcase>;

async fn sweep(host: &Host, cx: &mut AsyncWindowContext, rounds: usize) -> gpui::Result<()> {
    let start = host.update_in(cx, |h, _, a| {
        let widths: Vec<_> = h
            .foundation()
            .ribbon()
            .read(a)
            .inline_widths()
            .unwrap()
            .collect();
        let p = h.probe.as_mut().unwrap();
        p.sweep = Some(Sweep::new(&widths, rounds));
        p.sampling = true;
        a.notify();
        h.ribbon_diagnostics(a).unwrap()
    })?;
    let begin = Instant::now();
    // Poll only for completion. The root requests its next frame itself.
    loop {
        delay(cx, 50).await;
        if host.update_in(cx, |h, _, _| h.probe.as_ref().unwrap().sweep.is_none())? {
            break;
        }
        assert!(
            begin.elapsed() < Duration::from_secs(20),
            "stalled adaptive sweep"
        );
    }
    host.update_in(cx, |h, _, a| {
        let d = h.ribbon_diagnostics(a).unwrap();
        assert_eq!(
            (
                start.projections,
                start.requests,
                start.misses,
                start.entries
            ),
            (d.projections, d.requests, d.misses, d.entries)
        );
        assert!(d.arrangements > start.arrangements && !d.body_clipped);
        println!(
            "sweep_arrangements={} projections=0 intrinsic_requests=0 intrinsic_misses=0",
            d.arrangements - start.arrangements
        );
    })
}

fn header() -> Target {
    Target::Tab("tab.home".into())
}

#[derive(Clone, Copy, PartialEq)]
enum Rest {
    Flyout,
    Minimized,
    Restored,
}

async fn quiet(host: &Host, cx: &mut AsyncWindowContext, rest: Rest) -> gpui::Result<()> {
    let state = match rest {
        Rest::Flyout => "flyout",
        Rest::Minimized => "minimized",
        Rest::Restored => "restored",
    };
    let snapshot = |cx: &mut AsyncWindowContext| {
        host.update_in(cx, |h, w, a| {
            let entity = h.foundation().ribbon();
            let r = entity.read(a);
            let p = h.probe.as_ref().unwrap();
            assert!(!r.has_pending_motion(), "pending work during {state}");
            assert!(!r.is_temporary_body_open());
            assert_eq!(r.is_minimized(), rest == Rest::Minimized);
            if rest == Rest::Flyout {
                assert_eq!(r.open_group_id(), Some(&"group.font".into()));
                assert_eq!(
                    r.focused_target(w),
                    Some(Target::Placement("bold.primary".into()))
                );
            } else {
                assert!(r.open_group_id().is_none());
                assert_eq!(r.focused_target(w), Some(header()));
            }
            (p.renders, p.notifications, r.diagnostics().unwrap())
        })
    };
    let before = snapshot(cx)?;
    delay(cx, 300).await;
    assert_eq!(before, snapshot(cx)?, "unexpected activity during {state}");
    println!(
        "settled={state} idle_ms=300 renders=0 motion_requests=0 entries={} handles={}",
        before.2.entries, before.2.handles
    );
    Ok(())
}

// Time just the continuous animation portions. The pauses to inspect
// focus, run a command and wait for idle are not gaps in a frame stream.
fn sampling(host: &Host, cx: &mut AsyncWindowContext, active: bool) -> gpui::Result<()> {
    host.update_in(cx, |h, _, _| {
        let p = h.probe.as_mut().unwrap();
        p.samples.pause();
        p.sampling = active;
    })
}

async fn surfaces(
    host: &Host,
    ribbon: &Entity<Ribbon>,
    cx: &mut AsyncWindowContext,
    retention: bool,
    timings: &mut Samples,
) -> gpui::Result<()> {
    let font = "group.font".into();
    let clipboard = "group.clipboard".into();
    let toggle = |w: &mut gpui::Window, a: &mut gpui::App, expected| {
        assert!(Ribbon::activate_placement(
            ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        let r = ribbon.read(a);
        assert_eq!(r.open_group_id(), Some(&font));
        assert_eq!(
            r.session()
                .placement_state(&"bold.favorite".into())
                .unwrap()
                .checked,
            Some(expected)
        );
    };
    let ((before_clicks, before_executions), before_selections) =
        host.update_in(cx, |h, _, _| {
            (
                h.foundation().counts(),
                h.probe.as_ref().unwrap().selections,
            )
        })?;
    cx.update(|w, a| {
        assert!(!Ribbon::activate_placement(
            ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        let t = Instant::now();
        ribbon.update(a, |r, cx| assert!(r.open_group(&font, w, cx)));
        timings.duration(t.elapsed());
    })?;
    delay(cx, 110).await;
    if retention {
        quiet(host, cx, Rest::Flyout).await?;
    }
    cx.update(|w, a| toggle(w, a, true))?;
    delay(cx, 65).await;
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.close_group(w, cx));
            assert_eq!(r.focused_target(w), Some(Target::Group(font.clone())));
            assert!(r.set_minimized(true, w, cx));
        });
        assert!(Ribbon::focus_tab(ribbon, "tab.home".into(), w, a));
    })?;
    delay(cx, 105).await;
    if retention {
        quiet(host, cx, Rest::Minimized).await?;
    }
    let expand = |cx: &mut AsyncWindowContext| {
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.open_temporary_body("tab.home".into(), w, cx))
            });
        })
    };
    sampling(host, cx, true)?;
    expand(cx)?;
    delay(cx, 245).await;
    sampling(host, cx, false)?;
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(!r.has_pending_motion() && r.is_temporary_body_open());
            assert!(r.open_group(&font, w, cx));
        })
    })?;
    delay(cx, 85).await;
    cx.update(|w, a| {
        toggle(w, a, false);
        ribbon.update(a, |r, cx| {
            assert!(r.is_temporary_body_open() && r.close_group(w, cx));
            assert!(r.open_group(&clipboard, w, cx));
        });
    })?;
    delay(cx, 90).await;
    sampling(host, cx, true)?;
    cx.update(|w, a| {
        assert!(Ribbon::activate_placement(
            ribbon,
            "clipboard.launcher".into(),
            w,
            a
        ));
        let r = ribbon.read(a);
        assert!(!r.is_temporary_body_open() && r.open_group_id().is_none());
        assert_eq!(r.focused_target(w), Some(header()));
        assert!(!Ribbon::activate_placement(
            ribbon,
            "clipboard.copy".into(),
            w,
            a
        ));
    })?;
    delay(cx, 65).await;
    cx.update(|_, a| assert!(ribbon.read(a).has_pending_motion(), "missed close reversal"))?;
    expand(cx)?;
    delay(cx, 245).await;
    sampling(host, cx, false)?;
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.is_temporary_body_open() && !r.has_pending_motion());
            assert!(r.open_group(&clipboard, w, cx));
        })
    })?;
    delay(cx, 80).await;
    sampling(host, cx, true)?;
    cx.update(|w, a| {
        assert!(Ribbon::activate_placement(
            ribbon,
            "clipboard.copy".into(),
            w,
            a
        ));
        let r = ribbon.read(a);
        assert_eq!(r.focused_target(w), Some(header()));
        assert!(r.is_minimized() && !r.is_temporary_body_open() && r.open_group_id().is_none());
    })?;
    delay(cx, 240).await;
    sampling(host, cx, false)?;
    cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.set_minimized(false, w, cx))))?;
    delay(cx, 75).await;
    sampling(host, cx, true)?;
    for (id, ms) in [("tab.view", 70), ("tab.home", 255)] {
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| assert!(r.select_tab(id.into(), w, cx).unwrap()))
        })?;
        delay(cx, ms).await;
        cx.update(|_, a| {
            assert_eq!(
                ribbon.read(a).has_pending_motion(),
                id == "tab.view",
                "unexpected motion after {id}"
            )
        })?;
    }
    sampling(host, cx, false)?;
    host.update_in(cx, |h, _, a| {
        let r = ribbon.read(a);
        assert!(!r.is_minimized() && !r.is_temporary_body_open() && r.open_group_id().is_none());
        assert_eq!(r.session().selected_tab().unwrap().as_str(), "tab.home");
        let (clicks, executions) = h.foundation().counts();
        assert_eq!(
            (
                clicks - before_clicks,
                executions - before_executions,
                h.probe.as_ref().unwrap().selections - before_selections
            ),
            (4, 3, 2)
        );
    })
}

pub(super) async fn run(
    host: &Host,
    cx: &mut AsyncWindowContext,
    mode: Workload,
    baseline: &mut Option<(usize, usize)>,
) -> gpui::Result<()> {
    let ribbon = host.update_in(cx, |h, _, _| h.foundation().ribbon())?;
    let retention = mode == Workload::AdaptiveRetention;
    if mode != Workload::RibbonSurfaces {
        sweep(host, cx, if retention { 1 } else { 3 }).await?;
        if !retention {
            return Ok(());
        }
    }
    host.update_in(cx, |h, _, a| {
        let width = ribbon.read(a).inline_widths().unwrap().next_back().unwrap();
        h.probe.as_mut().unwrap().child_width = Some(width.floor() - 6.);
        a.notify();
    })?;
    delay(cx, 120).await;
    let cycles = if retention { 1 } else { 3 };
    let mut timings = Samples::default();
    for _ in 0..cycles {
        surfaces(host, &ribbon, cx, retention, &mut timings).await?;
    }
    let s = timings.summary().unwrap();
    println!(
        "surface_cycles={cycles} clicks={} executions={} selections={} reversals={cycles} minimized=false open_group_p95_us={:.1}",
        4 * cycles,
        3 * cycles,
        2 * cycles,
        s.p95_ms * 1000.
    );
    if retention {
        for alternate in [true, false] {
            host.update_in(cx, |h, w, a| {
                h.foundation_mut().probe_resources(alternate, w, a);
                h.probe.as_mut().unwrap().child_width = None;
                a.notify();
            })?;
            delay(cx, 160).await;
        }
    }
    cx.update(|w, a| assert!(Ribbon::focus_tab(&ribbon, "tab.home".into(), w, a)))?;
    delay(cx, 240).await;
    quiet(host, cx, Rest::Restored).await?;
    if retention {
        let before = host.update_in(cx, |h, _, a| {
            (
                h.probe.as_ref().unwrap().renders,
                h.ribbon_diagnostics(a).unwrap(),
            )
        })?;
        println!("adaptive_recovery_start=true");
        delay(cx, 6000).await;
        host.update_in(cx, |h, w, a| {
            let r = ribbon.read(a);
            let d = r.diagnostics().unwrap();
            assert_eq!(
                before,
                (h.probe.as_ref().unwrap().renders, d),
                "work during adaptive recovery"
            );
            assert!(
                r.inline_fit()
                    .unwrap()
                    .groups
                    .iter()
                    .all(|(_, tier)| *tier == GroupTier::Full)
            );
            assert_eq!(r.focused_target(w), Some(header()));
            assert!(
                !r.has_pending_motion()
                    && r.open_group_id().is_none()
                    && !r.is_temporary_body_open()
                    && !r.is_minimized()
            );
            assert_eq!(
                *baseline.get_or_insert((d.entries, d.handles)),
                (d.entries, d.handles)
            );
            println!(
                "adaptive_restored=true entries={} handles={} overlays=0 pending=false renders={}",
                d.entries,
                d.handles,
                h.probe.as_ref().unwrap().renders
            );
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(width: f32) -> RibbonFit {
        let (tier, extent) = if width >= 600. {
            (GroupTier::Full, 600.)
        } else if width >= 500. {
            (GroupTier::Intermediate, 500.)
        } else {
            (GroupTier::Collapsed, 400.)
        };
        RibbonFit {
            viewport: width,
            extent,
            body_offset: 0.,
            strip_offset: 0.,
            groups: vec![("g".into(), tier)],
        }
    }

    #[test]
    fn sweep_revisits_every_width_and_both_endpoints() {
        let mut sweep = Sweep::new(&[600., 500., 400.], 3);
        let mut observed = fit(750.);
        while let Some(width) = sweep.next(&observed) {
            observed = fit(width - 2.);
        }
        assert_eq!(sweep.step, 6 * (sweep.widths.len() - 1) + 1);
        assert_eq!(sweep.expected.first(), Some(&observed));
    }

    #[test]
    #[should_panic(expected = "history changed")]
    fn sweep_rejects_a_different_tier_on_return() {
        let mut sweep = Sweep::new(&[600., 500., 400.], 1);
        let mut observed = fit(750.);
        while let Some(width) = sweep.next(&observed) {
            observed = fit(width - 2.);
            if sweep.step > sweep.widths.len() {
                observed.groups[0].1 = GroupTier::Full;
            }
        }
    }
}
