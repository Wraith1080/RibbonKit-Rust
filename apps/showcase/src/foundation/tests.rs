//! Exercise the actual host and its mounted ribbon using GPUI's test window.
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use std::time::Instant;

fn open(app: &mut TestAppContext) -> (Entity<Showcase>, &mut VisualTestContext) {
    app.update(crate::bind_keys);
    app.add_window_view(|w, cx| Showcase::new(w, cx, Instant::now(), false, None))
}

fn change(host: &Entity<Showcase>, cx: &mut VisualTestContext, setting: Setting) {
    cx.update(|w, a| {
        host.update(a, |h, cx| {
            h.foundation_mut().toggle(setting, w, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

// GPUI clicks on release, while simulate_keystrokes sends only key downs.
fn activate(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

fn enter(host: &Entity<Showcase>, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-5");
    cx.update(|w, a| {
        let ribbon = host.read(a).foundation().ribbon.clone();
        assert!(ribbon.update(a, |r, cx| r.focus_entry(w, cx)));
    });
    cx.simulate_keystrokes("down");
}

#[test]
fn adaptive_preview_reuses_the_mount_and_restores_the_fixed_definition() {
    let mut app = TestAppContext::single();
    let (host, cx) = open(&mut app);
    enter(&host, cx);
    activate(cx, "enter");
    let ribbon = cx.update(|_, a| host.read(a).foundation().ribbon());
    change(&host, cx, Setting::Adaptive);
    for setting in [
        Setting::Width,
        Setting::Width,
        Setting::Width,
        Setting::Narrow,
        Setting::Inspect,
    ] {
        change(&host, cx, setting);
    }
    cx.update(|w, a| {
        let f = host.read(a).foundation();
        assert_eq!(f.ribbon.entity_id(), ribbon.entity_id());
        assert_eq!(f.session(a).definition().tabs().len(), 9);
        assert!(f.demo.report.as_ref().unwrap().contains("Clicks 1"));
        assert!(
            !f.session(a)
                .placement_state(&"editing.advanced".into())
                .unwrap()
                .enabled
        );
        let fit = ribbon.read(a).inline_fit().unwrap();
        assert!(fit.viewport < fit.extent);
        assert!(
            fit.groups
                .iter()
                .any(|(_, tier)| *tier == ribbonkit_core::GroupTier::Collapsed),
            "{fit:?}"
        );
        ribbon.update(a, |r, cx| r.select_tab("tab.help".into(), w, cx).unwrap());
    });
    change(&host, cx, Setting::TabVisibility);
    change(&host, cx, Setting::Adaptive);
    cx.update(|_, a| {
        let f = host.read(a).foundation();
        assert_eq!(f.session(a).definition().tabs().len(), 2);
        assert_eq!(f.demo.toggle_state(f.session(a)).checked, Some(true));
        assert_eq!(f.demo.tab_action(f.session(a)), "Hide Home");
        assert_eq!(f.counts(), (1, 1));
        assert_eq!(ribbon.read(a).inline_fit(), None);
    });
}

#[test]
fn shortcuts_mount_once_and_preserve_session_on_return() {
    let mut app = TestAppContext::single();
    let (host, cx) = open(&mut app);
    for (key, page) in [
        ("ctrl-2", Page::Scroll),
        ("ctrl-3", Page::Type),
        ("ctrl-4", Page::Window),
        ("ctrl-1", Page::Motion),
    ] {
        cx.simulate_keystrokes(key);
        cx.update(|_, a| {
            assert!(host.read(a).page == page);
            assert!(host.read(a).foundation.is_none());
        });
    }
    cx.simulate_keystrokes("ctrl-d");
    enter(&host, cx);
    activate(cx, "enter");
    let ribbon = cx.update(|_, a| {
        let f = host.read(a).foundation();
        assert_eq!(
            f.demo.theme.colors(),
            ribbonkit_themes::Office2024 {
                mode: ribbonkit_themes::Mode::Dark,
                ..Default::default()
            }
            .resolve()
            .colors()
        );
        assert_eq!(f.demo.log.last.as_deref(), Some("bold.primary"));
        assert_eq!(
            f.session(a)
                .placement_state(&"bold.favorite".into())
                .unwrap()
                .checked,
            Some(true)
        );
        f.ribbon.clone()
    });
    cx.simulate_keystrokes("ctrl-r");
    cx.update(|_, a| assert!(host.read(a).page == Page::Motion));
    cx.simulate_keystrokes("ctrl-2 ctrl-d");
    cx.update(|w, a| assert!(!ribbon.update(a, |r, cx| r.focus_entry(w, cx))));
    enter(&host, cx);
    cx.simulate_keystrokes("right");
    activate(cx, "space");
    cx.simulate_keystrokes("right");
    activate(cx, "enter");
    cx.update(|_, a| {
        let f = host.read(a).foundation();
        assert_eq!(ribbon.entity_id(), f.ribbon.entity_id());
        assert_eq!(f.demo.log.last.as_deref(), Some("paste.favorite"));
        assert_eq!(f.demo.toggle_state(f.session(a)).checked, Some(false));
        assert_eq!((f.demo.log.clicks, f.demo.log.executions), (3, 3));
    });
}

#[test]
fn host_changes_repair_focus_and_only_bound_clicks_execute() {
    let mut app = TestAppContext::single();
    let (host, cx) = open(&mut app);
    enter(&host, cx);
    for setting in [
        Setting::Language,
        Setting::Accent,
        Setting::Title,
        Setting::Touch,
        Setting::Direction,
        Setting::Disable,
        Setting::Check,
    ] {
        change(&host, cx, setting);
    }
    activate(cx, "enter");
    cx.update(|_, a| {
        let f = host.read(a).foundation();
        assert!(f.demo.language == Language::Indonesian);
        assert_eq!(f.demo.theme.metrics().minimum_target(), 44.);
        assert_eq!(f.demo.theme.colors().title_background, Rgb(0, 121, 107));
        assert_eq!(f.demo.log.last.as_deref(), Some("font.launcher"));
        assert_eq!(f.demo.log.executions, 1);
        for id in ["bold.primary", "bold.favorite"] {
            let state = f.session(a).placement_state(&id.into()).unwrap();
            assert!(!state.enabled);
            assert_eq!(state.checked, Some(true));
        }
    });
    change(&host, cx, Setting::TabVisibility);
    change(&host, cx, Setting::TabVisibility);
    cx.update(|_, a| {
        assert_eq!(
            host.read(a).foundation().session(a).selected_index(),
            Some(1)
        )
    });
    cx.simulate_keystrokes("down");
    activate(cx, "enter");
    cx.simulate_keystrokes("escape home");
    cx.update(|_, a| {
        let f = host.read(a).foundation();
        assert_eq!(f.demo.log.last.as_deref(), Some("view.launcher"));
        assert_eq!((f.demo.log.clicks, f.demo.log.executions), (2, 1));
        assert_eq!(f.session(a).selected_index(), Some(0));
        assert_eq!(f.demo.toggle_state(f.session(a)).checked, Some(true));
    });
}
