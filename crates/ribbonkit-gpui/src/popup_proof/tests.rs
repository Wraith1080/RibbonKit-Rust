use super::*;
use crate::RibbonOptions;
use gpui::{Entity, MouseButton, TestAppContext, VisualTestContext, div};
use ribbonkit_core::{
    Command, CommandKind, Group, GroupReduction, Placement, RibbonDraft, RibbonSession, Tab,
};

#[test]
fn prefix_includes_the_root_and_every_opening_epoch() {
    let path = Path {
        generation: 7,
        body: Some(1),
        group: 9,
        cards: vec![12, 14],
    };
    let parent = Path {
        cards: vec![12],
        ..path.clone()
    };
    assert!(path.contains(&parent));
    assert!(!parent.contains(&path));
    assert!(!path.contains(&Path {
        cards: vec![13],
        ..parent.clone()
    }));
    assert!(!path.contains(&Path {
        generation: 8,
        ..parent.clone()
    }));
    assert!(!path.contains(&Path {
        body: Some(2),
        ..parent.clone()
    }));
    assert!(!path.contains(&Path {
        group: 10,
        ..parent
    }));
}

#[test]
fn overlapping_seam_belongs_to_the_last_card() {
    let bounds = |x| BoxPx::new(point(px(x), px(0.)), size(px(40.), px(20.)));
    let hit = |x| {
        top_hit(
            [bounds(0.), bounds(35.), bounds(70.)].into_iter(),
            point(px(x), px(10.)),
        )
    };
    assert_eq!(hit(34.), Some(0));
    assert_eq!(hit(36.), Some(1));
    assert_eq!(hit(72.), Some(2));
    assert_eq!(hit(111.), None);
}

struct Clipped(Entity<Ribbon>);
impl Render for Clipped {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(132.)).overflow_hidden().child(self.0.clone())
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, a| w.draw(a).clear(a));
}

#[test]
fn child_hits_escape_and_reentrant_delivery_are_scoped_to_the_current_branch() {
    for replace in [false, true] {
        let mut app = TestAppContext::single();
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let (host, cx) = app.add_window_view(|w, cx: &mut Context<Clipped>| {
            let mut group = Group::new("tools", "Tools");
            group.reduction = GroupReduction::Collapse;
            group.items = (0..4)
                .map(|i| Placement::new(format!("p{i}"), "action"))
                .collect();
            let mut tab = Tab::new("home", "Home");
            tab.groups.push(group);
            let kind = if replace {
                CommandKind::Action
            } else {
                CommandKind::Toggle
            };
            let draft = RibbonDraft {
                fields: Vec::new(),
                tabs: vec![tab],
                commands: vec![Command::new("action", "Layout", kind)],
            };
            Clipped(cx.new(|cx: &mut Context<Ribbon>| {
                let owner = cx.weak_entity();
                let mut r = Ribbon::new(
                    RibbonSession::new(draft.build().unwrap()),
                    RibbonOptions::try_new("test", "Test")
                        .unwrap()
                        .minimizable(true)
                        .reduce_motion(true),
                    w,
                    cx,
                    move |event, w, a| {
                        assert_eq!(event.placement.as_str(), "p0");
                        counter.set(counter.get() + 1);
                        if replace {
                            owner
                                .update(a, |r, cx| {
                                    r.set_depth(0, w, cx);
                                    r.set_depth(2, w, cx);
                                })
                                .unwrap();
                        }
                    },
                );
                r.enable_popup_proof("p0".into());
                r.set_minimized(true, w, cx);
                r
            }))
        });
        cx.simulate_resize(size(px(750.), px(490.)));
        draw(cx);
        let ribbon = cx.update(|w, a| {
            let ribbon = host.read(a).0.clone();
            ribbon.update(a, |r, cx| {
                assert!(r.open_temporary_body("home".into(), w, cx))
            });
            ribbon
        });
        draw(cx);
        cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.open_group(&"tools".into(), w, cx))));
        draw(cx);
        let at = |cx: &mut VisualTestContext, index: usize| {
            cx.update(|_, a| {
                let r = ribbon.read(a);
                let bounds = r.proof().unwrap().levels[index].bounds.get();
                assert!(bounds.size.width > px(0.));
                bounds.center()
            })
        };
        let check = |cx: &mut VisualTestContext, index: usize| {
            draw(cx);
            cx.update(|w, a| {
                let r = ribbon.read(a);
                assert!(r.is_temporary_body_open());
                let proof = r.proof().unwrap();
                assert_eq!(proof.levels.len(), index + 1);
                assert!(proof.levels[index].focus.is_focused(w));
            });
        };
        for index in 0..2 {
            let p = at(cx, index);
            cx.simulate_click(p, Default::default());
            check(cx, index + 1);
        }
        let child = at(cx, 2);
        let margins = cx.update(|_, a| {
            let r = ribbon.read(a);
            let rect = r.proof().unwrap().levels[2].bounds.get();
            // Just inside the padding on each side, accounting for the card border.
            let m = r.options.theme.metrics().flyout;
            let inset = px(m.border + m.padding.start - 1.);
            [
                point(rect.left() + inset, child.y),
                point(rect.right() - inset, child.y),
                point(child.x, rect.top() + inset),
                point(child.x, rect.bottom() - inset),
            ]
        });
        for margin in margins {
            cx.simulate_click(margin, Default::default());
            check(cx, 2);
            assert_eq!(calls.get(), 0, "the card margin must not run the command");
        }
        let old = cx.update(|_, a| {
            let r = ribbon.read(a);
            assert!(!r.groups.open.as_ref().unwrap().bounds.contains(&child));
            r.proof_path().unwrap()
        });
        cx.simulate_click(child, Default::default());
        check(cx, 2);
        assert_eq!(calls.get(), 1);
        cx.update(|_, a| assert_eq!(ribbon.read(a).proof_live(&old), !replace));
        cx.simulate_keystrokes("escape");
        check(cx, 1);
        let parent = at(cx, 1);
        cx.simulate_click(parent, Default::default());
        check(cx, 2);
        cx.simulate_mouse_down(child, MouseButton::Left, Default::default());
        cx.update(|w, a| {
            ribbon.update(a, |r, cx| {
                r.set_depth(0, w, cx);
                r.set_depth(2, w, cx);
            })
        });
        draw(cx);
        cx.simulate_mouse_up(child, MouseButton::Left, Default::default());
        check(cx, 2);
        assert_eq!(calls.get(), 1, "a retired press reached the replacement");
        cx.simulate_click(parent, Default::default());
        check(cx, 1);
        cx.simulate_keystrokes("escape");
        check(cx, 0);
        cx.simulate_keystrokes("escape");
        draw(cx);
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert_eq!(r.focused_target(w), Some(Target::Group("tools".into())));
            assert!(r.open_group_id().is_none());
        });
        cx.simulate_keystrokes("escape");
        draw(cx);
        cx.update(|w, a| {
            let r = ribbon.read(a);
            assert_eq!(r.focused_target(w), Some(Target::Tab("home".into())));
            assert!(!r.is_temporary_body_open());
        });
        cx.simulate_keystrokes("down down");
        draw(cx);
        cx.update(|w, a| ribbon.update(a, |r, cx| r.set_depth(2, w, cx)));
        check(cx, 2);
        cx.simulate_click(point(px(700.), px(450.)), Default::default());
        draw(cx);
        cx.update(|_, a| assert!(!ribbon.read(a).is_temporary_body_open()));
        assert_eq!(calls.get(), 1);
    }
}
