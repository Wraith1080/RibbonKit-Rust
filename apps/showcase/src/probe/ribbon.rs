//! One direct transition per GPUI callback, outside both entity updates.
use super::{Samples, Showcase, Workload};
use gpui::{App, Entity, Window};
use ribbonkit_core::{Target, Update};
use ribbonkit_gpui::Ribbon;
use std::time::Instant;

#[derive(Clone, Copy)]
enum Step {
    Focus(&'static str),
    Activate(&'static str),
    Select(&'static str),
}

const STEPS: [Step; 8] = [
    Step::Focus("bold.primary"),
    Step::Activate("bold.primary"),
    Step::Focus("bold.favorite"),
    Step::Activate("bold.favorite"),
    Step::Activate("paste.favorite"),
    Step::Activate("font.launcher"),
    Step::Select("tab.view"),
    Step::Select("tab.home"),
];

#[derive(Default)]
pub(super) struct Active {
    start_counts: (u32, u32),
    issued: usize,
    pending: Option<Instant>,
    handler: Samples,
    to_render: Samples,
}

fn checked(r: &Ribbon) -> bool {
    r.session()
        .state(&Target::Command("format.bold".into()))
        .unwrap()
        .checked
        .unwrap()
}

impl Active {
    pub(super) fn new(host: &Showcase) -> Self {
        Self {
            start_counts: host.foundation().counts(),
            ..Self::default()
        }
    }

    fn observe_render(&mut self, last: Option<Instant>) {
        if let Some(start) = self.pending.take() {
            let time = last
                .and_then(|t| t.checked_duration_since(start))
                .expect("previous ribbon transition did not render");
            self.to_render.duration(time);
        }
    }

    pub(super) fn schedule(host: Entity<Showcase>, window: &Window) {
        window.on_next_frame(move |w, cx| {
            let this = host.read(cx);
            let Some(probe) = this
                .probe
                .as_ref()
                .filter(|p| p.workload == Workload::Ribbon)
            else {
                return;
            };
            let step = STEPS[probe.active.as_ref().unwrap().issued % STEPS.len()];
            let ribbon = this.foundation().ribbon();
            let previous = ribbon.read(cx).diagnostics().unwrap().last_render;
            let started = Instant::now();
            let accepted = match step {
                Step::Focus(id) => Ribbon::focus_placement(&ribbon, id.into(), w, cx),
                Step::Activate(id) => Ribbon::activate_placement(&ribbon, id.into(), w, cx),
                Step::Select(id) => {
                    ribbon.update(cx, |r, cx| r.select_tab(id.into(), w, cx).unwrap())
                }
            };
            let elapsed = started.elapsed();
            assert!(accepted, "ribbon probe transition rejected");
            host.update(cx, |h, _| {
                let active = h.probe.as_mut().unwrap().active.as_mut().unwrap();
                active.observe_render(previous);
                active.issued += 1;
                active.pending = Some(started);
                active.handler.duration(elapsed);
            });
            Self::schedule(host, w);
        });
    }

    pub(super) fn finish(mut self, host: &Showcase, selections: usize, cx: &App) {
        let foundation = host.foundation();
        let entity = foundation.ribbon();
        let r = entity.read(cx);
        self.observe_render(r.diagnostics().unwrap().last_render);
        let (clicks, executions) = foundation.counts();
        let clicks = clicks - self.start_counts.0;
        let executions = executions - self.start_counts.1;
        let cycles = self.issued / STEPS.len();
        let partial = self.issued % STEPS.len();
        let expected = cycles * 4
            + STEPS[..partial]
                .iter()
                .filter(|s| matches!(s, Step::Activate(_)))
                .count();
        let selected = r.session().selected_tab().unwrap().as_str();
        let bold = checked(r);
        println!(
            "cycles={cycles} partial_steps={partial} transitions={} clicks={clicks} executions={executions} selections={selections} checked={bold} selected={selected}",
            self.issued
        );
        assert!(cycles > 0);
        assert_eq!((clicks as usize, executions as usize), (expected, expected));
        assert_eq!(selections, cycles * 2 + usize::from(partial == 7));
        assert_eq!(selected, if partial == 7 { "tab.view" } else { "tab.home" });
        assert_eq!(bold, (2..4).contains(&partial));
        for (name, times) in [("handler", self.handler), ("to_render", self.to_render)] {
            let s = times.summary().unwrap();
            assert_eq!(s.count, self.issued);
            println!(
                "timing={name} count={} p50_us={:.1} p95_us={:.1} p99_us={:.1} max_us={:.1}",
                s.count,
                s.median_ms * 1000.,
                s.p95_ms * 1000.,
                s.p99_ms * 1000.,
                s.max_ms * 1000.
            );
        }
    }
}

pub(super) fn restore(host: &Showcase, window: &mut Window, cx: &mut App) {
    host.foundation().ribbon().update(cx, |r, cx| {
        r.select_tab("tab.home".into(), window, cx).unwrap();
        r.apply([Update::Checked("format.bold".into(), false)], window, cx)
            .unwrap();
    });
    window.blur(cx);
}
