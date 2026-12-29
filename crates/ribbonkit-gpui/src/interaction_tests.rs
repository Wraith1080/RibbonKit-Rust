use crate::{Ribbon, RibbonOptions, RibbonResources, SelectionChanged};
use gpui::{
    Context, Entity, FocusHandle, KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px,
};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, Launcher, Placement, RibbonDraft,
    RibbonSession, Tab, Target, Update,
};
use ribbonkit_themes::Direction;
use std::{cell::RefCell, rc::Rc};

gpui::actions!(interaction_tests, [HostShortcut]);

// The window stays fixed. A sibling determines the first mount's allocation.
struct Split {
    pair: Entity<Host>,
    width: f32,
}

impl Render for Split {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pair = self.pair.read(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .pl(px(27.))
            .pt(px(13.))
            .child(
                div()
                    .w(px(600.))
                    .flex()
                    .overflow_hidden()
                    .child(div().flex_1().min_w_0().child(pair.ribbons[0].clone()))
                    .child(div().flex_none().w(px(600. - self.width))),
            )
            .child(div().w(px(500.)).child(pair.ribbons[1].clone()))
    }
}

#[test]
fn independent_mount_motion_survives_a_sibling_tab_switch() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| {
        let pair = cx.new(|cx| Host::new(w, cx, 2));
        let mut def = draft();
        for n in 0..10 {
            def.tabs
                .push(Tab::new(format!("extra{n}"), "More commands"));
        }
        let def = std::sync::Arc::new(def.build().unwrap());
        for r in pair.read(cx).ribbons.clone() {
            r.update(cx, |r, cx| r.replace_definition(def.clone(), w, cx));
        }
        Split { pair, width: 170. }
    });
    let rows = cx.update(|w, a| {
        w.draw(a).clear(a);
        host.read(a).pair.read(a).ribbons.clone()
    });
    let press = |cx: &mut VisualTestContext, i: usize| {
        let b = cx.update(|_, a| rows[i].read(a).scroll_state().strip.bounds);
        cx.simulate_click(point(b.right() - px(9.), b.center().y), Default::default());
    };
    press(cx, 0);
    press(cx, 1);
    cx.update(|w, a| {
        w.draw(a).clear(a);
        for r in &rows {
            let s = r.read(a).scroll_state().strip;
            assert_eq!((s.offset, s.target), (0., 72.));
        }
        rows[0].update(a, |r, cx| r.set_reduce_motion(true, cx));
        assert_eq!(rows[0].read(a).strip.offset(), 72.);
        assert_eq!(rows[1].read(a).strip.offset(), 0.);
        rows[0].update(a, |r, cx| r.set_reduce_motion(false, cx));
    });
    press(cx, 0);
    cx.update(|w, a| {
        assert_eq!(rows[0].read(a).scroll_state().strip.target, 144.);
        rows[0].update(a, |r, cx| r.select_tab("view".into(), w, cx).unwrap());
        w.draw(a).clear(a);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.update(|w, a| {
        w.simulate_next_frame(a);
        w.draw(a).clear(a);
        let first = rows[0].read(a).scroll_state();
        assert_eq!(first.body.offset, 0.);
        assert_eq!(first.strip.offset, first.strip.target);
        assert_ne!(first.strip.offset, 144.);
        let other = rows[1].read(a);
        assert_eq!(other.session().selected_tab().unwrap().as_str(), "home");
        assert_eq!(other.strip.offset(), 72.);
        assert!(host.read(a).pair.read(a).clicks.borrow().is_empty());
    });
}

#[test]
fn menu_outside_press_reaches_another_mount_exactly_once() {
    use ribbonkit_core::{Menu, MenuRow};
    let mut app = TestAppContext::single();
    let (pair, cx) = app.add_window_view(|w, cx| {
        let host = Host::new(w, cx, 2);
        let mut def = draft();
        def.tabs[0].groups[0].items.push(Placement::drop_down(
            "list",
            "Select",
            Menu::new([MenuRow::command("row", "edit").into()]),
        ));
        let def = std::sync::Arc::new(def.build().unwrap());
        for ribbon in &host.ribbons {
            ribbon.update(cx, |r, cx| r.replace_definition(def.clone(), w, cx));
        }
        host
    });
    let (first, second) = cx.update(|w, a| {
        w.draw(a).clear(a);
        let host = pair.read(a);
        (host.ribbons[0].clone(), host.ribbons[1].clone())
    });
    for (source, other) in [(&first, &second), (&second, &first)] {
        let hit = cx.update(|_, a| {
            let r = source.read(a);
            let top = r
                .options
                .theme
                .metrics()
                .frame(&r.view.layout, r.view.layout.body.width)
                .row
                .top;
            assert!(other.read(a).open_menu_id().is_some() || source == &first);
            r.body
                .anchor(
                    r.view.layout.groups[0].items.last().unwrap().target,
                    top,
                    false,
                )
                .center()
        });
        cx.simulate_click(hit, Default::default());
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            assert!(other.read(a).open_menu_id().is_none());
            assert_eq!(source.read(a).focused_target(w), Some(target("row")));
        });
    }
    edge(cx, "space", true, false);
    edge(cx, "space", false, false);
    cx.update(|_, a| assert_eq!(&*pair.read(a).clicks.borrow(), &["1/row"]));
}

#[test]
fn a_flyout_escapes_its_parent_clip_and_intercepts_clicks_above_an_independent_mount() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| {
        let pair = cx.new(|cx| Host::new(w, cx, 2));
        let mut def = draft();
        def.tabs[0].groups[0].reduction = ribbonkit_core::GroupReduction::Collapse;
        let def = std::sync::Arc::new(def.build().unwrap());
        for r in pair.read(cx).ribbons.clone() {
            r.update(cx, |r, cx| r.replace_definition(def.clone(), w, cx));
        }
        Split { pair, width: 130. }
    });
    let (first, second, clicks) = cx.update(|w, a| {
        w.draw(a).clear(a);
        let pair = host.read(a).pair.read(a);
        (
            pair.ribbons[0].clone(),
            pair.ribbons[1].clone(),
            pair.clicks.clone(),
        )
    });
    cx.update(|w, a| {
        second.update(a, |r, cx| r.select_tab("view".into(), w, cx).unwrap());
        first.update(a, |r, cx| assert!(r.open_group(&"font".into(), w, cx)));
        w.draw(a).clear(a);
    });
    let hit = cx.update(|_, a| {
        let f = first.read(a).groups.open.as_ref().unwrap();
        let popup = f.scroll.anchor(f.content.items[0].target, 0., false);
        let other = second.read(a);
        let header = other.view.layout.headers[0].target;
        let behind = other.strip.anchor(header, 0., false);
        let overlap = popup.intersect(&behind);
        assert!(
            overlap.size.width > px(0.) && overlap.size.height > px(0.),
            "{popup:?} over {behind:?}"
        );
        overlap.center()
    });
    cx.simulate_click(hit, Default::default());
    cx.run_until_parked();
    assert_eq!(&*clicks.borrow(), &["0/bold"]);
    cx.update(|w, a| {
        for (r, checked) in [(&first, true), (&second, false)] {
            assert_eq!(
                r.read(a)
                    .session
                    .placement_state(&"bold".into())
                    .unwrap()
                    .checked,
                Some(checked)
            );
        }
        assert!(first.read(a).open_group_id().is_some());
        assert!(second.read(a).open_group_id().is_none());
        assert_eq!(
            second.read(a).session.selected_tab().unwrap().as_str(),
            "view"
        );
        second.update(a, |r, cx| r.select_tab("home".into(), w, cx).unwrap());
        assert!(Ribbon::focus_placement(&second, "paste".into(), w, a));
    });
    cx.simulate_keystrokes("escape");
    expect(cx, &second, "home");
    cx.update(|w, a| {
        first.update(a, |r, cx| r.set_suspended(true, w, cx));
        assert!(first.read(a).open_group_id().is_none());
        assert!(second.read(a).handles[&target("home")].is_focused(w));
    });
}

#[test]
fn inline_fitting_tracks_flex_siblings_on_the_first_frame_and_retains_focus() {
    use ribbonkit_core::{GroupReduction, GroupTier, ReducedSizes};
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| {
        let pair = cx.new(|cx| Host::new(w, cx, 2));
        let mut def = draft();
        let group = &mut def.tabs[0].groups[0];
        group.reduction = GroupReduction::ResizeThenCollapse;
        group.items.pop();
        for item in &mut group.items {
            item.size = ControlSize::Large;
            item.reduced_sizes = ReducedSizes::One(ControlSize::Medium);
        }
        let def = std::sync::Arc::new(def.build().unwrap());
        for r in pair.read(cx).ribbons.clone() {
            r.update(cx, |r, cx| r.replace_definition(def.clone(), w, cx));
        }
        Split { pair, width: 500. }
    });
    cx.simulate_accessibility_activation();
    let (first, other, clicks) = cx.update(|w, a| {
        w.draw(a).clear(a);
        let pair = host.read(a).pair.read(a);
        (
            pair.ribbons[0].clone(),
            pair.ribbons[1].clone(),
            pair.clicks.clone(),
        )
    });
    let (wide, narrow, warm) = cx.update(|_, a| {
        let r = first.read(a);
        let widths: Vec<_> = r.inline_widths().unwrap().collect();
        assert_eq!(widths.len(), 3, "{widths:?}");
        (
            widths[0].ceil(),
            widths[0].ceil() - 1.,
            r.diagnostics().unwrap(),
        )
    });
    let resize = |cx: &mut VisualTestContext, width: f32, tier: GroupTier| {
        cx.update(|w, a| {
            host.update(a, |h, cx| {
                h.width = width;
                cx.notify();
            });
            w.draw(a).clear(a);
            let r = first.read(a);
            let fit = r.inline_fit().unwrap();
            assert_eq!(fit.viewport, width - 28., "{fit:?}");
            assert_eq!(fit.groups[0].1, tier);
            assert_eq!(
                other.read(a).inline_fit().unwrap().groups[0].1,
                GroupTier::Full
            );
            let tree = w.debug_a11y_tree_json().unwrap();
            assert_eq!(tree.matches("Font options").count(), 2, "{tree}");
            assert_eq!(tree.matches("Bold").count(), 2);
            let rect = r.view.layout.groups[0].items[0].target;
            point(
                px(27. + rect.start + rect.width / 2.),
                px(13. + rect.top + rect.height / 2.),
            )
        })
    };
    let hit = resize(cx, narrow, GroupTier::Intermediate);
    cx.simulate_click(hit, Default::default());
    assert_eq!(&*clicks.borrow(), &["0/bold"]);
    cx.simulate_keystrokes("down");
    expect(cx, &first, "top");
    resize(cx, wide, GroupTier::Full);
    expect(cx, &first, "top");
    cx.simulate_keystrokes("right");
    expect(cx, &first, "middle");
    edge(cx, "space", true, false);
    let hit = resize(cx, narrow, GroupTier::Intermediate);
    edge(cx, "space", false, false);
    assert_eq!(clicks.borrow().len(), 1);
    cx.simulate_mouse_down(hit, MouseButton::Left, Default::default());
    for _ in 0..4 {
        resize(cx, wide, GroupTier::Full);
        resize(cx, narrow, GroupTier::Intermediate);
    }
    cx.simulate_mouse_up(hit, MouseButton::Left, Default::default());
    assert_eq!(clicks.borrow().len(), 1);
    expect(cx, &first, "bold");
    let stable = cx.update(|_, a| first.read(a).diagnostics().unwrap());
    assert_eq!(
        (
            stable.projections,
            stable.requests,
            stable.misses,
            stable.handles
        ),
        (warm.projections, warm.requests, warm.misses, warm.handles)
    );
    cx.run_until_parked();
    cx.update(|_, a| assert_eq!(first.read(a).diagnostics().unwrap(), stable));
}

fn draft() -> RibbonDraft {
    let mut home = Tab::new("home", "Home");
    let mut group = Group::new("font", "Font");
    group.layout = GroupLayout::Columns;
    for name in ["bold", "top", "middle", "bottom"] {
        let mut item = Placement::new(name, if name == "bold" { "toggle" } else { "edit" });
        if name != "bold" {
            item.size = ControlSize::Medium;
        }
        group.items.push(item);
    }
    let mut launcher = Launcher::new("more", "Font options");
    launcher.visible = true;
    group.launcher = Some(launcher);
    let mut last = Group::new("last", "Last");
    last.items.push(Placement::new("paste", "edit"));
    home.groups = vec![group, last];
    RibbonDraft {
        fields: Vec::new(),
        commands: vec![
            Command::new("toggle", "Bold", CommandKind::Toggle),
            Command::new("edit", "Edit", CommandKind::Action),
        ],
        tabs: vec![
            home,
            Tab::new("hidden", "Hidden"),
            Tab::new("disabled", "Disabled"),
            Tab::new("view", "View"),
        ],
    }
}

fn target(id: &str) -> Target {
    if matches!(id, "home" | "view" | "hidden" | "disabled") {
        Target::Tab(id.into())
    } else {
        Target::Placement(id.into())
    }
}

struct Host {
    before: FocusHandle,
    after: FocusHandle,
    ribbons: Vec<Entity<Ribbon>>,
    clicks: Rc<RefCell<Vec<String>>>,
    selections: usize,
    propagated: Vec<String>,
}

impl Host {
    fn new(window: &mut Window, cx: &mut Context<Self>, count: usize) -> Self {
        let before = cx.focus_handle().tab_stop(true);
        let after = cx.focus_handle().tab_stop(true);
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let definition = std::sync::Arc::new(draft().build().unwrap());
        let ribbons = (0..count)
            .map(|index| {
                let mut session = RibbonSession::new(definition.clone());
                session
                    .apply([
                        Update::Visible(target("hidden"), false),
                        Update::Enabled(target("disabled"), false),
                    ])
                    .unwrap();
                let options = RibbonOptions::try_new(&format!("editor{index}"), "Commands")
                    .unwrap()
                    .fallback_focus(before.clone())
                    .diagnostics(true);
                let log = clicks.clone();
                let ribbon = cx.new(|cx| {
                    Ribbon::new(session, options, window, cx, move |activation, _, _| {
                        log.borrow_mut()
                            .push(format!("{index}/{}", activation.placement));
                    })
                });
                cx.subscribe(&ribbon, |this, _, _: &SelectionChanged, _| {
                    this.selections += 1
                })
                .detach();
                ribbon
            })
            .collect();
        window.focus(&before, cx);
        Self {
            before,
            after,
            ribbons,
            clicks,
            selections: 0,
            propagated: vec![],
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .on_action(
                cx.listener(|this, _: &HostShortcut, _, _| this.propagated.push("shortcut".into())),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        w.focus_prev(cx)
                    } else {
                        w.focus_next(cx)
                    }
                } else {
                    this.propagated.push(event.keystroke.key.clone());
                }
            }))
            .child(div().id("before").track_focus(&self.before))
            .children(self.ribbons.iter().cloned())
            .child(div().id("after").track_focus(&self.after))
    }
}

fn focus(cx: &mut VisualTestContext, ribbon: &Entity<Ribbon>, id: &str) {
    cx.update(|w, a| {
        let h = ribbon.read(a).handles[&target(id)].clone();
        w.focus(&h, a);
    });
    cx.run_until_parked();
}

fn expect(cx: &mut VisualTestContext, ribbon: &Entity<Ribbon>, id: &str) {
    cx.run_until_parked();
    cx.update(|w, a| {
        let r = ribbon.read(a);
        assert_eq!(
            r.handles
                .iter()
                .find(|(_, h)| h.is_focused(w))
                .map(|(k, _)| k),
            Some(&target(id))
        );
    });
}

fn edge(cx: &mut VisualTestContext, key: &'static str, down: bool, held: bool) {
    let keystroke = Keystroke::parse(key).unwrap();
    if down {
        cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: held,
            prefer_character_input: false,
        });
    } else {
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

#[test]
fn late_attachment_exposes_only_the_current_panel_and_survives_an_empty_selection() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let ribbon = cx.update(|_, a| host.read(a).ribbons[0].clone());
    focus(cx, &ribbon, "bold");
    cx.simulate_accessibility_activation();
    let tree = |cx: &mut VisualTestContext| {
        cx.update(|w, a| {
            w.draw(a).clear(a);
            w.debug_a11y_tree_json().unwrap()
        })
    };
    let first = tree(cx);
    assert_eq!(first.matches("Font options").count(), 1);
    assert!(!first.contains("Hidden"));
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.select_tab("view".into(), w, cx).unwrap();
        })
    });
    let view = tree(cx);
    assert!(!view.contains("Font options"));
    assert!(view.contains("TabPanel"));
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.apply(
                ["home", "disabled", "view"].map(|id| Update::Visible(target(id), false)),
                w,
                cx,
            )
            .unwrap();
        })
    });
    let empty = tree(cx);
    assert!(!empty.contains("TabPanel"));
    assert!(!empty.contains("Font options"));
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.apply([Update::Visible(target("home"), true)], w, cx)
                .unwrap();
        })
    });
    assert_eq!(tree(cx).matches("Font options").count(), 1);
}

#[test]
fn localized_names_and_truncated_labels_preserve_identity_and_focus_until_rebinding() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 2));
    let (ribbon, sibling) = cx.update(|_, a| {
        let pair = &host.read(a).ribbons;
        (pair[0].clone(), pair[1].clone())
    });
    let mut definition = draft();
    definition.commands[0].label.localization_key = Some("bold".into());
    let full = "FormatPainterWithAVeryLongUnbrokenLabelThatNeedsSeveralMoreLines";
    let resources = RibbonResources::new("id-ID")
        .tab_list_name("Tab pita")
        .text("bold", full)
        .accessible_name(Target::Placement("more".into()), "Opsi fon lainnya")
        .accessible_name(Target::Command("edit".into()), "Salin");
    focus(cx, &ribbon, "bold");
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            let key = target("bold");
            let id = r.view.nodes[&key].id.clone();
            let provider = r.view.nodes[&key].element.clone();
            r.replace_definition(definition.clone().build().unwrap(), w, cx);
            r.set_name("Perintah", cx).unwrap();
            r.set_resources(resources, w, cx);
            r.set_direction(Direction::Rtl, cx);
            assert!(r.handles[&key].is_focused(w));
            let label = &r.view.nodes[&key];
            assert_eq!(label.id, id);
            assert_eq!(label.element, provider);
            assert_eq!(label.name.as_ref(), full);
            assert!(label.face.display.ends_with('…'), "{}", label.face.display);
            assert_eq!(
                r.view.nodes[&target("more")].name.as_ref(),
                "Opsi fon lainnya"
            );
            for copy in ["top", "paste"] {
                assert_eq!(r.view.nodes[&target(copy)].name.as_ref(), "Salin");
            }
            let sibling_label = &sibling.read(cx).view.nodes[&key];
            assert_ne!(sibling_label.id, id);
            assert_eq!(sibling_label.name.as_ref(), "Bold");
            definition.tabs[0].groups[0].items[0].control =
                ribbonkit_core::Control::Button("edit".into());
            r.replace_definition(definition.build().unwrap(), w, cx);
            assert_eq!(r.view.nodes[&key].id, id);
            assert_ne!(r.view.nodes[&key].element, provider);
            assert_eq!(r.view.nodes[&key].name.as_ref(), "Salin");
        })
    });
    expect(cx, &ribbon, "bold");
}

#[test]
fn physical_arrows_logical_home_end_and_launchers_in_both_directions() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut app = TestAppContext::single();
        let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
        let ribbon = cx.update(|_, a| host.read(a).ribbons[0].clone());
        cx.update(|_, a| ribbon.update(a, |r, cx| r.set_direction(direction, cx)));
        let (next, prev) = if direction == Direction::Ltr {
            ("right", "left")
        } else {
            ("left", "right")
        };
        for (key, id) in [
            ("tab", "home"),
            (next, "view"),
            ("down", "view"),
            (next, "home"),
            (prev, "view"),
            ("home", "home"),
            ("end", "view"),
            ("home", "home"),
            ("down", "bold"),
            (next, "middle"),
            ("up", "top"),
            ("down", "middle"),
            ("down", "bottom"),
            ("down", "more"),
            ("up", "bottom"),
            ("home", "bold"),
            ("end", "more"),
            (next, "paste"),
            (next, "paste"),
            (prev, "middle"),
            ("up", "top"),
            ("up", "home"),
            ("down", "bold"),
            ("escape", "home"),
        ] {
            cx.simulate_keystrokes(key);
            expect(cx, &ribbon, id);
        }
        cx.simulate_keystrokes("ctrl-d ctrl-5 x escape");
        cx.update(|w, a| {
            let h = host.read(a);
            assert!(h.before.is_focused(w));
            assert!(h.clicks.borrow().is_empty());
            assert_eq!(h.selections, 6);
            assert!(
                h.propagated
                    .ends_with(&["d".into(), "5".into(), "x".into()])
            );
        });
    }
}

#[test]
fn traversal_crosses_two_mounts_and_repairs_only_the_focused_one() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 2));
    let ribbons = cx.update(|_, a| host.read(a).ribbons.clone());
    let order = ["home", "bold", "top", "middle", "bottom", "more", "paste"];
    for r in &ribbons {
        for id in order {
            cx.simulate_keystrokes("tab");
            expect(cx, r, id);
        }
    }
    cx.simulate_keystrokes("tab");
    cx.update(|w, a| assert!(host.read(a).after.is_focused(w)));
    for r in ribbons.iter().rev() {
        for id in order.into_iter().rev() {
            cx.simulate_keystrokes("shift-tab");
            expect(cx, r, id);
        }
    }
    let first = &ribbons[0];
    focus(cx, first, "middle");
    let update = |cx: &mut VisualTestContext, index: usize, change| {
        cx.update(|w, a| ribbons[index].update(a, |r, cx| r.apply([change], w, cx).unwrap()));
    };
    update(cx, 1, Update::Visible(target("home"), false));
    expect(cx, first, "middle");
    update(cx, 0, Update::Enabled(target("middle"), false));
    expect(cx, first, "bottom");
    cx.simulate_keystrokes("up");
    expect(cx, first, "top");
    update(cx, 0, Update::Visible(Target::Group("font".into()), false));
    expect(cx, first, "paste");
    update(cx, 0, Update::Visible(Target::Group("font".into()), true));
    update(cx, 0, Update::Enabled(Target::Group("last".into()), false));
    expect(cx, first, "more");
    update(cx, 0, Update::Visible(target("home"), false));
    expect(cx, first, "view");
    update(cx, 0, Update::Visible(target("view"), false));
    cx.update(|w, a| assert!(host.read(a).before.is_focused(w)));
}

#[test]
fn bound_shortcut_interrupts_activation_and_unhandled_escape_reaches_host() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let ribbon = cx.update(|_, a| {
        a.bind_keys([gpui::KeyBinding::new("ctrl-d", HostShortcut, None)]);
        let ribbon = host.read(a).ribbons[0].clone();
        ribbon.update(a, |r, _| r.options.fallback = None);
        ribbon
    });
    focus(cx, &ribbon, "bold");
    edge(cx, "space", true, false);
    cx.simulate_keystrokes("ctrl-d");
    edge(cx, "space", false, false);
    cx.simulate_keystrokes("escape escape");
    expect(cx, &ribbon, "home");
    cx.update(|_, a| {
        assert_eq!(host.read(a).propagated, ["shortcut", "escape"]);
        assert!(host.read(a).clicks.borrow().is_empty());
    });
}

#[test]
fn key_edges_cancel_and_repeat_without_extra_clicks() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let (ribbon, clicks) =
        cx.update(|_, a| (host.read(a).ribbons[0].clone(), host.read(a).clicks.clone()));
    for key in ["space", "enter"] {
        focus(cx, &ribbon, "bold");
        edge(cx, key, true, false);
        cx.simulate_keystrokes("escape");
        expect(cx, &ribbon, "bold");
        edge(cx, key, true, true);
        edge(cx, key, false, false);
        edge(cx, key, true, false);
        cx.simulate_event(gpui::ModifiersChangedEvent {
            modifiers: gpui::Modifiers {
                control: true,
                ..Default::default()
            },
            capslock: Default::default(),
        });
        edge(cx, key, false, false);
        edge(cx, key, true, false);
        edge(cx, "a", false, false);
        edge(cx, key, false, false);
        edge(cx, key, true, false);
        focus(cx, &ribbon, "paste");
        focus(cx, &ribbon, "bold");
        edge(cx, key, false, false);
        edge(
            cx,
            if key == "space" {
                "ctrl-space"
            } else {
                "ctrl-enter"
            },
            true,
            false,
        );
        edge(cx, key, false, false);
        assert!(clicks.borrow().is_empty());
        for id in ["bold", "paste", "more", "view", "home"] {
            focus(cx, &ribbon, id);
            edge(cx, key, true, false);
            edge(cx, key, true, true);
            edge(cx, key, false, false);
            edge(cx, key, false, false);
        }
        assert_eq!(&*clicks.borrow(), &["0/bold", "0/paste", "0/more"]);
        clicks.borrow_mut().clear();
    }
    cx.update(|_, a| assert_eq!(host.read(a).selections, 4));
}

#[test]
fn selected_header_pairs_single_and_double_clicks_and_rechecks_permission() {
    use gpui::{MouseDownEvent, MouseUpEvent};
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 2));
    let ribbon = cx.update(|w, a| {
        let ribbon = host.read(a).ribbons[0].clone();
        ribbon.update(a, |r, cx| r.set_minimizable(true, w, cx));
        w.draw(a).clear(a);
        ribbon
    });
    let position = cx.update(|_, a| {
        let r = ribbon.read(a);
        let header = r.view.layout.headers[0].target;
        point(
            px(header.start + header.width / 2.),
            px(header.top + header.height / 2.),
        )
    });
    let down = |cx: &mut VisualTestContext, click_count| {
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count,
            first_mouse: false,
        });
    };
    let up = |cx: &mut VisualTestContext, click_count| {
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count,
        });
    };
    let check = |cx: &mut VisualTestContext, expected| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let r = ribbon.read(a);
            assert_eq!((r.is_minimized(), r.is_temporary_body_open()), expected);
            let pair = host.read(a);
            assert!(!pair.ribbons[1].read(a).is_minimized());
            assert!(pair.clicks.borrow().is_empty());
            assert_eq!(pair.selections, 0);
        });
    };
    cx.simulate_mouse_move(position, None, Default::default());
    down(cx, 1);
    up(cx, 1);
    check(cx, (false, false));
    down(cx, 2);
    up(cx, 2);
    check(cx, (true, false));
    down(cx, 1);
    check(cx, (true, false));
    cx.simulate_keystrokes("escape");
    up(cx, 1);
    check(cx, (true, false));
    down(cx, 1);
    up(cx, 1);
    check(cx, (true, true));
    down(cx, 2);
    up(cx, 2);
    check(cx, (false, false));
    down(cx, 2);
    cx.update(|w, a| ribbon.update(a, |r, cx| r.set_minimizable(false, w, cx)));
    up(cx, 2);
    check(cx, (false, false));
    down(cx, 2);
    up(cx, 2);
    check(cx, (false, false));
}

#[test]
fn temporary_tab_order_resumes_at_the_dock_and_host_focus_is_never_stolen() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let ribbon = cx.update(|w, a| {
        let ribbon = host.read(a).ribbons[0].clone();
        ribbon.update(a, |r, cx| {
            r.set_minimizable(true, w, cx);
            r.set_minimized(true, w, cx);
            assert!(!r.open_temporary_body("hidden".into(), w, cx));
            assert!(!r.open_temporary_body("disabled".into(), w, cx));
            assert!(r.open_temporary_body("home".into(), w, cx));
        });
        ribbon
    });
    expect(cx, &ribbon, "bold");
    cx.simulate_keystrokes("tab");
    expect(cx, &ribbon, "top");
    cx.simulate_keystrokes("shift-tab shift-tab");
    expect(cx, &ribbon, "home");
    cx.simulate_keystrokes("down");
    expect(cx, &ribbon, "bold");
    focus(cx, &ribbon, "paste");
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    cx.update(|w, a| {
        assert!(host.read(a).after.is_focused(w));
        assert!(!ribbon.read(a).is_temporary_body_open());
        ribbon.update(a, |r, cx| {
            assert!(r.open_temporary_body("home".into(), w, cx))
        });
    });
    expect(cx, &ribbon, "bold");
    cx.update(|w, a| w.focus(&host.read(a).before.clone(), a));
    cx.run_until_parked();
    cx.update(|w, a| {
        w.draw(a).clear(a);
        assert!(!ribbon.read(a).is_temporary_body_open());
        assert!(host.read(a).before.is_focused(w));
    });
    cx.simulate_keystrokes("tab tab");
    cx.update(|w, a| {
        assert!(
            ribbon
                .read(a)
                .minimize
                .toggle
                .as_ref()
                .unwrap()
                .is_focused(w)
        )
    });
    edge(cx, "space", true, false);
    edge(cx, "space", false, false);
    cx.update(|_, a| assert!(!ribbon.read(a).is_minimized()));
}

#[test]
fn short_temporary_body_reveals_focus_and_repeated_openings_keep_the_cache_bounded() {
    use gpui::{Bounds, size};
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    cx.simulate_resize(size(px(164.), px(101.)));
    let ribbon = cx.update(|w, a| {
        let ribbon = host.read(a).ribbons[0].clone();
        ribbon.update(a, |r, cx| {
            // This fixture asserts zero frame requests even during entry.
            r.set_reduce_motion(true, cx);
            assert!(r.set_minimized(true, w, cx));
        });
        w.draw(a).clear(a);
        ribbon
    });
    let closed = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let r = ribbon.read(a);
            assert_eq!(r.scroll_state().body.bounds, Bounds::default());
            let d = r.diagnostics().unwrap();
            (d.entries, d.requests, d.handles, d.motion_requests)
        })
    };
    let baseline = closed(cx);
    for _ in 0..5 {
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.open_temporary_body("home".into(), w, cx));
            })
        });
        expect(cx, &ribbon, "bold");
        cx.update(|w, a| assert!(Ribbon::focus_placement(&ribbon, "more".into(), w, a)));
        expect(cx, &ribbon, "more");
        cx.update(|w, a| {
            w.draw(a).clear(a);
            let r = ribbon.read(a);
            let layout = &r.view.layout;
            let row = r
                .options
                .theme
                .metrics()
                .frame(layout, layout.body.width)
                .row;
            let launcher = layout.groups[0].launcher.as_ref().unwrap().target;
            let visible = r.body.anchor(launcher, row.top, false);
            assert_eq!(visible.size.height, px(launcher.height));
            assert!(visible.bottom() <= w.viewport_size().height);
            assert!(r.scroll_state().body.bounds.size.height < px(row.height));
        });
        cx.simulate_keystrokes("escape");
        expect(cx, &ribbon, "home");
        assert_eq!(closed(cx), baseline);
    }
    cx.simulate_resize(size(px(164.), px(320.)));
    cx.update(|w, a| {
        let r = ribbon.read(a);
        let clip = Bounds::new(Default::default(), w.viewport_size());
        let dock = Bounds::new(point(px(-8.), px(268.)), size(px(180.), px(38.)));
        let body = r.temporary_bounds(dock, clip, w).unwrap();
        assert_eq!(body.bottom(), dock.top());
        assert_eq!((body.left(), body.right()), (px(0.), px(164.)));
        assert!(r.temporary_bounds(dock, Bounds::default(), w).is_none());
    });
}

#[test]
fn pointer_requires_matching_edges_and_cancels_on_capture_loss_signals() {
    use MouseButton::{Left, Right};
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut app = TestAppContext::single();
        let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
        let (ribbon, clicks) =
            cx.update(|_, a| (host.read(a).ribbons[0].clone(), host.read(a).clicks.clone()));
        cx.update(|_, a| ribbon.update(a, |r, cx| r.set_direction(direction, cx)));
        cx.run_until_parked();
        let (hit, other) = cx.update(|w, a| {
            let r = ribbon.read(a);
            let center = |rect: ribbonkit_themes::Rect| {
                point(
                    px(rect.left(direction, w.viewport_size().width.into()) + rect.width / 2.),
                    px(rect.top + rect.height / 2.),
                )
            };
            (
                center(r.view.layout.groups[0].items[0].target),
                center(r.view.layout.groups[1].items[0].target),
            )
        });
        let warm = cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
        cx.simulate_mouse_move(hit, None, Default::default());
        let outside = point(px(-30.), px(-20.));
        let down =
            |cx: &mut VisualTestContext| cx.simulate_mouse_down(hit, Left, Default::default());
        let release =
            |cx: &mut VisualTestContext| cx.simulate_mouse_up(hit, Left, Default::default());
        down(cx);
        cx.simulate_mouse_move(outside, Left, Default::default());
        cx.simulate_mouse_move(hit, Left, Default::default());
        release(cx);
        assert_eq!(&*clicks.borrow(), &["0/bold"]);
        down(cx);
        cx.simulate_mouse_up(other, Left, Default::default());
        assert_eq!(clicks.borrow().len(), 1, "neighbor");
        down(cx);
        cx.simulate_mouse_up(outside, Left, Default::default());
        release(cx);
        cx.simulate_mouse_down(hit, Right, Default::default());
        cx.simulate_mouse_up(hit, Right, Default::default());
        down(cx);
        cx.simulate_mouse_up(hit, Right, Default::default());
        release(cx);
        assert_eq!(clicks.borrow().len(), 1, "outside and mismatched up");
        down(cx);
        cx.simulate_mouse_move(other, None, Default::default());
        release(cx);
        assert_eq!(clicks.borrow().len(), 1, "buttonless move");
        cx.run_until_parked();
        let after = cx.update(|_, a| ribbon.read(a).diagnostics().unwrap());
        assert!(after.renders > warm.renders);
        assert_eq!(after.requests, warm.requests);
        assert_eq!(after.misses, warm.misses);
        assert_eq!(after.entries, warm.entries);
        assert_eq!(after.handles, warm.handles);
        down(cx);
        cx.simulate_keystrokes("escape");
        release(cx);
        assert_eq!(clicks.borrow().len(), 1, "escape");
        down(cx);
        cx.update(|_, a| {
            ribbon.update(a, |r, cx| {
                assert!(r.cancel_press(cx));
                assert!(!r.cancel_press(cx));
            })
        });
        release(cx);
        assert_eq!(clicks.borrow().len(), 1, "forwarded capture loss");
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        cx.update(|w, _| assert!(w.is_window_active()));
        down(cx);
        cx.deactivate_window();
        cx.update(|w, a| {
            assert!(!w.is_window_active());
            assert!(ribbon.read(a).press.is_none());
        });
        release(cx);
        assert_eq!(&*clicks.borrow(), &["0/bold"]);
        cx.update(|_, a| assert!(ribbon.read(a).press.is_none()));
    }
}

#[test]
fn layout_and_replacement_keep_eligible_focus_and_repair_in_previous_order() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let ribbon = cx.update(|_, a| host.read(a).ribbons[0].clone());
    focus(cx, &ribbon, "middle");
    let handle = cx.update(|_, a| ribbon.read(a).handles[&target("middle")].clone());
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            let mut replacement = draft();
            replacement.tabs[0].groups[0].items.swap(0, 2);
            r.replace_definition(replacement.build().unwrap(), w, cx);
            r.set_resources(crate::RibbonResources::new("id-ID"), w, cx);
            r.set_direction(Direction::Rtl, cx);
            r.set_theme(
                ribbonkit_themes::Office2024 {
                    density: ribbonkit_themes::Density::Touch,
                    ..Default::default()
                }
                .resolve(),
                w,
                cx,
            );
        })
    });
    cx.simulate_scale_factor_change(1.25);
    expect(cx, &ribbon, "middle");
    cx.update(|w, a| {
        assert!(handle.is_focused(w));
        ribbon.update(a, |r, cx| {
            // Old order is middle, top, bold, bottom. The new order starts
            // with bold. Repair should still prefer top.
            let mut replacement = draft();
            replacement.tabs[0].groups[0].items.remove(2);
            r.replace_definition(replacement.build().unwrap(), w, cx);
        });
    });
    expect(cx, &ribbon, "top");
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            let mut replacement = draft();
            let home = replacement.tabs.remove(0);
            replacement.tabs.last_mut().unwrap().groups = home.groups;
            r.replace_definition(replacement.build().unwrap(), w, cx);
        })
    });
    expect(cx, &ribbon, "view");
    cx.update(|w, a| {
        ribbon.update(a, |r, cx| {
            r.options.fallback = None;
            r.apply([Update::Enabled(target("view"), false)], w, cx)
                .unwrap();
            assert!(w.focused(cx).is_none());
        })
    });
}

#[test]
fn stale_routes_and_rapid_pointer_edges_do_not_cross_generations() {
    use gpui::{InputEvent, MouseDownEvent, MouseUpEvent};
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    let (ribbon, clicks) =
        cx.update(|_, a| (host.read(a).ribbons[0].clone(), host.read(a).clicks.clone()));
    let position = cx.update(|w, a| {
        w.draw(a).clear(a);
        let rect = ribbon.read(a).view.layout.groups[0].items[0].target;
        point(
            px(rect.start + rect.width / 2.),
            px(rect.top + rect.height / 2.),
        )
    });
    let button = MouseButton::Left;
    let modifiers = Default::default();
    let down = || {
        MouseDownEvent {
            position,
            button,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input()
    };
    let up = || {
        MouseUpEvent {
            position,
            button,
            modifiers,
            click_count: 1,
        }
        .to_platform_input()
    };
    cx.update(|w, a| {
        w.dispatch_event(down(), a);
        w.dispatch_event(up(), a);
        w.dispatch_event(down(), a);
    });
    assert_eq!(&*clicks.borrow(), &["0/bold"]);
    cx.update(|w, a| {
        w.dispatch_event(up(), a);
    });
    assert_eq!(&*clicks.borrow(), &["0/bold", "0/bold"]);
    clicks.borrow_mut().clear();
    for change in 0..5 {
        cx.update(|w, a| {
            w.draw(a).clear(a);
            w.dispatch_event(down(), a);
            ribbon.update(a, |r, cx| {
                assert!(r.press.is_some());
                match change {
                    0 | 1 => {
                        for value in [false, true] {
                            let update = if change == 0 {
                                Update::Enabled(target("bold"), value)
                            } else {
                                Update::Visible(target("bold"), value)
                            };
                            r.apply([update], w, cx).unwrap();
                        }
                    }
                    2 => {
                        r.set_suspended(true, w, cx);
                        r.set_suspended(false, w, cx);
                    }
                    3 => {
                        r.select_tab("view".into(), w, cx).unwrap();
                        r.select_tab("home".into(), w, cx).unwrap();
                    }
                    _ => {
                        let mut replacement = draft();
                        replacement.tabs[0].groups[0].items[0].control =
                            ribbonkit_core::Control::Button("edit".into());
                        r.replace_definition(replacement.build().unwrap(), w, cx);
                    }
                }
            });
            w.dispatch_event(up(), a);
        });
        assert!(clicks.borrow().is_empty());
    }
}

#[test]
fn host_activation_uses_live_placements_and_respects_disabled_and_suspended_state() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| Host::new(w, cx, 1));
    cx.update(|w, a| {
        let ribbon = host.read(a).ribbons[0].clone();
        assert!(Ribbon::focus_placement(&ribbon, "bold".into(), w, a));
        assert!(Ribbon::activate_placement(&ribbon, "bold".into(), w, a));
        assert_eq!(
            ribbon
                .read(a)
                .session()
                .placement_state(&"bold".into())
                .unwrap()
                .checked,
            Some(true)
        );
        ribbon.update(a, |r, cx| {
            r.apply([Update::Enabled(target("bold"), false)], w, cx)
                .unwrap()
        });
        for id in ["bold", "unknown"] {
            assert!(!Ribbon::focus_placement(&ribbon, id.into(), w, a));
            assert!(!Ribbon::activate_placement(&ribbon, id.into(), w, a));
        }
        ribbon.update(a, |r, cx| r.set_suspended(true, w, cx));
        assert!(!Ribbon::activate_placement(&ribbon, "more".into(), w, a));
        ribbon.update(a, |r, cx| r.set_suspended(false, w, cx));
        assert!(Ribbon::activate_placement(&ribbon, "more".into(), w, a));
        ribbon.update(a, |r, cx| r.select_tab("view".into(), w, cx).unwrap());
        assert!(!Ribbon::activate_placement(&ribbon, "more".into(), w, a));
        assert_eq!(*host.read(a).clicks.borrow(), ["0/bold", "0/more"]);
    });
}
