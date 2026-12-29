//! A separate GPUI consumer using only the published surface.
use gpui::{
    App, Context, Entity, KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext,
    Window, div, prelude::*,
};
use ribbonkit_core::{
    Activation, Command, CommandHost, CommandId, CommandKind, ControlSize, Group, GroupLayout,
    Launcher, Placement, RibbonDefinition, RibbonDraft, RibbonSession, Tab, Target, Update,
};
use ribbonkit_gpui::{MinimizedChanged, Ribbon, RibbonOptions, RibbonResources, SelectionChanged};
use ribbonkit_themes::{Direction, Office2024};
use std::sync::Arc;

fn definition() -> Arc<RibbonDefinition> {
    let mut bold = Command::new("format.bold", "Bold", CommandKind::Toggle);
    bold.label.localization_key = Some("commands.bold".into());
    let paste = Command::new("edit.paste", "Paste", CommandKind::Action);
    let mut large = Placement::new("bold.primary", bold.id.clone());
    large.icon = Some("bold".into());
    let mut small = Placement::new("bold.favorite", bold.id.clone());
    small.size = ControlSize::Small;
    small.icon = Some("bold".into());
    let mut medium = Placement::new("paste.favorite", paste.id.clone());
    medium.size = ControlSize::Medium;
    medium.icon = Some("paste".into());
    let mut font = Group::new("group.font", "Font");
    font.layout = GroupLayout::Columns;
    font.items = vec![large, small, medium];
    let mut launcher = Launcher::new("font.launcher", "More font options");
    launcher.visible = true;
    font.launcher = Some(launcher);
    let mut home = Tab::new("tab.home", "Home");
    home.groups.push(font);
    Arc::new(
        RibbonDraft {
            fields: Vec::new(),
            commands: vec![bold, paste],
            tabs: vec![home, Tab::new("tab.view", "View")],
        }
        .build()
        .unwrap(),
    )
}

struct Editor {
    ribbon: Entity<Ribbon>,
    selections: Vec<SelectionChanged>,
    minimizations: Vec<bool>,
    clicks: Vec<String>,
    binding: &'static str,
    executions: Vec<&'static str>,
}

impl Editor {
    fn new(definition: Arc<RibbonDefinition>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = RibbonOptions::try_new("editor", "Document commands")
            .unwrap()
            .theme(Office2024::default().resolve())
            .diagnostics(true)
            .direction(Direction::Ltr)
            .resources(
                RibbonResources::new("en-US")
                    .icon("bold", "editor/bold.svg")
                    .icon("paste", "editor/paste.svg"),
            )
            .fallback_focus(cx.focus_handle());
        let editor = cx.weak_entity();
        let ribbon = cx.new(|cx| {
            Ribbon::new(
                RibbonSession::new(definition),
                options,
                window,
                cx,
                move |activation, window, app| {
                    let _ = editor.update(app, |editor, cx| {
                        activation.deliver(&mut Host { editor, window, cx });
                        cx.notify();
                    });
                },
            )
        });
        cx.subscribe(&ribbon, |this, _, event: &SelectionChanged, _| {
            this.selections.push(event.clone());
        })
        .detach();
        cx.subscribe(&ribbon, |this, _, event: &MinimizedChanged, _| {
            this.minimizations.push(event.minimized);
        })
        .detach();
        Self {
            ribbon,
            selections: Vec::new(),
            minimizations: Vec::new(),
            clicks: Vec::new(),
            binding: "original",
            executions: Vec::new(),
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.ribbon.clone())
    }
}

struct Host<'a> {
    editor: &'a mut Editor,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl CommandHost for Host<'_> {
    type Binding = &'static str;

    fn on_click(&mut self, activation: &Activation) {
        self.editor.clicks.push(activation.placement.to_string());
        if activation.checked == Some(true) {
            self.editor.binding = "replacement";
            self.editor.ribbon.update(self.cx, |r, cx| {
                assert_eq!(
                    r.session()
                        .placement_state(&"bold.favorite".into())
                        .unwrap()
                        .checked,
                    Some(true)
                );
                assert!(
                    r.apply(
                        [Update::Enabled(Target::Command("edit.paste".into()), false)],
                        self.window,
                        cx
                    )
                    .unwrap()
                );
            });
        }
    }

    fn resolve(&self, _: &CommandId) -> Option<Self::Binding> {
        Some(self.editor.binding)
    }
    fn can_execute(&self, _: &Self::Binding) -> bool {
        true
    }
    fn execute(&mut self, binding: Self::Binding) {
        self.editor.executions.push(binding);
    }
}

fn edge(cx: &mut VisualTestContext, key: &'static str, down: bool) {
    let keystroke = Keystroke::parse(key).unwrap();
    if down {
        cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
    } else {
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

fn focus_first_item(editor: &Entity<Editor>, cx: &mut VisualTestContext) {
    cx.update(|window, app| {
        let ribbon = editor.read(app).ribbon.clone();
        assert!(ribbon.update(app, |r, cx| r.focus_entry(window, cx)));
        window.focus_next(app);
    });
    cx.run_until_parked();
}

#[test]
fn split_rebinds_inside_click_keeps_both_parents_and_dismisses_on_action() {
    use ribbonkit_core::{GroupReduction, Menu, MenuRow};
    use ribbonkit_gpui::SplitPart;
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    let group = &mut draft.tabs[0].groups[0];
    group.reduction = GroupReduction::Collapse;
    group.items[0] = Placement::split(
        "bold.primary",
        "format.bold",
        Menu::new([MenuRow::command("options", "edit.paste").into()]),
    );
    group.items[2] = Placement::split(
        "paste.favorite",
        "edit.paste",
        Menu::new([MenuRow::command("paste.option", "format.bold").into()]),
    );
    let (editor, cx) =
        app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
    cx.simulate_resize(gpui::size(gpui::px(135.), gpui::px(500.)));
    let ribbon = cx.update(|w, a| {
        w.draw(a).clear(a);
        let ribbon = editor.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| {
            r.set_reduce_motion(true, cx);
            r.set_minimized(true, w, cx);
            assert!(r.open_temporary_body("tab.home".into(), w, cx));
        });
        ribbon
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, a| w.draw(a).clear(a));
    };
    draw(cx);
    cx.simulate_keystrokes("down");
    draw(cx);
    cx.simulate_keystrokes("alt-down");
    draw(cx);
    cx.update(|_, a| {
        assert_eq!(ribbon.read(a).open_menu_id(), Some(&"bold.primary".into()));
        assert!(editor.read(a).clicks.is_empty());
    });
    cx.simulate_keystrokes("escape");
    draw(cx);
    for (key, checked) in [("enter", true), ("space", false)] {
        edge(cx, key, true);
        edge(cx, key, false);
        draw(cx);
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert!(r.is_temporary_body_open());
            assert_eq!(r.open_group_id(), Some(&"group.font".into()));
            assert_eq!(r.focused_split_part(w), Some(SplitPart::Primary));
            assert_eq!(
                r.session()
                    .placement_state(&"bold.favorite".into())
                    .unwrap()
                    .checked,
                Some(checked)
            );
        });
    }
    cx.update(|w, a| {
        let host = editor.read(a);
        assert_eq!(host.clicks, ["bold.primary", "bold.primary"]);
        assert_eq!(host.executions, ["replacement", "replacement"]);
        // The first on_click disabled Paste. Its menu remains eligible.
        assert!(!Ribbon::activate_placement(
            &ribbon,
            "paste.favorite".into(),
            w,
            a
        ));
        assert!(Ribbon::focus_placement(
            &ribbon,
            "paste.favorite".into(),
            w,
            a
        ));
        assert_eq!(ribbon.read(a).focused_split_part(w), Some(SplitPart::Arrow));
    });
    draw(cx);
    edge(cx, "enter", true);
    edge(cx, "enter", false);
    draw(cx);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert_eq!(r.open_menu_id(), Some(&"paste.favorite".into()));
            r.close_menu(w, cx);
            r.apply(
                [Update::Enabled(Target::Command("edit.paste".into()), true)],
                w,
                cx,
            )
            .unwrap();
        });
        assert!(Ribbon::activate_placement(
            &ribbon,
            "paste.favorite".into(),
            w,
            a
        ));
        assert!(!ribbon.read(a).is_temporary_body_open());
        assert!(ribbon.read(a).open_group_id().is_none());
        assert_eq!(
            editor.read(a).clicks,
            ["bold.primary", "bold.primary", "paste.favorite"]
        );
        assert_eq!(editor.read(a).executions.len(), 3);
    });
}

#[test]
fn dropdown_public_routes_are_scoped_to_the_mount_and_opening() {
    use ribbonkit_core::{Menu, MenuRow};
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    draft.tabs[0].groups[0].items.push(Placement::drop_down(
        "options",
        "Options",
        Menu::new([MenuRow::command("action", "edit.paste").into()]),
    ));
    let def = Arc::new(draft.build().unwrap());
    let mut app = TestAppContext::single();
    let mut sibling = app.clone();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(def.clone(), w, cx));
    let (other, second) = sibling.add_window_view(|w, cx| Editor::new(def, w, cx));
    for (host, window) in [(&editor, &mut *cx), (&other, &mut *second)] {
        window.update(|w, a| {
            w.draw(a).clear(a);
            let ribbon = host.read(a).ribbon.clone();
            assert!(!Ribbon::activate_placement(&ribbon, "options".into(), w, a));
            assert!(ribbon.read(a).open_menu_id().is_none());
            assert!(!Ribbon::activate_placement(&ribbon, "action".into(), w, a));
            assert!(!Ribbon::focus_placement(&ribbon, "action".into(), w, a));
            ribbon.update(a, |r, cx| {
                assert!(r.layout_error().is_none());
                assert!(r.open_menu(&"options".into(), w, cx));
                assert!(!r.open_menu(&"options".into(), w, cx));
                assert_eq!(r.open_menu_id(), Some(&"options".into()));
            });
            w.draw(a).clear(a);
            assert!(Ribbon::focus_placement(&ribbon, "action".into(), w, a));
            assert_eq!(
                ribbon.read(a).focused_target(w),
                Some(Target::Placement("action".into()))
            );
        });
    }
    edge(cx, "enter", true);
    edge(cx, "enter", false);
    cx.update(|_, a| {
        let editor = editor.read(a);
        assert_eq!(editor.clicks, ["action"]);
        assert_eq!(editor.executions, ["original"]);
        assert!(editor.ribbon.read(a).open_menu_id().is_none());
    });
    cx.update(|w, a| {
        let ribbon = editor.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| assert!(r.open_menu(&"options".into(), w, cx)));
        w.draw(a).clear(a);
        assert!(Ribbon::activate_placement(&ribbon, "action".into(), w, a));
        assert_eq!(editor.read(a).clicks, ["action", "action"]);
        assert!(ribbon.read(a).open_menu_id().is_none());
    });
    second.update(|w, a| {
        assert!(other.read(a).clicks.is_empty());
        let ribbon = other.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| {
            assert!(r.close_menu(w, cx));
            assert!(!r.close_menu(w, cx));
            assert_eq!(
                r.focused_target(w),
                Some(Target::Placement("options".into()))
            );
            r.apply(
                [Update::Enabled(Target::Command("edit.paste".into()), false)],
                w,
                cx,
            )
            .unwrap();
            assert!(r.open_menu(&"options".into(), w, cx));
        });
        w.draw(a).clear(a);
        assert!(ribbon.read(a).open_menu_id().is_some());
    });
    second.simulate_keystrokes("escape");
    second.update(|w, a| {
        let ribbon = other.read(a).ribbon.clone();
        assert!(ribbon.read(a).open_menu_id().is_none());
        assert_eq!(
            ribbon.read(a).focused_target(w),
            Some(Target::Placement("options".into()))
        );
    });
}

#[test]
fn unsupported_editor_keeps_headers_and_never_mounts_incomplete_commands() {
    use ribbonkit_core::{GroupReduction, Menu, MenuRow};
    use ribbonkit_themes::layout::LayoutError;
    for reduction in [GroupReduction::Fixed, GroupReduction::ResizeThenCollapse] {
        let mut app = TestAppContext::single();
        let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
        let group = &mut draft.tabs[0].groups[0];
        group.reduction = reduction;
        group.items.push(Placement::drop_down(
            "options",
            "Options",
            Menu::new([MenuRow::branch(
                "branch",
                "More",
                Menu::new([MenuRow::command("action", "edit.paste").into()]),
            )
            .into()]),
        ));
        use ribbonkit_core::{Control, Field, FieldKind, FieldValue};
        draft.fields.push(Field::new(
            "size",
            "Size",
            FieldKind::Text,
            FieldValue::Text("12".into()),
        ));
        group.items.push(Placement::with_control(
            "editor",
            Control::TextBox {
                field: "size".into(),
                read_only: false,
            },
        ));
        let (editor, cx) =
            app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let ribbon = editor.read(a).ribbon.clone();
            let tree = w.debug_a11y_tree_json().unwrap();
            // Release accessibility dumps include labels but omit GPUI element IDs.
            assert!(tree.contains("Home") && tree.contains("View"), "{tree}");
            assert!(
                !tree.contains("TabPanel") && !tree.contains("Bold"),
                "{tree}"
            );
            assert_eq!(
                ribbon.read(a).layout_error(),
                Some(&LayoutError::UnsupportedPlacement("editor".into()))
            );
            for id in ["options", "action", "bold.primary"] {
                assert!(!Ribbon::focus_placement(&ribbon, id.into(), w, a));
                assert!(!Ribbon::activate_placement(&ribbon, id.into(), w, a));
            }
            ribbon.update(a, |r, cx| {
                r.select_tab("tab.view".into(), w, cx).unwrap();
                assert!(r.layout_error().is_none());
                r.set_minimized(true, w, cx);
                assert!(!r.open_temporary_body("tab.home".into(), w, cx));
                assert!(!r.is_temporary_body_open());
                r.set_minimized(false, w, cx);
                r.apply(
                    [Update::Visible(Target::Placement("editor".into()), false)],
                    w,
                    cx,
                )
                .unwrap();
                assert!(r.layout_error().is_none());
            });
            w.draw(a).clear(a);
            let restored = w.debug_a11y_tree_json().unwrap();
            assert!(restored.contains("TabPanel") && restored.contains("Bold"));
            assert!(!Ribbon::activate_placement(&ribbon, "action".into(), w, a));
            assert!(editor.read(a).clicks.is_empty());
            assert!(Ribbon::activate_placement(
                &ribbon,
                "bold.primary".into(),
                w,
                a
            ));
            assert_eq!(editor.read(a).clicks.len(), 1);
        });
    }
}

#[test]
fn scroll_names_and_availability_follow_each_visible_row() {
    use gpui::{px, size};
    use ribbonkit_gpui::ScrollAction::*;
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    for n in 0..8 {
        draft.tabs[0].groups[0]
            .items
            .push(Placement::new(format!("more{n}"), "edit.paste"));
    }
    let fixed = Arc::new(draft.clone().build().unwrap());
    for n in 0..9 {
        draft
            .tabs
            .push(Tab::new(format!("extra{n}"), "Extra commands"));
    }
    let long = Arc::new(draft.build().unwrap());
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(fixed, w, cx));
    cx.simulate_accessibility_activation();
    let ribbon = cx.update(|w, a| {
        let ribbon = editor.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| {
            r.set_resources(
                RibbonResources::new("id-ID")
                    .scroll_name(StripEnd, "Gulir tab maju")
                    .scroll_name(BodyEnd, "   "),
                w,
                cx,
            );
        });
        ribbon
    });
    let check = |cx: &mut VisualTestContext, strip: bool, body: bool| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let tree = w.debug_a11y_tree_json().unwrap();
            assert_eq!(tree.contains("Gulir tab maju"), strip, "{tree}");
            assert_eq!(tree.contains("Scroll ribbon forward"), body, "{tree}");
            assert!(editor.read(a).clicks.is_empty());
        });
    };
    cx.simulate_resize(size(px(1800.), px(300.)));
    check(cx, false, false);
    cx.simulate_resize(size(px(220.), px(300.)));
    check(cx, false, true);
    cx.update(|w, a| ribbon.update(a, |r, cx| r.replace_definition(long, w, cx)));
    check(cx, true, true);
    cx.update(|w, a| ribbon.update(a, |r, cx| r.select_tab("tab.view".into(), w, cx).unwrap()));
    check(cx, true, false);
    cx.simulate_resize(size(px(40.), px(300.)));
    check(cx, false, false);
}

#[test]
fn both_rows_share_a_clock_and_retire_replaced_frames_without_remeasuring() {
    use gpui::{ScrollDelta, ScrollEvent, point, px, size};
    use std::time::Duration;
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    for n in 0..12 {
        draft.tabs[0].groups[0]
            .items
            .push(Placement::new(format!("more{n}"), "edit.paste"));
        draft
            .tabs
            .push(Tab::new(format!("extra{n}"), "Extra commands"));
    }
    let (editor, cx) =
        app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
    cx.simulate_resize(size(px(200.), px(250.)));
    cx.simulate_accessibility_activation();
    let ribbon = cx.update(|w, a| {
        w.activate_window();
        w.draw(a).clear(a);
        editor.read(a).ribbon.clone()
    });
    let state = |cx: &mut VisualTestContext| cx.update(|_, a| ribbon.read(a).scroll_state());
    let stats =
        |cx: &mut VisualTestContext| cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
    let frame = |cx: &mut VisualTestContext, ms| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|w, a| w.simulate_next_frame(a));
        cx.run_until_parked();
        cx.update(|w, a| w.draw(a).clear(a));
        state(cx)
    };
    let initial = frame(cx, 0);
    let warm = stats(cx);
    let strip = initial.strip.bounds;
    let body = initial.body.bounds;
    let end = point(strip.right() - px(9.), strip.center().y);
    let forward = point(body.right() - px(9.), body.center().y);
    cx.simulate_click(end, Default::default());
    cx.simulate_click(forward, Default::default());
    // Multiple redraws before the next platform callback still share one request.
    cx.update(|w, a| w.draw(a).clear(a));
    cx.update(|w, a| w.draw(a).clear(a));
    let first = state(cx);
    assert_eq!((first.strip.target, first.body.target), (72., 72.));
    assert_eq!((first.strip.offset, first.body.offset), (0., 0.));
    assert_eq!(stats(cx).motion_requests, warm.motion_requests + 1);
    let mid = frame(cx, 80);
    assert_eq!((mid.strip.offset, mid.body.offset), (63., 63.));
    cx.update(|w, _| {
        let tree = w.debug_a11y_tree_json().unwrap();
        assert!(tree.contains("Scroll tabs backward") && tree.contains("Scroll ribbon backward"));
    });
    cx.simulate_click(end, Default::default());
    cx.simulate_event(ScrollEvent {
        position: body.center(),
        delta: ScrollDelta::Pixels(point(px(-8.5), px(0.))),
        ..Default::default()
    });
    let retarget = frame(cx, 0);
    assert_eq!((retarget.strip.offset, retarget.strip.target), (63., 144.));
    assert_eq!((retarget.body.offset, retarget.body.target), (71.5, 71.5));
    frame(cx, 80);
    cx.simulate_click(point(strip.left() + px(9.), end.y), Default::default());
    assert_eq!(state(cx).strip.target, 72.);
    let settled = frame(cx, 160);
    assert_eq!((settled.strip.offset, settled.body.offset), (72., 71.5));
    let done = stats(cx);
    assert_eq!(
        (done.requests, done.projections),
        (warm.requests, warm.projections)
    );
    assert_eq!(frame(cx, 500), settled);
    assert_eq!(stats(cx).motion_requests, done.motion_requests);

    let wheel = ScrollEvent {
        position: body.center(),
        delta: ScrollDelta::Lines(point(0., -0.5)),
        ..Default::default()
    };
    cx.simulate_event(wheel.clone());
    let glide = frame(cx, 20);
    assert!(glide.body.offset > 71.5 && glide.body.offset < glide.body.target);
    cx.update(|_, a| a.set_reduce_motion(true));
    let snapped = frame(cx, 0);
    assert_eq!(snapped.body.offset, glide.body.target);
    cx.simulate_click(end, Default::default());
    assert_eq!(state(cx).strip.offset, 144.);
    cx.update(|_, a| a.set_reduce_motion(false));
    cx.simulate_click(end, Default::default());
    frame(cx, 20);
    cx.update(|_, a| ribbon.update(a, |r, cx| r.set_reduce_motion(true, cx)));
    assert_eq!(state(cx).strip.offset, 216.);
    let stopped = stats(cx);
    cx.simulate_event(wheel);
    frame(cx, 500);
    assert_eq!(stopped.motion_requests, stats(cx).motion_requests);
    cx.update(|_, a| ribbon.update(a, |r, cx| r.set_reduce_motion(false, cx)));

    cx.simulate_click(end, Default::default());
    cx.simulate_click(forward, Default::default());
    frame(cx, 40);
    cx.update(|w, a| assert!(Ribbon::focus_tab(&ribbon, "extra11".into(), w, a)));
    let focused = frame(cx, 0);
    assert!(focused.strip.offset > 288.);
    assert!(focused.body.offset < focused.body.target);
    cx.update(|w, a| assert!(Ribbon::focus_placement(&ribbon, "more11".into(), w, a)));
    let revealed = frame(cx, 0);
    assert!(revealed.body.offset > focused.body.target);
    assert_eq!(revealed, frame(cx, 500));
    cx.update(|_, a| {
        let host = editor.read(a);
        assert!(host.selections.is_empty() && host.clicks.is_empty());
    });

    assert_eq!(revealed.strip.offset, 0.); // selected Home after focus left the headers
    cx.simulate_click(end, Default::default());
    let before = frame(cx, 40);
    assert!(before.strip.offset < before.strip.target);
    cx.update(|w, a| ribbon.update(a, |r, cx| r.set_suspended(true, w, cx)));
    cx.update(|w, a| ribbon.update(a, |r, cx| r.set_suspended(false, w, cx)));
    let after = frame(cx, 500);
    assert_eq!(after.strip.offset, before.strip.offset);
    assert_eq!(after.strip.offset, after.strip.target);
    cx.simulate_click(end, Default::default());
    frame(cx, 40);
    cx.simulate_resize(size(px(1800.), px(250.)));
    let resized = frame(cx, 500);
    assert_eq!((resized.strip.offset, resized.body.offset), (0., 0.));
}

#[test]
fn minimization_is_host_writable_and_distinct_from_selection_and_temporary_entry() {
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    cx.simulate_accessibility_activation();
    let ribbon = cx.update(|w, a| {
        w.activate_window();
        w.draw(a).clear(a);
        assert!(
            !w.debug_a11y_tree_json()
                .unwrap()
                .contains("Minimize ribbon")
        );
        editor.read(a).ribbon.clone()
    });
    focus_first_item(&editor, cx);
    let tree = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            w.debug_a11y_tree_json().unwrap()
        })
    };
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(!r.is_minimizable());
            assert!(!r.open_temporary_body("tab.home".into(), w, cx));
            assert!(r.set_minimized(true, w, cx));
            assert!(!r.set_minimized(true, w, cx));
            assert!(!r.open_temporary_body("missing".into(), w, cx));
            assert!(r.set_minimizable(true, w, cx));
            assert!(!r.set_minimizable(true, w, cx));
            r.set_resources(
                RibbonResources::new("id-ID").minimize_names(" ", "Pulihkan pita"),
                w,
                cx,
            );
        });
        assert!(!Ribbon::focus_placement(
            &ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        assert!(!Ribbon::activate_placement(
            &ribbon,
            "font.launcher".into(),
            w,
            a
        ));
    });
    let closed = tree(cx);
    assert!(closed.contains("Pulihkan pita") && !closed.contains("More font options"));
    for key in ["enter", "space", "down"] {
        if key == "down" {
            cx.simulate_keystrokes(key);
        } else {
            edge(cx, key, true);
            edge(cx, key, false);
        }
        let open = tree(cx);
        assert_eq!(open.matches("More font options").count(), 1, "{key}");
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.is_temporary_body_open() && r.is_minimized());
                assert!(!r.set_minimized(true, w, cx));
                assert!(r.is_temporary_body_open());
            })
        });
        cx.simulate_keystrokes("escape");
        assert!(!tree(cx).contains("More font options"));
    }
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            assert!(r.open_temporary_body("tab.home".into(), w, cx));
            assert!(r.select_tab("tab.view".into(), w, cx).unwrap());
            assert!(!r.is_temporary_body_open());
            assert!(r.select_tab("tab.home".into(), w, cx).unwrap());
            assert!(!r.is_temporary_body_open());
            assert!(r.open_temporary_body("tab.home".into(), w, cx));
            r.set_suspended(true, w, cx);
            assert!(!r.is_temporary_body_open());
            assert!(!r.open_temporary_body("tab.home".into(), w, cx));
            r.set_suspended(false, w, cx);
            assert!(r.is_minimized());
            assert!(r.set_minimized(false, w, cx));
        });
    });
    assert!(tree(cx).contains("Minimize ribbon"));
    cx.update(|_, a| {
        let host = editor.read(a);
        assert_eq!(host.minimizations, [true, false]);
        assert_eq!(host.selections.len(), 2);
        assert!(host.clicks.is_empty());
    });
}

#[test]
fn temporary_motion_keeps_live_actions_and_retires_them_before_the_exit_frame() {
    use std::time::Duration;
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    cx.simulate_accessibility_activation();
    let ribbon = cx.update(|w, a| {
        w.activate_window();
        let ribbon = editor.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| assert!(r.set_minimized(true, w, cx)));
        ribbon
    });
    let frame = |cx: &mut VisualTestContext, ms| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|w, a| w.simulate_next_frame(a));
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            ribbon.read(a).scroll_state()
        })
    };
    let dock = frame(cx, 0).strip.bounds;
    let open = |cx: &mut VisualTestContext| {
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.open_temporary_body("tab.home".into(), w, cx))
            })
        })
    };
    open(cx);
    let raised = frame(cx, 0).body.bounds;
    let moving = frame(cx, 45).body.bounds;
    assert!(moving.top() > raised.top());
    cx.update(|w, a| {
        assert!(ribbon.read(a).has_pending_motion());
        assert_eq!(
            ribbon.read(a).focused_target(w),
            Some(Target::Placement("bold.primary".into()))
        );
        assert!(Ribbon::activate_placement(
            &ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        assert!(ribbon.read(a).is_temporary_body_open());
        assert!(Ribbon::activate_placement(
            &ribbon,
            "font.launcher".into(),
            w,
            a
        ));
        assert!(!ribbon.read(a).is_temporary_body_open());
        assert!(!Ribbon::activate_placement(
            &ribbon,
            "bold.primary".into(),
            w,
            a
        ));
    });
    let closing = frame(cx, 45);
    assert_eq!(closing.strip.bounds, dock);
    assert_eq!(closing.body.bounds, Default::default());
    cx.update(|w, _| {
        assert!(
            !w.debug_a11y_tree_json()
                .unwrap()
                .contains("More font options")
        )
    });
    open(cx);
    let reopening = frame(cx, 0).body.bounds;
    assert!(raised.top() < reopening.top() && reopening.top() < moving.top());
    let settled = frame(cx, 180);
    assert_eq!(settled.strip.bounds, dock);
    cx.update(|_, a| assert!(!ribbon.read(a).has_pending_motion()));
    assert_eq!(settled.body.bounds.top() - raised.top(), gpui::px(12.));
    cx.update(|w, a| {
        assert!(
            w.debug_a11y_tree_json()
                .unwrap()
                .contains("More font options")
        );
        let host = editor.read(a);
        assert_eq!(host.clicks, ["bold.primary", "font.launcher"]);
        assert_eq!(host.executions, ["replacement"]);
        assert_eq!(host.minimizations, [true]);
        assert!(host.selections.is_empty());
    });
}

#[test]
fn nested_toggles_keep_both_surfaces_and_the_event_only_launcher_closes_both() {
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    draft.tabs[0].groups[0].reduction = ribbonkit_core::GroupReduction::Collapse;
    let (editor, cx) =
        app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
    cx.simulate_resize(gpui::size(gpui::px(115.), gpui::px(430.)));
    let ribbon = cx.update(|w, a| {
        w.draw(a).clear(a);
        let ribbon = editor.read(a).ribbon.clone();
        ribbon.update(a, |r, cx| {
            r.set_minimized(true, w, cx);
            assert!(r.open_temporary_body("tab.home".into(), w, cx));
        });
        ribbon
    });
    let check = |cx: &mut VisualTestContext, body, group| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let r = ribbon.read(a);
            assert!(r.is_minimized());
            assert_eq!(r.is_temporary_body_open(), body);
            assert_eq!(r.open_group_id().is_some(), group);
        });
    };
    check(cx, true, false);
    cx.simulate_keystrokes("down");
    check(cx, true, true);
    edge(cx, "space", true);
    edge(cx, "space", false);
    check(cx, true, true);
    edge(cx, "enter", true);
    cx.simulate_keystrokes("escape");
    edge(cx, "enter", false);
    check(cx, true, true);
    cx.simulate_keystrokes("escape");
    check(cx, true, false);
    cx.simulate_keystrokes("escape");
    check(cx, false, false);
    cx.simulate_keystrokes("down up");
    check(cx, true, true);
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            let id = r.open_group_id().unwrap().clone();
            assert!(r.close_group(w, cx));
            assert!(r.is_temporary_body_open());
            assert!(r.open_group(&id, w, cx));
            r.set_suspended(true, w, cx);
            assert!(r.open_group_id().is_none());
            assert!(!r.is_temporary_body_open());
            assert!(!r.open_group(&id, w, cx));
            r.set_suspended(false, w, cx);
            assert!(r.is_minimized());
            assert!(r.focus_entry(w, cx));
        });
    });
    check(cx, false, false);
    cx.simulate_keystrokes("down up");
    check(cx, true, true);
    edge(cx, "enter", true);
    edge(cx, "enter", false);
    check(cx, false, false);
    cx.update(|_, a| {
        let host = editor.read(a);
        assert_eq!(host.minimizations, [true]);
        assert!(host.selections.is_empty());
        assert_eq!(host.clicks, ["bold.primary", "font.launcher"]);
        assert_eq!(host.executions, ["replacement"]);
    });
}

#[test]
fn collapsed_commands_have_one_live_route_and_return_to_their_opener() {
    use gpui::{px, size};
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    draft.tabs[0].groups[0].reduction = ribbonkit_core::GroupReduction::Collapse;
    let (editor, cx) =
        app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
    cx.simulate_accessibility_activation();
    let ribbon = cx.update(|w, a| {
        w.activate_window();
        w.draw(a).clear(a);
        let entity = editor.read(a).ribbon.clone();
        assert!(Ribbon::focus_placement(
            &entity,
            "bold.favorite".into(),
            w,
            a
        ));
        entity
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            w.debug_a11y_tree_json().unwrap()
        })
    };
    let click = |cx: &mut VisualTestContext, key| {
        edge(cx, key, true);
        edge(cx, key, false);
    };
    cx.simulate_resize(size(px(110.), px(400.)));
    let closed = draw(cx);
    assert!(
        closed.contains(r#""expanded": false"#) && !closed.contains("Bold"),
        "{closed}"
    );
    cx.update(|w, a| {
        assert!(!Ribbon::focus_placement(
            &ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        assert!(!Ribbon::activate_placement(
            &ribbon,
            "font.launcher".into(),
            w,
            a
        ));
    });
    cx.simulate_keystrokes("down");
    let open = draw(cx);
    assert!(
        open.contains(r#""expanded": true"#)
            && open.matches(r#""label": "Bold""#).count() == 2
            && open.matches("More font options").count() == 1,
        "{open}"
    );
    click(cx, "space");
    draw(cx);
    cx.update(|_, a| {
        assert_eq!(editor.read(a).clicks, ["bold.primary"]);
        assert_eq!(
            ribbon.read(a).open_group_id().unwrap().as_str(),
            "group.font"
        );
    });
    cx.simulate_keystrokes("shift-tab");
    click(cx, "enter");
    let closed = draw(cx);
    assert!(
        closed.contains(r#""expanded": false"#) && !closed.contains("Bold"),
        "{closed}"
    );
    cx.update(|_, a| {
        let host = editor.read(a);
        assert_eq!(host.clicks, ["bold.primary", "font.launcher"]);
        assert_eq!(host.executions.len(), 1);
        assert!(host.selections.is_empty());
    });
    click(cx, "enter");
    draw(cx);
    cx.simulate_keystrokes("tab");
    cx.simulate_resize(size(px(800.), px(400.)));
    let wide = draw(cx);
    assert!(!wide.contains(r#""expanded":"#) && wide.matches("More font options").count() == 1);
    click(cx, "enter");
    cx.update(|_, a| {
        assert_eq!(
            editor.read(a).clicks,
            ["bold.primary", "font.launcher", "bold.favorite"]
        )
    });
}

#[test]
fn inline_widths_reuse_measurements_and_retire_old_sizes_on_replacement() {
    use gpui::{px, size};
    use ribbonkit_core::{GroupReduction, GroupTier, ReducedSizes};
    let mut app = TestAppContext::single();
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    let group = &mut draft.tabs[0].groups[0];
    group.reduction = GroupReduction::ResizeThenCollapse;
    for item in &mut group.items {
        item.size = ControlSize::Large;
        item.reduced_sizes = ReducedSizes::Two(ControlSize::Medium, ControlSize::Small);
    }
    let def = Arc::new(draft.build().unwrap());
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(def, w, cx));
    let ribbon = cx.update(|_, a| editor.read(a).ribbon.clone());
    let (widths, warm) = cx.update(|_, a| {
        let r = ribbon.read(a);
        (
            r.inline_widths().unwrap().collect::<Vec<_>>(),
            r.diagnostics().unwrap(),
        )
    });
    // The test host has no SVGs. Small still displays text and ties Medium.
    assert_eq!(widths.len(), 3);
    assert_eq!(warm.entries, 13); // 2 headers, caption, opener, 3 sizes × 3 occurrences
    let full = widths[0].ceil();
    for (width, tier) in [
        (full, GroupTier::Full),
        (full - 1., GroupTier::Intermediate),
        (60., GroupTier::Collapsed),
        (full, GroupTier::Full),
    ] {
        cx.simulate_resize(size(px(width), px(280.)));
        cx.run_until_parked();
        cx.update(|_, a| {
            let r = ribbon.read(a);
            let fit = r.inline_fit().unwrap();
            assert_eq!(fit.groups, [("group.font".into(), tier)]);
            assert_eq!(fit.viewport, width - 28.);
            assert_eq!(fit.extent > fit.viewport, width == 60.);
            let stats = r.diagnostics().unwrap();
            assert_eq!(
                (stats.requests, stats.misses, stats.projections),
                (warm.requests, warm.misses, warm.projections)
            );
        });
    }
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.set_direction(Direction::Rtl, cx);
            r.apply(
                [Update::Enabled(Target::Command("edit.paste".into()), false)],
                w,
                cx,
            )
            .unwrap();
            assert_eq!(r.diagnostics().unwrap().requests, warm.requests);
            r.set_suspended(true, w, cx);
            assert_eq!(r.inline_fit(), None);
            r.set_suspended(false, w, cx);
            r.set_resources(
                RibbonResources::new("id-ID").text("commands.bold", "Tebal"),
                w,
                cx,
            );
            let localized = r.diagnostics().unwrap();
            assert_eq!(localized.misses - warm.misses, warm.entries as u64);
            assert_eq!(r.inline_fit(), None);
            r.replace_definition(definition(), w, cx);
            assert!(r.inline_widths().is_none());
            assert_eq!(r.inline_fit(), None);
            assert_eq!(r.diagnostics().unwrap().entries, 6);
        })
    });
}

#[test]
fn measurements_survive_paint_resize_and_tab_changes_and_prune_on_replacement() {
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    let ribbon = cx.update(|_, app| editor.read(app).ribbon.clone());
    let stats = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|_, app| ribbon.read(app).diagnostics().unwrap())
    };
    let warm = stats(cx);
    assert!(warm.misses > 0);
    assert_eq!(warm.entries as u64, warm.misses);
    focus_first_item(&editor, cx);
    cx.update(|w, app| {
        ribbon.update(app, |r, cx| {
            r.set_theme(
                Office2024 {
                    mode: ribbonkit_themes::Mode::Dark,
                    accent: Some(ribbonkit_themes::Rgb(0, 121, 107)),
                    ..Default::default()
                }
                .resolve(),
                w,
                cx,
            );
            r.set_direction(Direction::Rtl, cx);
            r.apply([Update::Checked("format.bold".into(), true)], w, cx)
                .unwrap();
        })
    });
    cx.simulate_resize(gpui::size(gpui::px(86.), gpui::px(300.)));
    let resized = stats(cx);
    assert!(resized.arrangements > warm.arrangements && resized.renders > warm.renders);
    assert_eq!(
        (resized.projections, resized.requests, resized.misses),
        (warm.projections, warm.requests, warm.misses)
    );
    cx.update(|w, app| {
        ribbon.update(app, |r, cx| {
            for tab in ["tab.view", "tab.home"] {
                r.select_tab(tab.into(), w, cx).unwrap();
            }
            let revisited = r.diagnostics().unwrap();
            assert_eq!(revisited.projections, warm.projections + 2);
            assert!(revisited.requests > warm.requests);
            assert_eq!(revisited.misses, warm.misses);
            let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
            draft.commands[1].label.fallback = "Paste special".into();
            draft.tabs.pop();
            r.replace_definition(draft.build().unwrap(), w, cx);
            let edited = r.diagnostics().unwrap();
            assert_eq!(edited.misses, warm.misses + 1);
            assert_eq!(edited.entries, warm.entries - 1);
            r.set_resources(
                RibbonResources::new("id-ID").text("commands.bold", "Tebal"),
                w,
                cx,
            );
            let localized = r.diagnostics().unwrap();
            assert_eq!(localized.misses - edited.misses, localized.entries as u64);
        })
    });
    let before_scale = stats(cx);
    cx.simulate_scale_factor_change(1.25);
    let scaled = stats(cx);
    assert_eq!(scaled.misses - before_scale.misses, scaled.entries as u64);
}

#[test]
fn real_key_input_delivers_once_and_permits_rebinding_and_immediate_host_writes() {
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    focus_first_item(&editor, cx);
    edge(cx, "enter", true);
    cx.update(|_, app| assert!(editor.read(app).clicks.is_empty()));
    edge(cx, "enter", false);
    cx.update(|window, app| {
        let e = editor.read(app);
        assert_eq!(e.clicks, ["bold.primary"]);
        assert_eq!(e.executions, ["replacement"]);
        assert!(
            !e.ribbon
                .read(app)
                .session()
                .placement_state(&"paste.favorite".into())
                .unwrap()
                .enabled
        );
        window.focus_next(app);
        window.focus_next(app); // Skip disabled Paste and reach the event-only launcher.
    });
    cx.run_until_parked();
    edge(cx, "space", true);
    edge(cx, "space", false);
    cx.update(|_, app| {
        assert_eq!(editor.read(app).clicks, ["bold.primary", "font.launcher"]);
        assert_eq!(editor.read(app).executions, ["replacement"]);
    });
}

#[test]
fn selection_events_describe_final_state_and_sibling_sessions_are_independent() {
    let mut app = TestAppContext::single();
    let shared = definition();
    let (other, _) = app.add_window_view(|w, cx| Editor::new(shared.clone(), w, cx));
    let (first, cx) = app.add_window_view(|w, cx| Editor::new(shared, w, cx));
    let home = Target::Tab("tab.home".into());
    cx.update(|window, app| {
        let ribbon = first.read(app).ribbon.clone();
        ribbon.update(app, |r, cx| {
            assert!(
                !r.apply(
                    [
                        Update::Visible(home.clone(), false),
                        Update::Visible(home.clone(), true)
                    ],
                    window,
                    cx
                )
                .unwrap()
            );
            assert!(
                r.apply([Update::Visible(home.clone(), false)], window, cx)
                    .unwrap()
            );
            assert!(r.select_tab("tab.home".into(), window, cx).is_err());
            assert!(r.apply([Update::Visible(home, true)], window, cx).unwrap());
            assert!(!r.select_tab("tab.view".into(), window, cx).unwrap());
            assert!(r.select_tab("tab.home".into(), window, cx).unwrap());
            r.set_resources(
                RibbonResources::new("id-ID").text("commands.bold", "Tebal"),
                window,
                cx,
            );
            r.set_direction(Direction::Rtl, cx);
            r.set_name("Perintah", cx).unwrap();
            assert!(r.set_name(" ", cx).is_err());
        });
    });
    cx.update(|_, app| {
        let events = &first.read(app).selections;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].previous, Some("tab.home".into()));
        assert_eq!(events[0].current, Some("tab.view".into()));
        assert_eq!(events[1].previous, events[0].current);
        assert_eq!(events[1].current, events[0].previous);
        assert!(other.read(app).selections.is_empty());
        assert!(first.read(app).clicks.is_empty());
    });
}

#[test]
fn replacement_and_suspension_cancel_a_pending_activation() {
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    for replace in [true, false] {
        focus_first_item(&editor, cx);
        edge(cx, "enter", true);
        cx.update(|window, app| {
            let ribbon = editor.read(app).ribbon.clone();
            ribbon.update(app, |r, cx| {
                if replace {
                    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
                    draft.tabs[0].groups[0].items[0].control =
                        ribbonkit_core::Control::Button("edit.paste".into());
                    r.replace_definition(draft.build().unwrap(), window, cx);
                } else {
                    r.set_suspended(true, window, cx);
                    assert!(!r.focus_entry(window, cx));
                }
            });
        });
        cx.run_until_parked();
        edge(cx, "enter", false);
        cx.update(|_, app| assert!(editor.read(app).clicks.is_empty()));
    }
}

#[test]
fn the_sink_and_window_observer_do_not_keep_a_closed_editor_alive() {
    let mut app = TestAppContext::single();
    let (editor, cx) = app.add_window_view(|w, cx| Editor::new(definition(), w, cx));
    let ribbon = cx.update(|_, app| editor.read(app).ribbon.clone());
    let weak_editor = editor.downgrade();
    let weak_ribbon = ribbon.downgrade();
    drop(editor);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(weak_editor.upgrade().is_none());
    drop(ribbon);
    cx.cx.update(|_| {});
    assert!(weak_ribbon.upgrade().is_none());
}

#[test]
fn branch_delivery_can_replace_a_four_level_path_without_dismissing_the_new_menu() {
    use ribbonkit_core::{Menu, MenuRow};
    use std::{cell::Cell, rc::Rc};
    let draft = |depth: usize| {
        let mut d = Arc::try_unwrap(definition()).unwrap().into_draft();
        let mut sub = Menu::new([MenuRow::command("leaf", "edit.paste").into()]);
        for level in (2..depth).rev() {
            sub = Menu::new([MenuRow::branch(format!("child{level}"), "More", sub).into()]);
        }
        let root = Menu::new([
            MenuRow::branch("original", "More", sub).into(),
            MenuRow::branch(
                "replacement",
                "More",
                Menu::new([MenuRow::command("other", "edit.paste").into()]),
            )
            .into(),
        ]);
        d.tabs[0].groups[0]
            .items
            .push(Placement::drop_down("root", "Options", root));
        d
    };
    assert!(draft(5).build().is_err());
    let count = Rc::new(Cell::new(0));
    let clicks = count.clone();
    let mut app = TestAppContext::single();
    let (r, cx) = app.add_window_view(|w, cx: &mut Context<Ribbon>| {
        let owner = cx.weak_entity();
        Ribbon::new(
            RibbonSession::new(draft(4).build().unwrap()),
            RibbonOptions::try_new("editor", "Commands")
                .unwrap()
                .diagnostics(true),
            w,
            cx,
            move |event, w, a| {
                assert_eq!(event.placement.as_str(), "leaf");
                clicks.set(clicks.get() + 1);
                owner
                    .update(a, |r, cx| {
                        assert!(r.open_menu(&"replacement".into(), w, cx))
                    })
                    .unwrap();
            },
        )
    });
    cx.simulate_resize(gpui::size(gpui::px(1160.), gpui::px(540.)));
    cx.update(|w, a| {
        w.draw(a).clear(a);
        let mut previous = None;
        for cycle in 1..=16 {
            r.update(a, |r, cx| {
                if cycle == 1 {
                    assert!(r.open_menu(&"root".into(), w, cx));
                }
                assert!(!r.open_menu(&"child3".into(), w, cx));
                for id in ["original", "child2", "child3"] {
                    assert!(r.open_menu(&id.into(), w, cx));
                }
            });
            w.draw(a).clear(a);
            assert_eq!(r.read(a).menu_path().len(), 4);
            assert!(Ribbon::activate_placement(&r, "leaf".into(), w, a));
            w.draw(a).clear(a);
            assert!(!Ribbon::activate_placement(&r, "leaf".into(), w, a));
            assert!(!Ribbon::focus_placement(&r, "leaf".into(), w, a));
            let view = r.read(a);
            assert_eq!(
                view.menu_path().map(|id| id.as_str()).collect::<Vec<_>>(),
                ["root", "replacement"]
            );
            assert_eq!(
                view.focused_target(w),
                Some(Target::Placement("other".into()))
            );
            assert_eq!(count.get(), cycle);
            let stats = view.diagnostics().unwrap();
            let sample = (
                stats.handles,
                stats.entries,
                stats.misses,
                stats.motion_requests,
            );
            assert_eq!(*previous.get_or_insert(sample), sample);
        }
    });
}

#[test]
fn options_share_state_and_one_radio_tab_stop_without_remeasurement() {
    use ribbonkit_core::{CheckState, ChoiceCatalog, ChoiceItem, Field, FieldKind, FieldValue};
    let mut draft = Arc::try_unwrap(definition()).unwrap().into_draft();
    let spacing =
        ChoiceCatalog::new(["single", "medium", "double"].map(|id| ChoiceItem::new(id, id)));
    draft.fields = vec![
        Field::new(
            "spacing",
            "Line spacing",
            FieldKind::Choice(spacing),
            FieldValue::Selected("single".into()),
        ),
        Field::new(
            "mixed",
            "Mixed",
            FieldKind::ThreeState,
            FieldValue::ThreeState(CheckState::Mixed),
        ),
    ];
    let group = &mut draft.tabs[0].groups[0];
    let mut radio = Placement::radio_set("lines", "spacing");
    radio.separator_before = true;
    group.items.extend([
        Placement::check_box("check", "format.bold"),
        Placement::three_state("mixed", "mixed"),
        radio,
    ]);
    let mut app = TestAppContext::single();
    let (editor, cx) =
        app.add_window_view(|w, cx| Editor::new(Arc::new(draft.build().unwrap()), w, cx));
    cx.simulate_accessibility_activation();
    let (ribbon, before) = cx.update(|w, a| {
        w.draw(a).clear(a);
        let ribbon = editor.read(a).ribbon.clone();
        let before = ribbon.read(a).diagnostics().unwrap().requests;
        ribbon.update(a, |r, cx| {
            r.apply(
                [
                    Update::Enabled(Target::Choice("spacing".into(), "medium".into()), false),
                    Update::Checked("format.bold".into(), true),
                ],
                w,
                cx,
            )
            .unwrap();
            assert_eq!(
                r.session().check_state(&"check".into()),
                Some(CheckState::On)
            );
        });
        assert!(Ribbon::activate_placement(&ribbon, "check".into(), w, a));
        assert_eq!(
            ribbon
                .read(a)
                .session()
                .placement_state(&"bold.favorite".into())
                .unwrap()
                .checked,
            Some(false)
        );
        assert!(Ribbon::activate_placement(
            &ribbon,
            "bold.primary".into(),
            w,
            a
        ));
        assert_eq!(
            ribbon.read(a).session().check_state(&"check".into()),
            Some(CheckState::On)
        );
        assert!(Ribbon::activate_placement(&ribbon, "mixed".into(), w, a));
        assert_eq!(
            ribbon.read(a).session().check_state(&"mixed".into()),
            Some(CheckState::Off)
        );
        assert!(!Ribbon::select_radio(
            &ribbon,
            "lines".into(),
            "medium".into(),
            w,
            a
        ));
        assert!(!Ribbon::select_radio(
            &ribbon,
            "mixed".into(),
            "single".into(),
            w,
            a
        ));
        assert!(Ribbon::focus_placement(&ribbon, "mixed".into(), w, a));
        w.draw(a).clear(a);
        w.focus_next(a);
        assert_eq!(
            ribbon.read(a).focused_target(w),
            Some(Target::Placement("lines".into()))
        );
        (ribbon, before)
    });
    for (key, expected) in [
        ("right", "double"),
        ("down", "single"),
        ("up", "double"),
        ("left", "single"),
    ] {
        cx.simulate_keystrokes(key);
        cx.update(|_, a| {
            assert_eq!(
                ribbon.read(a).session().selected_item(&"spacing".into()),
                Some(&expected.into())
            )
        });
    }
    cx.update(|w, a| {
        assert!(Ribbon::select_radio(
            &ribbon,
            "lines".into(),
            "double".into(),
            w,
            a
        ));
        assert!(Ribbon::select_radio(
            &ribbon,
            "lines".into(),
            "double".into(),
            w,
            a
        ));
        assert_eq!(
            ribbon.read(a).session().revision(&"spacing".into()),
            Some(5)
        );
        w.draw(a).clear(a);
        w.focus_next(a);
        assert_eq!(
            ribbon.read(a).focused_target(w),
            Some(Target::Placement("font.launcher".into()))
        );
        assert_eq!(editor.read(a).clicks, ["check", "bold.primary"]);
        assert_eq!(ribbon.read(a).diagnostics().unwrap().requests, before);
        ribbon.update(a, |r, cx| {
            r.apply(
                [Update::Enabled(
                    Target::Choice("spacing".into(), "medium".into()),
                    true,
                )],
                w,
                cx,
            )
            .unwrap();
            r.set_direction(Direction::Rtl, cx);
        });
        w.draw(a).clear(a);
        assert!(Ribbon::focus_placement(&ribbon, "lines".into(), w, a));
    });
    cx.simulate_keystrokes("right");
    cx.update(|w, a| {
        assert_eq!(
            ribbon.read(a).session().selected_item(&"spacing".into()),
            Some(&"medium".into())
        );
        ribbon.update(a, |r, cx| {
            let mount = cx.weak_entity();
            r.set_value_policy(move |_, w, a| {
                mount
                    .update(a, |r, cx| r.set_minimized(true, w, cx))
                    .unwrap();
                ribbonkit_core::ValueDecision::Accept
            });
        });
        assert!(!Ribbon::select_radio(
            &ribbon,
            "lines".into(),
            "single".into(),
            w,
            a
        ));
        assert_eq!(
            ribbon.read(a).session().selected_item(&"spacing".into()),
            Some(&"medium".into())
        );
    });
}
