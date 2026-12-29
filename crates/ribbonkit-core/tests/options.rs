use ribbonkit_core::{
    CheckState, Command, CommandKind, DefinitionErrorKind, FieldValue, Input, Placement,
    RibbonSession, Target, Update, ValueDecision, ValueReason,
};

#[path = "../../../fixtures/fields.rs"]
mod fixture;

#[test]
fn checkbox_requires_a_toggle_and_shares_its_command_state() {
    let mut draft = fixture::controls();
    draft
        .commands
        .push(Command::new("guides", "Guides", CommandKind::Action));
    draft.tabs[0].groups[0].items.extend([
        Placement::check_box("check.guides", "guides"),
        Placement::new("button", "guides"),
    ]);
    assert_eq!(
        draft.validate().unwrap_err().0[0].kind,
        DefinitionErrorKind::CheckBoxRequiresToggle
    );
    draft.commands[0].kind = CommandKind::Toggle;
    let mut session = RibbonSession::new(draft.build().unwrap());
    let check = "check.guides".into();
    session
        .apply([Update::Checked("guides".into(), true)])
        .unwrap();
    assert_eq!(session.check_state(&check), Some(CheckState::On));
    let result = session.dispatch(Input::Activate(check.clone())).unwrap();
    assert_eq!(result.activation.unwrap().checked, Some(false));
    assert_eq!(
        session.placement_state(&"button".into()).unwrap().checked,
        Some(false)
    );
}

#[test]
fn mixed_state_cycles_independently_of_binary_checks() {
    let mut session = RibbonSession::new(fixture::controls().build().unwrap());
    let id = "check".into();
    session
        .apply_values([("mixed".into(), FieldValue::ThreeState(CheckState::Off))])
        .unwrap();
    for expected in [CheckState::On, CheckState::Mixed, CheckState::Off] {
        let next = session.check_state(&id).unwrap().next_state();
        let proposal = session
            .propose_value(id.clone(), FieldValue::ThreeState(next), ValueReason::Pick)
            .unwrap();
        session
            .resolve_value(proposal, ValueDecision::Accept)
            .unwrap();
        assert_eq!(session.check_state(&id), Some(expected));
        assert_eq!(session.placement_state(&id).unwrap().checked, None);
    }
}

#[test]
fn same_captions_and_item_ids_stay_local_and_skip_unavailable_members() {
    let mut draft = fixture::controls();
    let mut other = draft.fields[2].clone();
    other.id = "second".into();
    draft.fields.push(other);
    draft.tabs[0].groups[0]
        .items
        .push(Placement::radio_set("other.set", "second"));
    let mut s = RibbonSession::new(draft.build().unwrap());
    let spacing = ribbonkit_core::FieldId::from("spacing");
    let flag = |id: &str| Target::Choice(spacing.clone(), id.into());
    s.apply([Update::Visible(flag("single"), false)]).unwrap();
    let medium = ribbonkit_core::ItemId::from("medium");
    assert_eq!(s.radio_entry(&spacing), Some(medium.clone()));
    assert_eq!(
        s.radio_neighbor(&spacing, &medium, true),
        Some("double".into())
    );
    s.apply([Update::Enabled(flag("medium"), false)]).unwrap();
    let double = "double".into();
    assert_eq!(
        s.radio_neighbor(&spacing, &double, false),
        Some(double.clone())
    );
    s.apply_values([(spacing.clone(), FieldValue::Selected(double))])
        .unwrap();
    assert_eq!(s.selected_item(&"second".into()), Some(&"single".into()));
    s.apply([Update::Enabled(flag("double"), false)]).unwrap();
    let state = s.placement_state(&"lines".into()).unwrap();
    assert!(!state.enabled && state.visible);
    s.apply([
        Update::Visible(flag("medium"), false),
        Update::Visible(flag("double"), false),
    ])
    .unwrap();
    assert!(!s.placement_state(&"lines".into()).unwrap().visible);
    assert!(s.placement_state(&"other.set".into()).unwrap().enabled);
}
