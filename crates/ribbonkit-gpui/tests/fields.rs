//! Public host integration. The field faces themselves arrive in later slices.
#[path = "../../../fixtures/fields.rs"]
mod fixture;

use gpui::{App, Context, Entity, TestAppContext, WeakEntity, Window, div, prelude::*};
use ribbonkit_core::{
    FieldValue, Label, RibbonSession, ValueChanged, ValueDecision as Decision,
    ValueOutcome as Outcome, ValueReason,
};
use ribbonkit_gpui::{Ribbon, RibbonOptions};

fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.into())
}

struct Editor {
    ribbon: Entity<Ribbon>,
}

struct Workspace {
    editor: Option<Editor>,
    sibling: Option<Entity<Ribbon>>,
    changes: Vec<ValueChanged>,
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ribbon = cx.new(|cx| {
            Ribbon::new(
                RibbonSession::new(fixture::controls().build().unwrap()),
                RibbonOptions::try_new("editor", "Controls").unwrap(),
                window,
                cx,
                |_, _, _| panic!("field changes must never issue a click"),
            )
        });
        cx.subscribe(&ribbon, |this, ribbon, change: &ValueChanged, cx| {
            // The event is delivered after the update releases the ribbon.
            let session = ribbon.read(cx).session();
            for copy in ["size.main", "size.copy"] {
                assert_eq!(session.placement_value(&copy.into()), Some(&change.value));
            }
            this.changes.push(change.clone());
        })
        .detach();
        Self {
            editor: Some(Editor { ribbon }),
            sibling: None,
            changes: vec![],
        }
    }

    fn ribbon(&self) -> &Entity<Ribbon> {
        &self.editor.as_ref().unwrap().ribbon
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .children(self.editor.as_ref().map(|editor| editor.ribbon.clone()))
            .children(self.sibling.clone())
    }
}

fn enter(ribbon: &WeakEntity<Ribbon>, value: &str, w: &mut Window, a: &mut App) -> Outcome {
    Ribbon::propose_value(
        ribbon,
        "size.main".into(),
        text(value),
        ValueReason::Enter,
        w,
        a,
    )
    .unwrap()
}

#[test]
fn canonical_change_is_published_once_and_a_reentrant_write_supersedes_revision_eight() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(Workspace::new);
    let weak = cx.update(|_, a| {
        let ribbon = host.read(a).ribbon().clone();
        ribbon.update(a, |r, cx| {
            for size in 6..=12 {
                assert!(
                    r.apply_values([("size".into(), text(&size.to_string()))], cx)
                        .unwrap()
                );
            }
            let weak = cx.weak_entity();
            r.set_value_policy(move |request, _, a| {
                assert_eq!(request.reason, ValueReason::Enter);
                assert_eq!(request.placement.as_str(), "size.main");
                assert_eq!(request.field.as_str(), "size");
                match request.revision {
                    7 => {
                        assert_eq!(request.previous, text("12"));
                        assert_eq!(request.candidate, text("14"));
                        Decision::Replace(text("14 pt"))
                    }
                    8 => {
                        assert_eq!(request.previous, text("14 pt"));
                        weak.update(a, |r, cx| {
                            r.apply_values([("size".into(), text("16 pt"))], cx)
                        })
                        .unwrap()
                        .unwrap();
                        Decision::Accept
                    }
                    _ => panic!("unexpected policy invocation"),
                }
            });
        });
        ribbon.downgrade()
    });
    cx.update(|w, a| {
        assert!(host.read(a).changes.is_empty());
        let Outcome::Accepted(change) = enter(&weak, "14", w, a) else {
            panic!("expected a change")
        };
        assert_eq!(change.revision, 8);
        assert_eq!(change.previous, text("12"));
        assert_eq!(change.value, text("14 pt"));
    });
    cx.update(|w, a| {
        assert_eq!(host.read(a).changes.len(), 1);
        assert_eq!(enter(&weak, "15", w, a), Outcome::Stale);
    });
    cx.update(|_, a| {
        let host = host.read(a);
        assert_eq!(host.changes.len(), 1);
        let session = host.ribbon().read(a).session();
        assert_eq!(session.revision(&"size".into()), Some(9));
        assert_eq!(
            session.placement_value(&"size.copy".into()),
            Some(&text("16 pt"))
        );
    });
}

#[test]
fn rejected_canceled_replaced_and_suspended_edits_are_silent() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(Workspace::new);
    cx.update(|w, a| {
        let ribbon = host.read(a).ribbon().clone();
        let weak = ribbon.downgrade();
        ribbon.update(a, |r, cx| {
            let target = cx.weak_entity();
            r.set_value_policy(move |request, w, a| {
                if request.candidate == text("reject") {
                    return Decision::Reject(Label::new("Invalid size"));
                }
                if request.candidate == text("cancel") {
                    return Decision::Cancel;
                }
                target
                    .update(a, |r, cx| {
                        if request.candidate == text("replace") {
                            r.replace_definition(fixture::controls().build().unwrap(), w, cx);
                        } else {
                            r.set_suspended(true, w, cx);
                            r.set_suspended(false, w, cx);
                        }
                    })
                    .unwrap();
                Decision::Accept
            });
        });
        assert_eq!(
            enter(&weak, "reject", w, a),
            Outcome::Rejected(Label::new("Invalid size"))
        );
        assert_eq!(enter(&weak, "cancel", w, a), Outcome::Canceled);
        assert_eq!(enter(&weak, "replace", w, a), Outcome::Stale);
        assert_eq!(enter(&weak, "suspend", w, a), Outcome::Stale);
        ribbon.update(a, |r, _| r.clear_value_policy());
        assert_eq!(enter(&weak, "10", w, a), Outcome::Unchanged);
    });
    cx.update(|w, a| {
        assert!(host.read(a).changes.is_empty());
        let weak = host.read(a).ribbon().downgrade();
        assert!(matches!(enter(&weak, "11", w, a), Outcome::Accepted(_)));
    });
    cx.update(|_, a| assert_eq!(host.read(a).changes.len(), 1));
}

#[test]
fn rejecting_a_blur_does_not_reclaim_focus_from_a_sibling_ribbon() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(|w, cx| {
        let mut host = Workspace::new(w, cx);
        host.sibling = Some(cx.new(|cx| {
            Ribbon::new(
                RibbonSession::new(fixture::controls().build().unwrap()),
                RibbonOptions::try_new("second", "Second ribbon").unwrap(),
                w,
                cx,
                |_, _, _| panic!("focus transfer issued a click"),
            )
        }));
        host
    });
    cx.update(|w, a| {
        w.draw(a).clear(a);
        let first = host.read(a).ribbon().clone();
        let second = host.read(a).sibling.clone().unwrap();
        assert!(Ribbon::focus_tab(&first, "controls".into(), w, a));
        let sibling = second.downgrade();
        first.update(a, |r, _| {
            r.set_value_policy(move |request, w, a| {
                assert_eq!(request.reason, ValueReason::Blur);
                assert!(Ribbon::focus_tab(
                    &sibling.upgrade().unwrap(),
                    "other".into(),
                    w,
                    a
                ));
                Decision::Reject(Label::new("Invalid"))
            })
        });
        let outcome = Ribbon::propose_value(
            &first.downgrade(),
            "size.main".into(),
            text("bad"),
            ValueReason::Blur,
            w,
            a,
        )
        .unwrap();
        assert!(matches!(outcome, Outcome::Rejected(_)));
        assert_eq!(first.read(a).focused_target(w), None);
        assert_eq!(
            second.read(a).focused_target(w),
            Some(ribbonkit_core::Target::Tab("other".into()))
        );
        for ribbon in [first, second] {
            assert_eq!(
                ribbon.read(a).session().value(&"size".into()),
                Some(&text("10"))
            );
        }
    });
    cx.update(|_, a| assert!(host.read(a).changes.is_empty()));
}

#[test]
fn destroying_the_editor_during_validation_discards_the_reply() {
    let mut app = TestAppContext::single();
    let (host, cx) = app.add_window_view(Workspace::new);
    let weak = cx.update(|_, a| {
        let ribbon = host.read(a).ribbon().clone();
        let workspace = host.downgrade();
        ribbon.update(a, |r, _| {
            r.set_value_policy(move |_, _, a| {
                workspace
                    .update(a, |this, cx| {
                        this.editor = None;
                        cx.notify();
                    })
                    .unwrap();
                Decision::Accept
            })
        });
        ribbon.downgrade()
    });
    cx.update(|w, a| {
        assert_eq!(enter(&weak, "11", w, a), Outcome::Stale);
        assert!(host.read(a).editor.is_none());
        assert!(weak.upgrade().is_none());
    });
    cx.update(|_, a| assert!(host.read(a).changes.is_empty()));
}
