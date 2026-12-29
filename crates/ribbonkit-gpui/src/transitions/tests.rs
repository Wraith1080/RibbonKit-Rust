use super::*;
use crate::{Ribbon, RibbonOptions};
use gpui::{
    Context, Entity, MouseButton, TestAppContext, VisualTestContext, Window, point, px, size,
};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, Placement, RibbonDraft, RibbonSession,
    Tab, Target, Update,
};
use ribbonkit_themes::Direction;
use std::{cell::RefCell, rc::Rc};

#[test]
fn marker_and_foreground_have_independent_deadlines_and_retarget_from_paint() {
    let mut t = Transitions::default();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = Rect::new(12., 24., 40., 3.);
    let b = Rect::new(92., 24., 120., 3.);
    t.select(a, b, true, start);
    assert_eq!(t.marker(), Some(a));
    assert_eq!(t.incoming_y(), -10.);
    t.sample(Some(at(65)));
    assert_eq!(t.incoming_y(), -1.25);
    t.sample(Some(at(90)));
    let mid = t.marker().unwrap();
    assert_eq!((mid.start, mid.width), (82., 110.));
    t.sample(Some(at(130)));
    assert_eq!(t.incoming_y(), 0.);
    let from = t.marker().unwrap();
    t.select(from, a, false, at(153));
    t.sample(Some(at(153)));
    assert_eq!(t.marker(), Some(from));
    t.sample(Some(at(180)));
    assert!(t.marker().unwrap().start < from.start);
    t.sample(Some(at(333)));
    assert!(!t.active());
}

fn fixture(w: &mut Window, cx: &mut Context<Ribbon>, log: Rc<RefCell<Vec<String>>>) -> Ribbon {
    let mut draft = RibbonDraft {
        fields: Vec::new(),
        commands: vec![Command::new("edit", "Edit", CommandKind::Action)],
        ..Default::default()
    };
    for (id, name) in [
        ("a", "Home"),
        ("b", "Page layout"),
        ("c", "Unselected third tab"),
        ("d", "Other"),
    ] {
        let mut group = Group::new(format!("group-{id}"), format!("Group {id}"));
        group.layout = GroupLayout::Columns;
        for n in 0..12 {
            let mut p = Placement::new(format!("{id}-{n}"), "edit");
            p.size = ControlSize::Medium;
            group.items.push(p);
        }
        let mut tab = Tab::new(id, name);
        tab.groups.push(group);
        draft.tabs.push(tab);
    }
    Ribbon::new(
        RibbonSession::new(draft.build().unwrap()),
        RibbonOptions::try_new("motion", "Motion")
            .unwrap()
            .diagnostics(true)
            .minimizable(true),
        w,
        cx,
        move |a, _, _| log.borrow_mut().push(a.placement.to_string()),
    )
}

fn draw(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|w, a| w.simulate_next_frame(a));
    cx.run_until_parked();
    cx.update(|w, a| w.draw(a).clear(a));
}

fn select(cx: &mut VisualTestContext, ribbon: &Entity<Ribbon>, id: &str) {
    cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.select_tab(id.into(), w, cx).unwrap())));
}

#[test]
fn scroll_and_selection_share_frames_and_motion_preferences_settle_all_tracks() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| fixture(w, cx, Default::default()));
    cx.simulate_resize(size(px(238.), px(380.)));
    cx.update(|w, _| w.activate_window());
    draw(cx, 0);
    let stats =
        |cx: &mut VisualTestContext| cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
    let initial = stats(cx);
    select(cx, &ribbon, "b");
    cx.update(|w, a| w.draw(a).clear(a));
    let end = cx.update(|_, a| {
        let s = ribbon.read(a).scroll_state().strip.bounds;
        point(s.right() - px(10.), s.center().y)
    });
    cx.simulate_click(end, Default::default());
    cx.update(|w, a| w.draw(a).clear(a));
    let warm = stats(cx);
    assert_eq!(warm.motion_requests, initial.motion_requests + 1);
    draw(cx, 65);
    let mid = stats(cx);
    assert_eq!(mid.motion_requests, warm.motion_requests + 1);
    assert_eq!(
        (mid.projections, mid.requests),
        (warm.projections, warm.requests)
    );
    cx.update(|_, a| {
        let r = ribbon.read(a);
        let s = r.scroll_state().strip;
        assert!(s.offset > 0. && s.offset < s.target);
        assert!(r.transitions.marker().is_some());
        assert_eq!(r.transitions.incoming_y(), -1.25);
        a.set_reduce_motion(true);
    });
    draw(cx, 1);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        let s = r.scroll_state().strip;
        assert_eq!(s.offset, s.target);
        assert!(!r.transitions.active());
        a.set_reduce_motion(false);
        ribbon.update(a, |r, cx| {
            assert!(r.set_minimized(true, w, cx));
            assert!(r.open_temporary_body("a".into(), w, cx));
        });
    });
    draw(cx, 30);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.transitions.marker().is_some() && r.transitions.popup_y() < 0.);
            assert_eq!(r.transitions.incoming_y(), 0.);
            assert!(r.close_temporary_body(w, cx));
            assert!(r.transitions.closing());
            r.set_reduce_motion(true, cx);
            assert!(!r.transitions.active());
            assert!(r.open_temporary_body("b".into(), w, cx));
            assert!(r.is_temporary_body_open() && !r.transitions.active());
        })
    });
    let done = stats(cx);
    draw(cx, 400);
    assert_eq!(stats(cx).motion_requests, done.motion_requests);
}

#[test]
fn reflow_removal_and_suspension_retire_the_old_destinations() {
    let mut app = TestAppContext::single();
    let (ribbon, cx) = app.add_window_view(|w, cx| fixture(w, cx, Default::default()));
    draw(cx, 0);
    select(cx, &ribbon, "b");
    draw(cx, 25);
    cx.simulate_resize(size(px(240.), px(280.)));
    draw(cx, 0);
    cx.update(|_, a| assert!(!ribbon.read(a).transitions.active()));
    select(cx, &ribbon, "a");
    draw(cx, 30);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.transitions.active());
            r.set_direction(Direction::Rtl, cx);
            assert!(!r.transitions.active());
            r.select_tab("b".into(), w, cx).unwrap();
            r.apply([Update::Visible(Target::Tab("b".into()), false)], w, cx)
                .unwrap();
            assert!(!r.transitions.active());
            r.select_tab("d".into(), w, cx).unwrap();
            assert!(r.transitions.active());
            r.set_suspended(true, w, cx);
            r.set_suspended(false, w, cx);
            assert!(!r.transitions.active());
        })
    });
    draw(cx, 200);
    cx.update(|_, a| {
        assert_eq!(
            ribbon.read(a).session().selected_tab().unwrap().as_str(),
            "d"
        )
    });
}

#[test]
fn translated_command_is_hit_at_its_visible_position_and_old_press_is_retired() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut app = TestAppContext::single();
        let log = Rc::new(RefCell::new(vec![]));
        let (ribbon, cx) = app.add_window_view(|w, cx| fixture(w, cx, log.clone()));
        cx.update(|w, a| {
            w.activate_window();
            ribbon.update(a, |r, cx| r.set_direction(direction, cx));
        });
        cx.simulate_accessibility_activation();
        draw(cx, 0);
        let point_in_second = |cx: &mut VisualTestContext| {
            cx.update(|_, a| {
                let r = ribbon.read(a);
                let layout = &r.view.layout;
                let row = r
                    .options
                    .theme
                    .metrics()
                    .frame(layout, layout.body.width)
                    .row;
                let item = layout.groups[0].items[1].target;
                let hit = r.body.anchor(item, row.top, direction == Direction::Rtl);
                point(hit.center().x, hit.top() + px(2.))
            })
        };
        let rest = point_in_second(cx);
        cx.simulate_mouse_down(rest, MouseButton::Left, Default::default());
        select(cx, &ribbon, "b");
        draw(cx, 0);
        cx.simulate_mouse_up(rest, MouseButton::Left, Default::default());
        assert!(log.borrow().is_empty());
        let moved = point_in_second(cx);
        assert_eq!(moved.y, rest.y - px(10.));
        cx.update(|w, a| {
            let tree = w.debug_a11y_tree_json().unwrap();
            assert!(tree.contains("Group b") && !tree.contains("Group a"));
            assert!(Ribbon::focus_placement(&ribbon, "b-1".into(), w, a));
            assert!(!Ribbon::activate_placement(&ribbon, "a-1".into(), w, a));
        });
        cx.simulate_click(moved, Default::default());
        assert_eq!(&*log.borrow(), &["b-1"]);
        draw(cx, 65);
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert_eq!(r.transitions.incoming_y(), -1.25);
            assert!(r.handles[&Target::Placement("b-1".into())].is_focused(w));
        });
        draw(cx, 65);
        assert_eq!(point_in_second(cx), rest);
        let at_130 = cx.update(|_, a| ribbon.read(a).transitions.marker().unwrap());
        select(cx, &ribbon, "a");
        draw(cx, 0);
        cx.update(|_, a| assert_eq!(ribbon.read(a).transitions.marker(), Some(at_130)));
        draw(cx, 180);
        cx.update(|_, a| assert!(!ribbon.read(a).transitions.active()));
    }
}

#[test]
fn temporary_entry_keeps_a_press_that_finishes_over_the_same_command() {
    let mut app = TestAppContext::single();
    let log = Rc::new(RefCell::new(vec![]));
    let (ribbon, cx) = app.add_window_view(|w, cx| fixture(w, cx, log.clone()));
    cx.simulate_resize(size(px(220.), px(330.)));
    cx.update(|w, a| {
        w.activate_window();
        ribbon.update(a, |r, cx| assert!(r.set_minimized(true, w, cx)));
    });
    draw(cx, 0);
    cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.open_temporary_body("a".into(), w, cx))));
    draw(cx, 0);
    let target = |cx: &mut VisualTestContext| {
        cx.update(|_, a| {
            let r = ribbon.read(a);
            let layout = &r.view.layout;
            let row = r
                .options
                .theme
                .metrics()
                .frame(layout, layout.body.width)
                .row;
            r.body
                .anchor(layout.groups[0].items[1].target, row.top, false)
        })
    };
    // Starting at the top edge, the row moves away under a stationary
    // pointer. Releasing over a different command must activate neither.
    let item = target(cx);
    let edge = point(item.center().x, item.top() + px(1.));
    cx.simulate_mouse_down(edge, MouseButton::Left, Default::default());
    draw(cx, 20);
    assert!(target(cx).top() > edge.y);
    cx.simulate_mouse_up(edge, MouseButton::Left, Default::default());
    assert!(log.borrow().is_empty());
    let hit = target(cx).center();
    cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
    draw(cx, 60);
    assert!(target(cx).contains(&hit));
    cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
    assert_eq!(&*log.borrow(), &["a-1"]);
}

#[test]
fn temporary_close_retires_actions_at_once_and_reopening_reverses_the_slide() {
    let mut app = TestAppContext::single();
    let log = Rc::new(RefCell::new(vec![]));
    let (ribbon, cx) = app.add_window_view(|w, cx| fixture(w, cx, log.clone()));
    cx.simulate_resize(size(px(182.), px(330.)));
    cx.simulate_accessibility_activation();
    cx.update(|w, a| {
        w.activate_window();
        ribbon.update(a, |r, cx| assert!(r.set_minimized(true, w, cx)));
    });
    draw(cx, 0);
    let open = |cx: &mut VisualTestContext| {
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| assert!(r.open_temporary_body("a".into(), w, cx)))
        })
    };
    let y = |cx: &mut VisualTestContext| cx.update(|_, a| ribbon.read(a).transitions.popup_y());
    open(cx);
    draw(cx, 0);
    assert_eq!(y(cx), -12.);
    draw(cx, 90);
    assert_eq!(y(cx), -1.5);
    let (hit, first) = cx.update(|w, a| {
        let r = ribbon.read(a);
        assert!(r.handles[&Target::Placement("a-0".into())].is_focused(w));
        assert!(w.debug_a11y_tree_json().unwrap().contains("Group a"));
        (
            r.scroll_state().body.bounds.center(),
            r.temporary_epoch().unwrap(),
        )
    });
    cx.simulate_keystrokes("escape");
    draw(cx, 0);
    assert_eq!(y(cx), -1.5);
    draw(cx, 45);
    let interrupted = y(cx);
    assert!(interrupted < -1.5 && interrupted > -12.);
    cx.update(|w, a| {
        let r = ribbon.read(a);
        assert!(r.transitions.closing() && !r.is_temporary_body_open());
        assert!(r.handles[&Target::Tab("a".into())].is_focused(w));
        let tree = w.debug_a11y_tree_json().unwrap();
        assert!(
            !tree.contains("Group a")
                && !tree.contains("Scroll ribbon forward")
                && !tree.contains("Edit"),
            "{tree}"
        );
        assert!(!Ribbon::activate_placement(&ribbon, "a-0".into(), w, a));
    });
    cx.simulate_click(hit, Default::default());
    assert!(log.borrow().is_empty());
    open(cx);
    draw(cx, 0);
    assert_eq!(y(cx), interrupted);
    draw(cx, 135);
    cx.update(|_, a| assert_ne!(ribbon.read(a).temporary_epoch().unwrap(), first));
    draw(cx, 45);
    assert_eq!(y(cx), 0.);
    cx.simulate_keystrokes("escape");
    draw(cx, 180);
    let settled = cx.update(|_, a| {
        let r = ribbon.read(a);
        assert!(!r.transitions.active() && !r.is_temporary_body_open());
        r.diagnostics().unwrap()
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    cx.update(|_, a| assert_eq!(ribbon.read(a).diagnostics().unwrap(), settled));
}
