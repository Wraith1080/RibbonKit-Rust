use super::*;
use crate::RibbonOptions;
use gpui::{
    MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, prelude::*,
    px, size,
};
use ribbonkit_core::{
    Command, CommandKind, Group, GroupReduction, Menu, MenuRow, Placement, RibbonDraft, Tab, Update,
};
use std::{cell::Cell, rc::Rc};

fn session() -> RibbonSession {
    let mut tab = Tab::new("home", "Home");
    let mut group = Group::new("tools", "Tools");
    group.reduction = GroupReduction::Collapse;
    let mut list = Menu::new((1..=40).map(|n| MenuRow::command(format!("row{n}"), "run").into()));
    let mut heading = ribbonkit_core::Label::new("Document sections");
    heading.localization_key = Some("sections.heading".into());
    list.heading = Some(heading);
    group.items = vec![
        Placement::drop_down("list", "Select section", list),
        Placement::drop_down(
            "other",
            "Other menu",
            Menu::new([
                MenuRow::command("other.row", "run").into(),
                MenuRow::command("toggle.row", "toggle").into(),
            ]),
        ),
        Placement::drop_down("empty", "Empty", Menu::new([])),
    ];
    tab.groups.push(group);
    let mut session = RibbonSession::new(
        RibbonDraft {
            fields: Vec::new(),
            tabs: vec![tab],
            commands: vec![
                Command::new("run", "Run", CommandKind::Action),
                Command::new("toggle", "Toggle", CommandKind::Toggle),
            ],
        }
        .build()
        .unwrap(),
    );
    session
        .apply([
            Update::Enabled(Target::Placement("row2".into()), false),
            Update::Visible(Target::Placement("row3".into()), false),
        ])
        .unwrap();
    session
}
fn options() -> RibbonOptions {
    RibbonOptions::try_new("menus", "Menus")
        .unwrap()
        .reduce_motion(true)
        .minimizable(true)
        .diagnostics(true)
}
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, a| w.draw(a).clear(a));
}

#[test]
fn pointer_opens_once_clamps_and_rejects_a_disabled_or_stale_release() {
    let mut app = TestAppContext::single();
    let count = Rc::new(Cell::new(0));
    let sink = count.clone();
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(session(), options(), w, cx, move |_, _, _| {
            sink.set(sink.get() + 1)
        })
    });
    cx.simulate_resize(size(px(520.), px(238.)));
    draw(cx);
    let opener = cx.update(|w, a| {
        r.update(a, |r, cx| {
            assert!(!r.open_menu(&"empty".into(), w, cx));
            let top = r
                .options
                .theme
                .metrics()
                .frame(&r.view.layout, r.view.layout.body.width)
                .row
                .top;
            r.body
                .anchor(r.view.layout.groups[0].items[0].target, top, false)
                .center()
        })
    });
    for n in 0..3 {
        cx.simulate_mouse_down(opener, MouseButton::Left, Default::default());
        draw(cx);
        let hit = cx.update(|w, a| {
            let r = r.read(a);
            assert_eq!(
                r.open_menu_id().is_some(),
                n != 1,
                "press {n} point {opener:?} focus {:?}",
                r.focused_target(w)
            );
            if n == 1 {
                return opener;
            }
            assert_eq!(r.focused_target(w), Some(Target::Placement("row1".into())));
            let f = r.surfaces.menus.first().unwrap().frame.as_ref().unwrap();
            assert_eq!(r.hit_surface(opener), Hit::Menu(0));
            assert_eq!(
                r.hit_surface(f.card.origin + point(px(2.), px(2.))),
                Hit::Menu(0)
            );
            assert_eq!(r.hit_surface(point(px(519.), px(230.))), Hit::Outside);
            f.card.origin + point(px(20.), px(f.layout.viewport.top + 10.))
        });
        cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
        draw(cx);
        assert_eq!(count.get(), 0);
        if n == 2 {
            for dy in [-2000., 2000.] {
                cx.simulate_event(ScrollEvent {
                    position: hit,
                    delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                    ..Default::default()
                });
                draw(cx);
                cx.update(|_, a| {
                    let menu = r.read(a).surfaces.menus.first().unwrap();
                    let l = &menu.frame.as_ref().unwrap().layout;
                    assert_eq!(
                        menu.offset,
                        if dy < 0. {
                            l.extent - l.viewport.height
                        } else {
                            0.
                        }
                    );
                });
            }
            cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
            cx.update(|w, a| {
                r.update(a, |r, cx| {
                    assert!(r.surfaces.menus.first().unwrap().gesture.is_some());
                    r.apply(
                        [Update::Enabled(Target::Placement("list".into()), false)],
                        w,
                        cx,
                    )
                    .unwrap();
                    assert!(r.open_menu_id().is_none());
                })
            });
            cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
            assert_eq!(count.get(), 0);
        }
    }
}

#[test]
fn menu_heading_keeps_its_name_and_position_without_taking_row_focus() {
    let mut app = TestAppContext::single();
    let key = Target::Placement("list".into());
    let resources = crate::RibbonResources::new("id-ID")
        .text("sections.heading", "Bagian dokumen")
        .accessible_name(key.clone(), "Pilih bagian");
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(
            session(),
            options().resources(resources),
            w,
            cx,
            |_, _, _| panic!("heading invoked a command"),
        )
    });
    cx.simulate_resize(size(px(510.), px(320.)));
    draw(cx);
    cx.update(|w, a| r.update(a, |r, cx| assert!(r.open_menu(&"list".into(), w, cx))));
    draw(cx);
    let (heading, hit) = cx.update(|_, a| {
        let r = r.read(a);
        let frame = r.surfaces.menus.first().unwrap().frame.as_ref().unwrap();
        assert_eq!(r.view.nodes[&key].name.as_str(), "Pilih bagian");
        assert_eq!(frame.nodes.rows[&key].name.as_str(), "Bagian dokumen");
        let rect = frame.layout.heading.unwrap();
        (
            rect,
            frame.card.origin + point(px(rect.start + 8.), px(rect.top + rect.height / 2.)),
        )
    });
    cx.simulate_keystrokes("end");
    draw(cx);
    cx.simulate_click(hit, Default::default());
    draw(cx);
    cx.update(|w, a| {
        let r = r.read(a);
        let menu = r.surfaces.menus.first().unwrap();
        let layout = &menu.frame.as_ref().unwrap().layout;
        assert_eq!(layout.heading, Some(heading));
        assert_eq!(menu.offset, layout.extent - layout.viewport.height);
        assert_eq!(r.focused_target(w), Some(Target::Placement("row40".into())));
    });
}

#[test]
fn pan_thumb_and_wheel_do_not_choose_a_row_or_remeasure_the_list() {
    let mut app = TestAppContext::single();
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(session(), options(), w, cx, |_, _, _| {
            panic!("drag activated a row")
        })
    });
    cx.simulate_resize(size(px(510.), px(320.)));
    draw(cx);
    cx.update(|w, a| r.update(a, |r, cx| assert!(r.open_menu(&"list".into(), w, cx))));
    draw(cx);
    let (hit, thumb, requests) = cx.update(|_, a| {
        let r = r.read(a);
        let frame = r.surfaces.menus.first().unwrap().frame.as_ref().unwrap();
        let bar = frame.layout.scrollbar.unwrap();
        let point_at = |x, y| frame.card.origin + point(px(x), px(y));
        (
            point_at(30., bar.top + 12.),
            point_at(bar.start + bar.width / 2., bar.top + 4.),
            r.diagnostics().unwrap().requests,
        )
    });
    for (start, dy) in [(hit, -9.), (thumb, 230.)] {
        let end = start + point(px(0.), px(dy));
        cx.simulate_mouse_down(start, MouseButton::Left, Default::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
        draw(cx);
        cx.update(|_, a| {
            let menu = r.read(a).surfaces.menus.first().unwrap();
            let l = &menu.frame.as_ref().unwrap().layout;
            assert_eq!(
                menu.offset,
                if dy < 0. {
                    9.
                } else {
                    l.extent - l.viewport.height
                }
            );
        });
    }
    cx.simulate_event(ScrollEvent {
        position: hit,
        delta: ScrollDelta::Lines(point(0., 1.)),
        ..Default::default()
    });
    draw(cx);
    cx.update(|_, a| {
        let r = r.read(a);
        let m = r.surfaces.menus.first().unwrap();
        let l = &m.frame.as_ref().unwrap().layout;
        assert!(m.offset < l.extent - l.viewport.height);
        assert_eq!(r.diagnostics().unwrap().requests, requests);
    });
}

#[test]
fn keyboard_cycles_skips_reveals_and_repeated_openings_settle() {
    let mut app = TestAppContext::single();
    let (r, cx) =
        app.add_window_view(|w, cx| Ribbon::new(session(), options(), w, cx, |_, _, _| panic!()));
    cx.simulate_resize(size(px(510.), px(260.)));
    draw(cx);
    cx.update(|w, a| assert!(Ribbon::focus_placement(&r, "list".into(), w, a)));
    for (key, expected) in [
        ("up", "row40"),
        ("home", "row1"),
        ("down", "row4"),
        ("shift-tab", "row1"),
        ("tab", "row4"),
        ("end", "row40"),
        ("down", "row1"),
        ("escape", "list"),
    ] {
        cx.simulate_keystrokes(key);
        draw(cx);
        cx.update(|w, a| {
            let r = r.read(a);
            if key == "escape" {
                assert!(r.open_menu_id().is_none());
                return;
            }
            let m = r.surfaces.menus.first().unwrap();
            let i = m.index(w).unwrap();
            assert_eq!(m.rows[i].0.as_str(), expected);
            assert_eq!(m.offset > 0., expected == "row40");
        });
    }
    let before = cx.update(|_, a| r.read(a).diagnostics().unwrap());
    for _ in 0..20 {
        cx.simulate_keystrokes("f4");
        draw(cx);
        cx.update(|_, a| assert!(r.read(a).open_menu_id().is_some()));
        cx.simulate_keystrokes("escape");
        draw(cx);
    }
    let after = cx.update(|w, a| {
        let r = r.read(a);
        assert!(r.surfaces.menus.is_empty());
        assert_eq!(r.focused_target(w), Some(Target::Placement("list".into())));
        r.diagnostics().unwrap()
    });
    assert_eq!(
        (after.handles, after.entries, after.motion_requests),
        (before.handles, before.entries, before.motion_requests)
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    cx.update(|_, a| assert_eq!(after, r.read(a).diagnostics().unwrap()));
}

#[test]
fn toggle_stays_open_and_disappearing_owner_repairs_focus() {
    let mut app = TestAppContext::single();
    let count = Rc::new(Cell::new(0));
    let sink = count.clone();
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(session(), options(), w, cx, move |a, _, _| {
            assert_eq!(a.placement.as_str(), "toggle.row");
            sink.set(sink.get() + 1);
        })
    });
    cx.simulate_resize(size(px(510.), px(360.)));
    draw(cx);
    cx.update(|w, a| {
        r.update(a, |r, cx| assert!(r.open_menu(&"other".into(), w, cx)));
        w.draw(a).clear(a);
        for checked in [true, false] {
            assert!(Ribbon::activate_placement(&r, "toggle.row".into(), w, a));
            assert_eq!(
                r.read(a)
                    .session
                    .placement_state(&"toggle.row".into())
                    .unwrap()
                    .checked,
                Some(checked)
            );
            assert_eq!(r.read(a).open_menu_id(), Some(&"other".into()));
        }
        assert_eq!(count.get(), 2);
        r.update(a, |r, cx| {
            r.apply(
                [Update::Visible(
                    Target::Placement("other.row".into()),
                    false,
                )],
                w,
                cx,
            )
            .unwrap();
            assert_eq!(
                r.focused_target(w),
                Some(Target::Placement("toggle.row".into()))
            );
            r.apply(
                [Update::Visible(
                    Target::Placement("toggle.row".into()),
                    false,
                )],
                w,
                cx,
            )
            .unwrap();
            assert!(r.open_menu_id().is_none());
            assert_eq!(r.focused_target(w), Some(Target::Placement("list".into())));
        });
    });
}

#[test]
fn temporary_group_escape_and_reentrant_command_keep_only_the_current_chain() {
    let mut app = TestAppContext::single();
    let (r, cx) = app.add_window_view(|w, cx: &mut Context<Ribbon>| {
        let owner = cx.weak_entity();
        Ribbon::new(session(), options(), w, cx, move |a, w, app| {
            owner
                .update(app, |r, cx| {
                    assert!(r.is_temporary_body_open() && r.open_group_id().is_some());
                    if a.placement.as_str() == "row1" {
                        assert!(r.open_menu(&"other".into(), w, cx));
                    }
                })
                .unwrap();
        })
    });
    cx.simulate_resize(size(px(175.), px(520.)));
    draw(cx);
    cx.update(|w, a| {
        r.update(a, |r, cx| {
            r.set_minimized(true, w, cx);
            assert!(r.open_temporary_body("home".into(), w, cx));
            assert!(r.open_group(&"tools".into(), w, cx));
            assert!(r.open_menu(&"list".into(), w, cx));
        })
    });
    draw(cx);
    cx.simulate_keystrokes("escape");
    draw(cx);
    cx.update(|w, a| {
        assert_eq!(
            r.read(a).focused_target(w),
            Some(Target::Placement("list".into()))
        );
        assert!(r.read(a).open_group_id().is_some());
    });
    cx.simulate_keystrokes("down");
    draw(cx);
    let point = cx.update(|_, a| {
        let menu = r.read(a).surfaces.menus.first().unwrap();
        let f = menu.frame.as_ref().unwrap();
        f.card.origin + point(px(25.), px(f.layout.viewport.top + 12.))
    });
    cx.simulate_click(point, Default::default());
    draw(cx);
    cx.update(|_, a| assert_eq!(r.read(a).open_menu_id(), Some(&"other".into())));
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    draw(cx);
    cx.update(|w, a| {
        let r = r.read(a);
        assert!(
            !r.is_temporary_body_open()
                && r.open_group_id().is_none()
                && r.open_menu_id().is_none()
        );
        assert_eq!(r.focused_target(w), Some(Target::Tab("home".into())));
    });
}

fn branches() -> RibbonSession {
    let mut tab = Tab::new("home", "Home");
    tab.groups.push(Group::new("tools", "Tools"));
    let mut draft = RibbonDraft {
        fields: Vec::new(),
        tabs: vec![tab],
        commands: vec![Command::new("run", "Run", CommandKind::Action)],
    };
    let mut list = Menu::new([
        MenuRow::branch(
            "special",
            "Special",
            Menu::new([
                MenuRow::branch(
                    "format",
                    "Format",
                    Menu::new([MenuRow::command("rich", "run").into()]),
                )
                .into(),
                MenuRow::command("disabled", "run").into(),
                MenuRow::command("last", "run").into(),
            ]),
        )
        .into(),
        MenuRow::branch(
            "picture",
            "As picture",
            Menu::new([MenuRow::command("image", "run").into()]),
        )
        .into(),
    ]);
    list.entries
        .extend((0..30).map(|i| MenuRow::command(format!("extra{i}"), "run").into()));
    draft.tabs[0].groups[0].items = vec![
        Placement::drop_down("paste", "Paste", list),
        Placement::new("after", "run"),
    ];
    let mut session = RibbonSession::new(draft.build().unwrap());
    session
        .apply([Update::Enabled(Target::Placement("disabled".into()), false)])
        .unwrap();
    session
}

#[test]
fn branch_keys_are_logical_and_return_to_each_owner_in_both_directions() {
    use ribbonkit_themes::Direction::*;
    for (direction, enter, back) in [(Ltr, "right", "left"), (Rtl, "left", "right")] {
        let mut app = TestAppContext::single();
        let (r, cx) = app.add_window_view(|w, cx| {
            Ribbon::new(
                branches(),
                options().direction(direction),
                w,
                cx,
                |_, _, _| panic!("branch fired"),
            )
        });
        cx.simulate_resize(size(px(840.), px(430.)));
        draw(cx);
        cx.update(|w, a| r.update(a, |r, cx| assert!(r.open_menu(&"paste".into(), w, cx))));
        draw(cx);
        for (key, n, id) in [
            (enter, 2, "format"),
            ("down", 2, "last"),
            ("tab", 2, "format"),
            ("enter", 3, "rich"),
            (back, 2, "format"),
            (enter, 3, "rich"),
            ("escape", 2, "format"),
            ("escape", 1, "special"),
            ("escape", 0, "paste"),
        ] {
            cx.simulate_keystrokes(key);
            if key == "enter" {
                cx.simulate_event(gpui::KeyUpEvent {
                    keystroke: gpui::Keystroke::parse(key).unwrap(),
                });
            }
            draw(cx);
            cx.update(|w, a| {
                let view = r.read(a);
                assert_eq!(view.menu_path().len(), n, "{direction:?} {key} {id}");
                assert_eq!(view.focused_target(w), Some(Target::Placement(id.into())));
            });
        }
        cx.update(|w, a| {
            r.update(a, |r, cx| {
                for id in ["paste", "special", "format"] {
                    assert!(r.open_menu(&id.into(), w, cx));
                }
            })
        });
        draw(cx);
        cx.simulate_keystrokes("tab");
        draw(cx);
        cx.update(|w, a| {
            let view = r.read(a);
            assert_eq!(view.menu_path().len(), 0);
            assert_ne!(
                view.focused_target(w),
                Some(Target::Placement("rich".into()))
            );
        });
    }
}

#[test]
fn branch_parent_padding_and_clipped_owner_retire_only_descendants() {
    let mut app = TestAppContext::single();
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(branches(), options(), w, cx, |_, _, _| {
            panic!("click leaked")
        })
    });
    cx.simulate_resize(size(px(910.), px(430.)));
    draw(cx);
    cx.update(|w, a| {
        r.update(a, |r, cx| {
            for id in ["paste", "special", "format"] {
                assert!(r.open_menu(&id.into(), w, cx));
            }
        })
    });
    draw(cx);
    let (padding, child, hit, route) = cx.update(|_, a| {
        let view = r.read(a);
        let frame = |i: usize| view.surfaces.menus[i].frame.as_ref().unwrap();
        (
            frame(1).card.origin + point(px(3.), px(12.)),
            frame(2).card.center(),
            frame(0).card.origin + point(px(20.), px(28.)),
            view.row_route(&"rich".into()).unwrap(),
        )
    });
    cx.simulate_mouse_move(child, None, Default::default());
    cx.simulate_mouse_move(padding, None, Default::default());
    draw(cx);
    cx.update(|_, a| assert_eq!(r.read(a).menu_path().len(), 3));
    cx.simulate_mouse_down(padding, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(padding, MouseButton::Left, Default::default());
    draw(cx);
    cx.update(|w, a| {
        assert_eq!(r.read(a).menu_path().len(), 2);
        assert_eq!(
            r.read(a).focused_target(w),
            Some(Target::Placement("format".into()))
        );
        r.update(a, |r, cx| assert!(r.open_menu(&"format".into(), w, cx)));
        assert!(!Ribbon::invoke_row(
            &r.downgrade(),
            route,
            &"rich".into(),
            false,
            w,
            a
        ));
    });
    draw(cx);
    for (dy, depth) in [(9., 3), (80., 1)] {
        cx.simulate_event(ScrollEvent {
            position: hit,
            delta: ScrollDelta::Pixels(point(px(0.), px(-dy))),
            ..Default::default()
        });
        draw(cx);
        cx.update(|w, a| {
            let view = r.read(a);
            assert_eq!(view.menu_path().len(), depth);
            if depth == 3 {
                let child = view.surfaces.menus[1].frame.as_ref().unwrap();
                assert_eq!(child.anchor.size.height, px(23.));
            } else {
                assert!(!Ribbon::activate_placement(&r, "rich".into(), w, a));
            }
        });
    }
}

#[test]
fn branch_slots_fall_back_and_remain_part_of_the_row() {
    use crate::{MenuFace, RibbonResources};
    use ribbonkit_core::{Label, LogicalLength, MenuEntry, MenuSlot};
    let mut tab = Tab::new("home", "Home");
    let mut tools = Group::new("tools", "Tools");
    let row = |key: &str| {
        let mut row = MenuRow::command(key, "run");
        row.help = Some(Label::new("Preview help"));
        row.slot = Some(MenuSlot {
            key: key.into(),
            width: LogicalLength::new(48.).unwrap(),
            height: LogicalLength::new(800.).unwrap(),
        });
        row.into()
    };
    let section = |id: &str| MenuEntry::Section {
        id: id.into(),
        label: Label::new(id),
    };
    let menu = Menu::new([
        section("First"),
        row("colors"),
        section("Second"),
        row("absent"),
    ]);
    tools
        .items
        .push(Placement::drop_down("paste", "Paste", menu));
    tab.groups.push(tools);
    let d = RibbonDraft {
        fields: Vec::new(),
        tabs: vec![tab],
        commands: vec![Command::new("run", "Apply", CommandKind::Action)],
    };
    let resources = RibbonResources::new("en-US").menu_slot(
        "colors",
        MenuFace::Swatches(vec![ribbonkit_themes::Rgb(0, 90, 180)]),
    );
    let clicks = Rc::new(Cell::new(0));
    let count = clicks.clone();
    let mut app = TestAppContext::single();
    let (r, cx) = app.add_window_view(|w, cx| {
        Ribbon::new(
            RibbonSession::new(d.build().unwrap()),
            options().resources(resources),
            w,
            cx,
            move |event, _, _| {
                assert_eq!(event.placement.as_str(), "colors");
                count.set(count.get() + 1);
            },
        )
    });
    cx.simulate_accessibility_activation();
    cx.simulate_resize(size(px(660.), px(520.)));
    draw(cx);
    cx.update(|w, a| r.update(a, |r, cx| assert!(r.open_menu(&"paste".into(), w, cx))));
    draw(cx);
    let hit = cx.update(|w, a| {
        let view = r.read(a);
        let tree = w.debug_a11y_tree_json().unwrap();
        assert!(tree.contains("First") && tree.contains("Second"), "{tree}");
        let m = &view.surfaces.menus[0];
        assert_eq!(m.rows.len(), 2);
        let f = m.frame.as_ref().unwrap();
        let l = &f.layout;
        let slot = l.lines[1].slot.unwrap();
        assert_eq!(slot.height, view.options.theme.metrics().menu().rich_icon);
        assert!(l.lines[3].slot.is_none());
        assert!(l.lines[1].title.unwrap().start > l.lines[3].title.unwrap().start);
        f.card.origin
            + point(
                px(l.viewport.start + slot.start + 8.),
                px(l.viewport.top + slot.top + 8.),
            )
    });
    cx.simulate_click(hit, Default::default());
    draw(cx);
    assert_eq!(clicks.get(), 1);
    cx.update(|_, a| assert!(r.read(a).open_menu_id().is_none()));
}
