//! Field authoring and transaction contracts through the public API.
#[path = "../../../fixtures/fields.rs"]
mod fixture;

use fixture::controls;
use ribbonkit_core::{
    CheckState, ChoiceCatalog, ChoiceItem, Command, CommandKind, Control,
    DefinitionErrorKind as Error, FieldId, FieldKind, FieldValue, Input, ItemId, Label, Location,
    RibbonDraft, RibbonSession, SessionError, Target, Update, ValueDecision as Decision,
    ValueError, ValueOutcome as Outcome, ValueProblem, ValueReason,
};
use std::sync::Arc;

fn text(s: &str) -> FieldValue {
    FieldValue::Text(s.into())
}

fn selected(id: &str) -> FieldValue {
    FieldValue::Selected(id.into())
}

fn session() -> RibbonSession {
    RibbonSession::new(controls().build().unwrap())
}

fn catalog<'a>(draft: &'a mut RibbonDraft, id: &str) -> &'a mut ChoiceCatalog {
    let field = draft
        .fields
        .iter_mut()
        .find(|f| f.id.as_str() == id)
        .unwrap();
    let FieldKind::Choice(c) = &mut field.kind else {
        panic!("expected a choice field")
    };
    c
}

#[test]
fn controls_round_trip_with_local_namespaces_and_distinct_occurrences() {
    let draft = controls();
    let def = draft.clone().build().unwrap();
    assert_eq!(def.fields(), draft.fields);
    for item in &draft.tabs[0].groups[0].items {
        let route = def.resolve(&item.id).unwrap();
        let field = def.field(item.field_id().unwrap()).unwrap();
        assert_eq!(route.field, Some(field));
        assert_eq!(route.label, &field.label);
        assert!(route.command.is_none() && item.command_id().is_none() && item.menu().is_none());
    }
    let medium = "medium".into();
    assert_eq!(
        def.choice(&"spacing".into(), &medium)
            .unwrap()
            .label
            .fallback,
        "1.5 lines"
    );
    assert_eq!(
        def.choice(&"font".into(), &medium).unwrap().label.fallback,
        "Medium"
    );
    assert_eq!(def.into_draft(), draft);
}

#[test]
fn invalid_defaults_and_unrepresentable_bindings_are_diagnosed_before_mount() {
    for (index, bad, problem) in [
        (0, text("line\nbreak"), ValueProblem::Multiline),
        (1, text("Mixed"), ValueProblem::WrongKind),
        (2, FieldValue::Empty, ValueProblem::EmptyNotAllowed),
        (
            2,
            FieldValue::CustomText("double".into()),
            ValueProblem::CustomTextNotAllowed,
        ),
        (3, selected("Title"), ValueProblem::UnknownItem),
        (
            4,
            FieldValue::CustomText("A\u{2028}B".into()),
            ValueProblem::Multiline,
        ),
    ] {
        let mut draft = controls();
        draft.fields[index].default = bad;
        let errors = draft.build().unwrap_err();
        assert_eq!(errors.0.len(), 1);
        assert_eq!(errors.0[0].location, Location::Field(index));
        assert_eq!(errors.0[0].kind, Error::InvalidDefault(problem));
    }
    for control in [
        Control::RadioSet("font".into()),
        Control::Gallery("font".into()),
        Control::ComboBox {
            field: "font".into(),
            editable: false,
        },
        Control::ThreeState("size".into()),
    ] {
        let mut draft = controls();
        draft.tabs[0].groups[0].items[0].control = control;
        assert_eq!(
            draft.validate().unwrap_err().0[0].kind,
            Error::IncompatibleField
        );
    }
}

#[test]
fn catalog_reports_collisions_bad_categories_and_dangling_fields() {
    let mut draft = controls();
    draft
        .commands
        .push(Command::new("mixed", "Click", CommandKind::Action));
    let styles = catalog(&mut draft, "style");
    styles.categories.push(styles.categories[0].clone());
    styles.items.push(styles.items[0].clone());
    styles.items[0].category = Some("missing".into());
    styles.items[0].secondary = Some(Label::new(" "));
    let items = &mut draft.tabs[0].groups[0].items;
    items[0].control = Control::ThreeState(" ".into());
    items[1].control = Control::RadioSet("missing".into());
    let kinds: Vec<_> = draft
        .validate()
        .unwrap_err()
        .0
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            Error::DuplicateId {
                first: Location::Command(0)
            },
            Error::DuplicateId {
                first: Location::Category {
                    field: 3,
                    category: 0
                }
            },
            Error::BlankChoiceDescription,
            Error::UnknownCategory,
            Error::DuplicateId {
                first: Location::Choice { field: 3, item: 0 }
            },
            Error::InvalidFieldReference,
            Error::UnknownField, // missing
            Error::UnknownField, // mixed resolves to the first declaration, a command
        ]
    );
}

#[test]
fn batch_validates_overwritten_entries_and_advances_each_changed_source_once() {
    let mut s = session();
    let size: FieldId = "size".into();
    let style: FieldId = "style".into();
    let token = s
        .propose_value("size.main".into(), text("12"), ValueReason::Tab)
        .unwrap();
    assert!(matches!(
        s.apply_values([
            (size.clone(), text("11")),
            (style.clone(), selected("bad")),
            (style.clone(), FieldValue::Empty)
        ]),
        Err(ValueError::Invalid {
            problem: ValueProblem::UnknownItem,
            ..
        })
    ));
    assert_eq!(s.value(&size), Some(&text("10")));
    assert_eq!(s.revision(&size), Some(0));
    assert!(
        s.apply_values([
            (style.clone(), selected("heading")),
            (style.clone(), selected("cover")),
            ("mixed".into(), FieldValue::ThreeState(CheckState::Off))
        ])
        .unwrap()
    );
    assert_eq!(s.revision(&style), Some(1));
    assert_eq!(
        s.placement_value(&"styles.list".into()),
        Some(&selected("cover"))
    );
    assert_eq!(
        s.placement_value(&"styles".into()),
        Some(&selected("cover"))
    );
    assert_eq!(
        s.value(&"mixed".into()),
        Some(&FieldValue::ThreeState(CheckState::Off))
    );
    assert!(matches!(
        s.resolve_value(token, Decision::Accept).unwrap(),
        Outcome::Accepted(_)
    ));
    let token = s
        .propose_value("size.main".into(), text("15"), ValueReason::Enter)
        .unwrap();
    assert!(
        !s.apply_values([(size.clone(), text("99")), (size.clone(), text("12"))])
            .unwrap()
    );
    assert_eq!(s.revision(&size), Some(1));
    assert_eq!(
        s.resolve_value(token, Decision::Accept).unwrap(),
        Outcome::Stale
    );
    assert!(s.apply_values([("unknown".into(), text("0"))]).is_err());
}

#[test]
fn newer_proposals_and_authoritative_writes_win_even_at_matching_revisions() {
    let definition = Arc::new(controls().build().unwrap());
    let mut a = RibbonSession::new(definition.clone());
    let mut b = RibbonSession::new(definition);
    let offer = |s: &mut RibbonSession| {
        s.propose_value("size.main".into(), text("14"), ValueReason::Enter)
            .unwrap()
    };
    let foreign = offer(&mut b);
    let old = offer(&mut a);
    let current = offer(&mut a);
    assert_eq!(
        a.resolve_value(foreign, Decision::Accept).unwrap(),
        Outcome::Stale
    );
    assert_eq!(
        a.resolve_value(old, Decision::Cancel).unwrap(),
        Outcome::Stale
    );
    assert!(matches!(
        a.resolve_value(current, Decision::Replace(text("14 pt")))
            .unwrap(),
        Outcome::Accepted(_)
    ));
    assert_eq!(a.placement_value(&"size.copy".into()), Some(&text("14 pt")));
    assert_eq!(b.placement_value(&"size.copy".into()), Some(&text("10")));
    let late = offer(&mut a);
    a.apply_values([("size".into(), text("16 pt"))]).unwrap();
    assert_eq!(
        a.resolve_value(late, Decision::Reject(Label::new("old error")))
            .unwrap(),
        Outcome::Stale
    );
    assert_eq!(a.value(&"size".into()), Some(&text("16 pt")));
}

#[test]
fn rejection_cancellation_and_repeated_selection_publish_nothing() {
    let mut s = session();
    let error = Label::new("Unavailable");
    for (decision, expected) in [
        (Decision::Reject(error.clone()), Outcome::Rejected(error)),
        (Decision::Cancel, Outcome::Canceled),
        (Decision::Accept, Outcome::Unchanged),
    ] {
        let p = s
            .propose_value("lines".into(), selected("single"), ValueReason::Pick)
            .unwrap();
        assert_eq!(s.resolve_value(p, decision).unwrap(), expected);
    }
    let p = s
        .propose_value("lines".into(), selected("double"), ValueReason::Pick)
        .unwrap();
    assert!(matches!(
        s.resolve_value(p, Decision::Replace(text("double"))),
        Err(ValueError::Invalid {
            problem: ValueProblem::WrongKind,
            ..
        })
    ));
    assert_eq!(s.revision(&"spacing".into()), Some(0));
    assert!(matches!(
        s.propose_value("size.copy".into(), text("14"), ValueReason::Accessibility),
        Err(ValueError::ReadOnly(_))
    ));
    assert!(matches!(
        s.dispatch(Input::Activate("check".into())),
        Err(SessionError::NotActivatable(_))
    ));
    assert_eq!(s.placement_state(&"check".into()).unwrap().checked, None);
}

#[test]
fn source_ancestors_and_item_availability_gate_original_and_canonical_values() {
    let mut s = session();
    let offer = |s: &mut RibbonSession| {
        s.propose_value("lines".into(), selected("double"), ValueReason::Pick)
    };
    let choice = Target::Choice("spacing".into(), "double".into());
    for target in [
        Target::Tab("controls".into()),
        Target::Group("format".into()),
        Target::Placement("lines".into()),
        Target::Field("spacing".into()),
        choice.clone(),
    ] {
        let token = offer(&mut s).unwrap();
        s.apply([Update::Enabled(target.clone(), false)]).unwrap();
        assert!(matches!(
            offer(&mut s),
            Err(ValueError::Session(SessionError::Disabled(_)))
        ));
        s.apply([Update::Enabled(target, true)]).unwrap();
        assert_eq!(
            s.resolve_value(token, Decision::Accept).unwrap(),
            Outcome::Stale
        );
    }
    s.apply([Update::Visible(choice.clone(), false)]).unwrap();
    assert_eq!(
        offer(&mut s).unwrap_err(),
        ValueError::Session(SessionError::Hidden(choice.clone()))
    );
    let p = s
        .propose_value("lines".into(), selected("medium"), ValueReason::Pick)
        .unwrap();
    assert_eq!(
        s.resolve_value(p, Decision::Replace(selected("double")))
            .unwrap_err(),
        ValueError::Session(SessionError::Hidden(choice))
    );
    let p = s
        .propose_value(
            "check".into(),
            FieldValue::ThreeState(CheckState::On),
            ValueReason::Pick,
        )
        .unwrap();
    for tab in ["other", "controls"] {
        assert!(s.dispatch(Input::SelectTab(tab.into())).unwrap().changed);
    }
    assert_eq!(
        s.resolve_value(p, Decision::Accept).unwrap(),
        Outcome::Stale
    );
}

#[test]
fn replacement_reconciles_ids_and_drops_incompatible_values_and_restrictions() {
    let mut s = session();
    let item = Target::Choice("spacing".into(), "double".into());
    let spacing: FieldId = "spacing".into();
    let style: FieldId = "style".into();
    s.apply_values([
        (spacing.clone(), selected("double")),
        (style.clone(), selected("heading")),
    ])
    .unwrap();
    s.apply([Update::Enabled(item.clone(), false)]).unwrap();
    let p = s
        .propose_value("styles".into(), selected("cover"), ValueReason::Pick)
        .unwrap();
    let mut draft = controls();
    catalog(&mut draft, "spacing").items.reverse();
    catalog(&mut draft, "style").items.reverse();
    s.replace_definition(draft.clone().build().unwrap());
    assert_eq!(
        s.resolve_value(p, Decision::Accept).unwrap(),
        Outcome::Stale
    );
    assert_eq!(s.value(&spacing), Some(&selected("double")));
    assert!(!s.state(&item).unwrap().enabled);
    catalog(&mut draft, "spacing").items.remove(0);
    catalog(&mut draft, "style").items.pop();
    s.replace_definition(draft.clone().build().unwrap());
    assert!(s.state(&item).is_err());
    assert_eq!(s.value(&spacing), Some(&selected("single")));
    assert_eq!(s.revision(&spacing), Some(2));
    assert_eq!(s.value(&style), Some(&FieldValue::Empty));
    let target = Target::Field(spacing.clone());
    s.apply([
        Update::Enabled(target.clone(), false),
        Update::Visible(Target::Placement("lines".into()), false),
    ])
    .unwrap();
    draft.fields[2].kind = FieldKind::Text;
    draft.fields[2].default = text("new");
    draft.tabs[0].groups[0].items[3].control = Control::TextBox {
        field: spacing.clone(),
        read_only: false,
    };
    s.replace_definition(draft.build().unwrap());
    assert!(
        s.state(&target).unwrap().enabled && s.placement_state(&"lines".into()).unwrap().visible
    );
    assert_eq!(s.value(&spacing), Some(&text("new")));
    assert_eq!(s.revision(&spacing), Some(0));
}

#[test]
fn replacement_rechecks_choice_constraints_and_removes_deleted_sources() {
    let mut s = session();
    let font = FieldId::from("font");
    let mut draft = controls();
    catalog(&mut draft, "font").allow_custom_text = false;
    draft.fields[4].default = selected("medium");
    s.replace_definition(draft.clone().build().unwrap());
    assert_eq!(s.value(&font), Some(&selected("medium")));
    assert_eq!(s.revision(&font), Some(1));
    draft.fields.pop();
    draft.tabs[0].groups[0].items.pop();
    s.replace_definition(draft.build().unwrap());
    assert!(s.value(&font).is_none());
    assert!(s.revision(&font).is_none());
}

#[test]
fn large_catalog_stays_shared_across_sessions_and_repeated_writes() {
    let mut draft = controls();
    catalog(&mut draft, "style").items = (0..10_000)
        .map(|i| ChoiceItem::new(i.to_string(), "Same label"))
        .collect();
    let def = Arc::new(draft.build().unwrap());
    let mut s = RibbonSession::new(def.clone());
    let sibling = RibbonSession::new(def);
    let style = FieldId::from("style");
    for i in [9999, 0, 5000, 5000, 9999] {
        let id = ItemId::from(i.to_string());
        s.apply_values([(style.clone(), FieldValue::Selected(id.clone()))])
            .unwrap();
        assert!(std::ptr::eq(
            s.definition().choice(&style, &id).unwrap(),
            sibling.definition().choice(&style, &id).unwrap()
        ));
    }
    assert_eq!(s.revision(&style), Some(4));
    assert_eq!(sibling.value(&style), Some(&FieldValue::Empty));
}
