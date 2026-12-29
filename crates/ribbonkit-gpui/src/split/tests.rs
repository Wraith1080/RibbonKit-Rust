use super::*;
use crate::{RibbonOptions, RibbonResources};
use gpui::{MouseButton, TestAppContext, VisualTestContext, px, size};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, GroupReduction, Menu, MenuRow,
    Placement, ReducedSizes, RibbonDraft, RibbonSession, Tab, Update,
};
use std::{cell::Cell, rc::Rc};

fn session() -> RibbonSession {
    let mut group = Group::new("tools", "Tools");
    group.layout = GroupLayout::Columns;
    group.reduction = GroupReduction::ResizeThenCollapse;
    let mut primary = Placement::split_with_layout(
        "split",
        "toggle",
        Menu::new([
            MenuRow::command("first", "run").into(),
            MenuRow::command("last", "run").into(),
        ]),
        SplitLayout::Vertical,
    );
    primary.large_icon = Some("missing".into());
    primary.reduced_sizes = ReducedSizes::One(ControlSize::Medium);
    let mut neighbor = Placement::new("neighbor", "run");
    neighbor.size = ControlSize::Medium;
    group.items = vec![primary, neighbor];
    let mut tab = Tab::new("home", "Home");
    tab.groups.push(group);
    RibbonSession::new(
        RibbonDraft {
            fields: Vec::new(),
            tabs: vec![tab],
            commands: vec![
                Command::new("toggle", "Show guides", CommandKind::Toggle),
                Command::new("run", "Another command", CommandKind::Action),
            ],
        }
        .build()
        .unwrap(),
    )
}

fn options() -> RibbonOptions {
    RibbonOptions::try_new("editor", "Editor")
        .unwrap()
        .resources(RibbonResources::new("en-US").split_arrow_name("split", "Guide options"))
        .reduce_motion(true)
        .diagnostics(true)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, a| w.draw(a).clear(a));
}

#[test]
fn crossing_the_seam_or_disabling_during_hold_cancels_the_primary_in_both_directions() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut app = TestAppContext::single();
        let clicks = Rc::new(Cell::new(0));
        let sink = clicks.clone();
        let (ribbon, cx) = app.add_window_view(|w, cx| {
            Ribbon::new(
                session(),
                options().direction(direction),
                w,
                cx,
                move |_, _, _| sink.set(sink.get() + 1),
            )
        });
        cx.simulate_resize(size(px(600.), px(360.)));
        draw(cx);
        let (primary, arrow) = cx.update(|_, a| {
            let r = ribbon.read(a);
            let top = r
                .options
                .theme
                .metrics()
                .frame(&r.view.layout, r.view.layout.body.width)
                .row
                .top;
            let item = &r.view.layout.groups[0].items[0];
            let ItemParts::Split {
                primary,
                arrow,
                layout,
                ..
            } = item.parts
            else {
                panic!()
            };
            assert_eq!(layout, SplitLayout::Horizontal);
            assert!(item.icon.is_none());
            let hit = |rect| {
                r.body
                    .anchor(rect, top, direction == Direction::Rtl)
                    .center()
            };
            (hit(primary), hit(arrow))
        });
        let button = MouseButton::Left;
        for end in [arrow, primary] {
            cx.simulate_mouse_down(primary, button, Default::default());
            cx.update(|_, a| assert!(ribbon.read(a).press.is_some()));
            cx.simulate_mouse_move(arrow, button, Default::default());
            cx.update(|_, a| assert!(ribbon.read(a).press.is_none()));
            cx.simulate_mouse_up(end, button, Default::default());
            draw(cx);
            cx.update(|_, a| assert!(ribbon.read(a).open_menu_id().is_none()));
        }
        cx.simulate_mouse_down(primary, button, Default::default());
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.press.is_some());
                r.apply(
                    [Update::Enabled(Target::Command("toggle".into()), false)],
                    w,
                    cx,
                )
                .unwrap();
                assert!(r.press.is_none());
                assert_eq!(r.focused_split_part(w), Some(SplitPart::Arrow));
            })
        });
        cx.simulate_mouse_up(primary, button, Default::default());
        draw(cx);
        cx.simulate_mouse_down(arrow, button, Default::default());
        draw(cx);
        cx.update(|_, a| assert_eq!(ribbon.read(a).open_menu_id(), Some(&"split".into())));
        cx.simulate_mouse_up(primary, button, Default::default());
        assert_eq!(clicks.get(), 0);
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                r.apply(
                    [Update::Enabled(Target::Command("toggle".into()), true)],
                    w,
                    cx,
                )
                .unwrap();
            })
        });
        draw(cx);
        cx.simulate_mouse_down(primary, button, Default::default());
        cx.simulate_mouse_up(primary, button, Default::default());
        draw(cx);
        assert_eq!(clicks.get(), 1);
        cx.update(|_, a| assert!(ribbon.read(a).open_menu_id().is_none()));
    }
}

#[test]
fn disabling_the_split_closes_its_menu_and_blocks_both_parts() {
    let mut app = TestAppContext::single();
    let (entity, cx) =
        app.add_window_view(|w, cx| Ribbon::new(session(), options(), w, cx, |_, _, _| panic!()));
    cx.simulate_resize(size(px(600.), px(360.)));
    draw(cx);
    let id = "split".into();
    cx.update(|w, a| entity.update(a, |r, cx| assert!(r.open_menu(&id, w, cx))));
    draw(cx);
    cx.update(|w, a| {
        entity.update(a, |r, cx| {
            let target = Target::Placement(id.clone());
            r.apply([Update::Enabled(target.clone(), false)], w, cx)
                .unwrap();
            assert_eq!(r.open_menu_id(), None);
            assert!(!r.open_menu(&id, w, cx));
            assert!(r.part_handle(&target, false).is_none());
            assert!(r.part_handle(&target, true).is_none());
        });
        assert!(!Ribbon::activate_placement(&entity, id.clone(), w, a));
        assert!(!Ribbon::focus_placement(&entity, id, w, a));
    });
}

#[test]
fn eligible_parts_route_independently_and_an_empty_menu_retires_its_focus() {
    let mut app = TestAppContext::single();
    let (entity, cx) =
        app.add_window_view(|w, cx| Ribbon::new(session(), options(), w, cx, |_, _, _| {}));
    cx.simulate_resize(size(px(600.), px(360.)));
    let target = Target::Placement("split".into());
    draw(cx);
    for (primary, arrow) in [(true, true), (true, false), (false, true), (false, false)] {
        cx.update(|w, a| {
            entity.update(a, |r, cx| {
                r.apply(
                    [
                        Update::Enabled(Target::Command("toggle".into()), primary),
                        Update::Visible(Target::Command("run".into()), arrow),
                    ],
                    w,
                    cx,
                )
                .unwrap();
                assert_eq!(r.part_handle(&target, false).is_some(), primary);
                assert_eq!(r.part_handle(&target, true).is_some(), arrow);
                assert_eq!(r.arrows.len(), usize::from(primary && arrow));
                assert!(r.open_menu_id().is_none());
                if primary && !arrow {
                    assert_eq!(r.focused_split_part(w), Some(SplitPart::Primary));
                }
            });
            assert_eq!(
                Ribbon::focus_placement(&entity, "split".into(), w, a),
                primary || arrow
            );
            assert_eq!(
                Ribbon::activate_placement(&entity, "split".into(), w, a),
                primary
            );
            entity.update(a, |r, cx| {
                assert_eq!(r.open_menu(&"split".into(), w, cx), arrow)
            });
        });
        draw(cx);
    }
}

#[test]
fn resizing_keeps_one_tab_stop_and_repairs_explicit_arrow_focus_on_collapse() {
    let mut app = TestAppContext::single();
    let (entity, cx) =
        app.add_window_view(|w, cx| Ribbon::new(session(), options(), w, cx, |_, _, _| panic!()));
    cx.simulate_accessibility_activation();
    let resize = |cx: &mut VisualTestContext, width| {
        cx.simulate_resize(size(px(width), px(400.)));
        draw(cx);
    };
    resize(cx, 600.);
    let target = Target::Placement("split".into());
    let (widths, before) = cx.update(|w, a| {
        assert!(Ribbon::focus_placement(&entity, "split".into(), w, a));
        w.focus_next(a);
        let r = entity.read(a);
        assert_eq!(
            r.focused_target(w),
            Some(Target::Placement("neighbor".into()))
        );
        w.focus(&r.arrows[&target].clone(), a);
        let r = entity.read(a);
        (
            r.inline_widths().unwrap().collect::<Vec<_>>(),
            r.diagnostics().unwrap(),
        )
    });
    assert!(widths.len() >= 3, "{widths:?}");
    for _ in 0..3 {
        for width in [widths[1].ceil(), 600.] {
            resize(cx, width);
            cx.update(|w, a| {
                let r = entity.read(a);
                assert_eq!(r.focused_split_part(w), Some(SplitPart::Arrow));
                assert_eq!(r.diagnostics().unwrap().handles, before.handles);
                assert_eq!(r.diagnostics().unwrap().requests, before.requests);
                let tree = w.debug_a11y_tree_json().unwrap();
                assert_eq!(tree.matches("Guide options").count(), 1, "{tree}");
            });
        }
    }
    resize(cx, widths.last().unwrap().ceil());
    cx.update(|w, a| {
        let r = entity.read(a);
        assert_eq!(r.focused_target(w), Some(Target::Group("tools".into())));
        assert!(r.arrows.is_empty());
    });
    resize(cx, 600.);
    cx.update(|w, a| {
        let r = entity.read(a);
        assert_eq!(r.focused_target(w), Some(target));
        assert_eq!(r.diagnostics().unwrap().handles, before.handles);
    });
    // Full size has no neighbor above. After reduction the next row takes Down.
    cx.simulate_keystrokes("up");
    draw(cx);
    cx.update(|w, a| {
        assert_eq!(
            entity.read(a).focused_target(w),
            Some(Target::Placement("last".into()))
        )
    });
    cx.simulate_keystrokes("escape");
    resize(cx, widths[1].ceil());
    cx.simulate_keystrokes("down");
    draw(cx);
    cx.update(|w, a| {
        assert_eq!(
            entity.read(a).focused_target(w),
            Some(Target::Placement("neighbor".into()))
        )
    });
}
