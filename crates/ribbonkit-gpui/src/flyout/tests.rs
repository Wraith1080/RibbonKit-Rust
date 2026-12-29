use super::{geometry::place, *};
use crate::{RibbonOptions, RibbonResources, ScrollAction};
use gpui::{
    MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};
use ribbonkit_core::{
    Command, CommandKind, Group, GroupReduction, Placement, RibbonDraft, RibbonSession, Tab, Update,
};
use ribbonkit_themes::{Direction, Office2024, Rect};
use std::{cell::Cell, rc::Rc};

#[test]
fn position_prefers_below_and_logical_start_then_flips_and_clamps_the_shadow() {
    let m = Office2024::default().resolve().metrics().flyout;
    let full = Rect::new(0., 0., 120., 80.);
    let anchor = |x, y| Bounds::new(point(px(x), px(y)), size(px(48.), px(80.)));
    let client = size(px(400.), px(300.));
    let a = anchor(110.5, 40.);
    let (_, b) = place(a, full, client, m, false).unwrap();
    assert_eq!(b.origin, point(a.left(), a.bottom()));
    assert_eq!(b.size, size(px(134.), px(90.)));
    let (_, b) = place(a, full, client, m, true).unwrap();
    assert_eq!((b.right(), b.top()), (a.right(), a.bottom()));
    let a = anchor(370., 210.);
    let (clipped, b) = place(a, full, client, m, false).unwrap();
    assert_eq!(clipped.right(), client.width);
    assert_eq!(b.bottom(), a.top());
    assert_eq!(b.right(), client.width - px(m.shadow_margin.end));
    let (_, b) = place(anchor(-12., 40.), full, size(px(90.), px(180.)), m, true).unwrap();
    assert_eq!(
        (b.left(), b.right()),
        (px(m.shadow_margin.end), px(90. - m.shadow_margin.start))
    );
    assert_eq!(b.bottom(), px(180. - m.shadow_margin.bottom));
    assert!(place(anchor(400., 0.), full, client, m, false).is_none());
    assert!(place(anchor(0., 0.), full, size(px(60.), px(88.)), m, false).is_none());
    assert!(place(anchor(0., 0.), full, size(px(20.), px(300.)), m, false).is_none());
}

fn draft() -> RibbonDraft {
    let mut home = Tab::new("home", "Home");
    for name in ["one", "two"] {
        let mut group = Group::new(name, name);
        group.reduction = GroupReduction::Collapse;
        group.items = (0..6)
            .map(|i| Placement::new(format!("{name}{i}"), "action"))
            .collect();
        home.groups.push(group);
    }
    RibbonDraft {
        fields: Vec::new(),
        tabs: vec![home, Tab::new("view", "View")],
        commands: vec![
            Command::new("action", "Long command", CommandKind::Action),
            Command::new("other", "Other", CommandKind::Action),
        ],
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, a| w.draw(a).clear(a));
}

#[test]
fn host_writes_inside_delivery_cannot_close_a_new_opening_or_replay_a_release() {
    #[derive(Clone, Copy, Debug)]
    enum Change {
        Disable,
        Hide,
        Rebind,
        Select,
        Suspend,
        Reopen,
        Switch,
        ReopenBody,
        RestoreDock,
    }
    for change in [
        Change::Disable,
        Change::Hide,
        Change::Rebind,
        Change::Select,
        Change::Suspend,
        Change::Reopen,
        Change::Switch,
        Change::ReopenBody,
        Change::RestoreDock,
    ] {
        let mut app = TestAppContext::single();
        let clicks = Rc::new(Cell::new(0));
        let sink = clicks.clone();
        let (ribbon, cx) = app.add_window_view(|w, cx: &mut Context<Ribbon>| {
            let owner = cx.weak_entity();
            Ribbon::new(
                RibbonSession::new(draft().build().unwrap()),
                RibbonOptions::try_new("test", "Test").unwrap(),
                w,
                cx,
                move |_, w, a| {
                    sink.set(sink.get() + 1);
                    owner
                        .update(a, |r, cx| {
                            assert_eq!(r.open_group_id().unwrap().as_str(), "one");
                            match change {
                                Change::Disable | Change::Hide => {
                                    let key = Target::Group("one".into());
                                    let update = if matches!(change, Change::Disable) {
                                        Update::Enabled(key, false)
                                    } else {
                                        Update::Visible(key, false)
                                    };
                                    r.apply([update], w, cx).unwrap();
                                }
                                Change::Rebind => {
                                    let mut def = draft();
                                    def.tabs[0].groups[0].items[0].control =
                                        ribbonkit_core::Control::Button("other".into());
                                    r.replace_definition(def.build().unwrap(), w, cx);
                                }
                                Change::Select => {
                                    r.select_tab("view".into(), w, cx).unwrap();
                                }
                                Change::Suspend => r.set_suspended(true, w, cx),
                                Change::Reopen => {
                                    assert!(r.close_group(w, cx));
                                    assert!(r.open_group(&"one".into(), w, cx));
                                }
                                Change::Switch => assert!(r.open_group(&"two".into(), w, cx)),
                                Change::ReopenBody => {
                                    assert!(r.close_temporary_body(w, cx));
                                    assert!(r.open_temporary_body("home".into(), w, cx));
                                    assert!(r.open_group(&"one".into(), w, cx));
                                }
                                Change::RestoreDock => {
                                    assert!(r.set_minimized(false, w, cx));
                                    assert!(r.open_group(&"two".into(), w, cx));
                                }
                            }
                        })
                        .unwrap();
                },
            )
        });
        cx.simulate_resize(size(px(240.), px(410.)));
        draw(cx);
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                if matches!(change, Change::ReopenBody | Change::RestoreDock) {
                    assert!(r.set_minimized(true, w, cx));
                    assert!(r.open_temporary_body("home".into(), w, cx));
                }
                assert!(r.open_group(&"one".into(), w, cx));
            })
        });
        draw(cx);
        let hit = cx.update(|w, a| {
            let r = ribbon.read(a);
            let f = r.groups.open.as_ref().unwrap();
            assert!(r.handles[&Target::Placement("one0".into())].is_focused(w));
            f.scroll
                .anchor(f.content.items[0].target, 0., false)
                .center()
        });
        cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
        cx.update(|w, a| {
            assert!(ribbon.read(a).press.is_some(), "{change:?}");
            assert!(Ribbon::activate_placement(&ribbon, "one0".into(), w, a));
        });
        cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
        draw(cx);
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert_eq!(clicks.get(), 1, "{change:?}");
            let expected = match change {
                Change::Reopen | Change::ReopenBody => Some("one"),
                Change::Switch | Change::RestoreDock => Some("two"),
                _ => None,
            };
            assert_eq!(
                r.open_group_id().map(GroupId::as_str),
                expected,
                "{change:?}"
            );
            if matches!(change, Change::Disable | Change::Hide) {
                assert!(r.handles[&Target::Group("two".into())].is_focused(w));
            }
            assert_eq!(
                r.is_temporary_body_open(),
                matches!(change, Change::ReopenBody)
            );
            if !matches!(change, Change::Reopen | Change::ReopenBody) {
                assert!(!Ribbon::activate_placement(&ribbon, "one0".into(), w, a));
            }
        });
    }
}

#[test]
fn minimized_surfaces_settle_and_deactivation_cancels_nested_input() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(
            RibbonSession::new(draft().build().unwrap()),
            RibbonOptions::try_new("test", "Test")
                .unwrap()
                .minimizable(true)
                .diagnostics(true),
            w,
            cx,
            |_, _, _| panic!("deactivation must cancel the command"),
        )
    });
    cx.simulate_resize(size(px(240.), px(410.)));
    cx.update(|w, a| {
        w.activate_window();
        ribbon.update(a, |r, cx| {
            assert!(r.is_minimizable());
            assert!(r.set_minimized(true, w, cx));
        });
    });
    let idle = |cx: &mut VisualTestContext| {
        draw(cx);
        let stats = cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        cx.update(|_, a| assert_eq!(ribbon.read(a).diagnostics().unwrap(), stats));
        stats.handles
    };
    let closed = idle(cx);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.open_temporary_body("home".into(), w, cx))
        })
    });
    let parent = idle(cx);
    assert!(parent > closed);
    cx.simulate_keystrokes("down");
    assert!(idle(cx) > parent);
    let hit = cx.update(|_, a| {
        let f = ribbon.read(a).groups.open.as_ref().unwrap();
        f.scroll
            .anchor(f.content.items[0].target, 0., false)
            .center()
    });
    cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
    cx.update(|_, a| assert!(ribbon.read(a).press.is_some()));
    cx.deactivate_window();
    cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
    assert_eq!(idle(cx), closed);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        assert!(r.is_minimized() && !r.is_temporary_body_open());
        assert!(r.open_group_id().is_none() && r.press.is_none());
        assert!(r.focused_target(w).is_none());
    });
}

#[test]
fn natural_flyouts_never_cover_commands_with_a_rounding_only_scroll_button() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| {
        let mut def = draft();
        def.tabs[0].groups[0].items.truncate(2);
        def.tabs[0].groups[1].reduction = GroupReduction::Fixed;
        Ribbon::new(
            RibbonSession::new(def.build().unwrap()),
            RibbonOptions::try_new("test", "Test").unwrap(),
            w,
            cx,
            |_, _, _| panic!("unexpected click"),
        )
    });
    cx.simulate_resize(size(px(380.), px(420.)));
    draw(cx);
    cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.open_group(&"one".into(), w, cx))));
    for scale in [1., 1.25, 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        draw(cx);
        cx.update(|_, a| {
            let f = ribbon.read(a).groups.open.as_ref().unwrap();
            assert!(!f.scroll.clipped(), "unexpected chevron at {scale}x");
        });
    }
}

#[test]
fn local_pan_reveal_rtl_and_remeasurement_are_independent_of_the_dock() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(
            RibbonSession::new(draft().build().unwrap()),
            RibbonOptions::try_new("test", "Test")
                .unwrap()
                .diagnostics(true),
            w,
            cx,
            |_, _, _| panic!("unexpected click"),
        )
    });
    cx.simulate_accessibility_activation();
    cx.simulate_resize(size(px(195.), px(202.)));
    draw(cx);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.set_reduce_motion(true, cx);
            r.apply(
                [Update::Enabled(Target::Placement("one1".into()), false)],
                w,
                cx,
            )
            .unwrap();
            assert!(r.open_group(&"one".into(), w, cx));
            assert!(!r.open_group(&"one".into(), w, cx));
        })
    });
    draw(cx);
    let (button, epoch) = cx.update(|_, a| {
        let r = ribbon.read(a);
        let f = r.groups.open.as_ref().unwrap();
        assert!(f.scroll.clipped());
        assert!(f.bounds.size.height < px(f.content.bounds.height));
        (
            point(f.bounds.right() - px(14.), f.bounds.center().y),
            f.epoch,
        )
    });
    cx.simulate_click(button, Default::default());
    draw(cx);
    let (first, hit) = cx.update(|_, a| {
        let r = ribbon.read(a);
        let f = r.groups.open.as_ref().unwrap();
        assert!(f.scroll.offset() > 0.);
        assert_eq!(r.body.offset(), 0.);
        (
            f.scroll
                .anchor(f.content.items[1].target, 0., false)
                .bottom(),
            f.bounds.center(),
        )
    });
    cx.simulate_event(ScrollEvent {
        position: hit,
        delta: ScrollDelta::Pixels(point(px(0.), px(-50.))),
        ..Default::default()
    });
    draw(cx);
    cx.update(|w, a| {
        let f = ribbon.read(a).groups.open.as_ref().unwrap();
        assert!(
            f.scroll
                .anchor(f.content.items[1].target, 0., false)
                .bottom()
                < first
        );
        ribbon.update(a, |r, cx| {
            r.set_resources(
                RibbonResources::new("id-ID").scroll_name(ScrollAction::FlyoutEnd, "Maju"),
                w,
                cx,
            );
            r.set_direction(Direction::Rtl, cx);
            r.set_resources(
                RibbonResources::new("id-ID").scroll_name(ScrollAction::FlyoutEnd, "Gulir maju"),
                w,
                cx,
            );
        });
    });
    cx.simulate_scale_factor_change(1.25);
    draw(cx);
    cx.update(|w, a| {
        let touch = Office2024 {
            density: ribbonkit_themes::Density::Touch,
            ..Default::default()
        }
        .resolve();
        ribbon.update(a, |r, cx| r.set_theme(touch, w, cx));
    });
    draw(cx);
    cx.update(|w, a| {
        let f = ribbon.read(a).groups.open.as_ref().unwrap();
        assert_eq!(f.epoch, epoch);
        assert!(f.bounds.top() == f.anchor.bottom() || f.bounds.bottom() == f.anchor.top());
        ribbon.update(a, |r, cx| {
            r.set_theme(Office2024::default().resolve(), w, cx)
        });
    });
    draw(cx);
    cx.simulate_keystrokes("home left");
    draw(cx);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        let f = r.groups.open.as_ref().unwrap();
        assert_eq!(f.epoch, epoch);
        assert!(r.handles[&Target::Placement("one2".into())].is_focused(w));
        assert!(w.debug_a11y_tree_json().unwrap().contains("Gulir maju"));
    });
    cx.simulate_keystrokes("end");
    draw(cx);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        let f = r.groups.open.as_ref().unwrap();
        assert!(r.handles[&Target::Placement("one5".into())].is_focused(w));
        assert_eq!(f.scroll.offset(), f.scroll.extent() - f.scroll.width());
        assert_eq!(r.body.offset(), 0.);
    });
    cx.simulate_keystrokes("escape");
    draw(cx);
    let stable = cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
    for _ in 0..5 {
        cx.simulate_keystrokes("down");
        draw(cx);
        let open = cx.update(|_, a| {
            let r = ribbon.read(a);
            assert!(r.open_group_id().is_some());
            r.diagnostics().unwrap()
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        cx.update(|_, a| assert_eq!(ribbon.read(a).diagnostics().unwrap(), open));
        cx.simulate_keystrokes("escape");
        draw(cx);
    }
    cx.update(|_, a| {
        let stats = ribbon.read(a).diagnostics().unwrap();
        assert_eq!(
            (stable.handles, stable.entries, stable.misses),
            (stats.handles, stats.entries, stats.misses)
        );
    });
}

#[test]
fn escape_cancels_first_and_panning_the_opener_out_of_view_retires_the_surface() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| {
        let mut def = draft();
        let mut fixed = Group::new("tail", "Tail");
        fixed.items = (0..5)
            .map(|i| Placement::new(format!("tail{i}"), "action"))
            .collect();
        def.tabs[0].groups.push(fixed);
        Ribbon::new(
            RibbonSession::new(def.build().unwrap()),
            RibbonOptions::try_new("test", "Test").unwrap(),
            w,
            cx,
            |_, _, _| panic!("unexpected click"),
        )
    });
    cx.simulate_resize(size(px(250.), px(420.)));
    draw(cx);
    cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.open_group(&"one".into(), w, cx))));
    draw(cx);
    let (hit, anchor) = cx.update(|_, a| {
        let f = ribbon.read(a).groups.open.as_ref().unwrap();
        (
            f.scroll
                .anchor(f.content.items[0].target, 0., false)
                .center(),
            f.anchor.center(),
        )
    });
    cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
    cx.update(|_, a| assert!(ribbon.read(a).press.is_some()));
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
    draw(cx);
    cx.update(|_, a| assert!(ribbon.read(a).open_group_id().is_some()));
    cx.simulate_event(ScrollEvent {
        position: anchor,
        delta: ScrollDelta::Pixels(point(px(-500.), px(0.))),
        ..Default::default()
    });
    draw(cx);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        assert!(r.body.offset() > 0.);
        assert!(r.open_group_id().is_none());
        assert!(r.handles[&Target::Group("one".into())].is_focused(w));
        assert!(!r.handles.contains_key(&Target::Placement("one0".into())));
        ribbon.update(a, |r, cx| assert!(r.open_group(&"one".into(), w, cx)));
    });
    draw(cx);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        assert_eq!(r.body.offset(), 0.);
        assert!(r.open_group_id().is_some());
        let external = a.focus_handle();
        w.focus(&external, a);
        ribbon.update(a, |r, cx| assert!(r.close_group(w, cx)));
        assert!(external.is_focused(w));
    });
}
