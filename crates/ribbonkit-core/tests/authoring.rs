//! A consumer has only the public API and no UI runtime.
use ribbonkit_core::{
    Command, CommandKind, ControlSize, DefinitionErrorKind as Error, Group, Launcher, Location,
    Placement, PlacementRef, RibbonDefinition, RibbonDraft, Tab,
};
use std::ptr;

fn editor() -> RibbonDraft {
    let mut bold = Command::new("format.bold", "Bold", CommandKind::Toggle);
    bold.label.localization_key = Some("commands.bold".into());
    let paste = Command::new("edit.paste", "Paste", CommandKind::Action);
    let options = Command::new("font.options", "Font options", CommandKind::Action);

    let mut primary = Placement::new("bold.primary", bold.id.clone());
    primary.icon = Some("bold.svg".into());
    let mut favorite = Placement::new("bold.favorite", bold.id.clone());
    favorite.size = ControlSize::Small;
    favorite.icon = Some("compact-bold.svg".into());

    let mut launcher = Launcher::new("font.launcher", "More font options");
    launcher.command = Some(options.id.clone());
    let mut font = Group::new("group.font", "Font");
    font.items.push(primary);
    font.launcher = Some(launcher);
    let mut favorites = Group::new("group.favorites", "Favorites");
    favorites.items = vec![favorite, Placement::new("paste.favorite", paste.id.clone())];

    let mut home = Tab::new("tab.home", "Home");
    home.groups = vec![font, favorites];
    RibbonDraft {
        commands: vec![bold, paste, options],
        tabs: vec![home, Tab::new("tab.view", "View")],
    }
}

#[test]
fn separate_occurrences_share_one_command_in_authored_order() {
    fn shareable<T: Send + Sync>() {}
    shareable::<RibbonDefinition>();
    let ribbon = editor().build().unwrap();
    assert_eq!(ribbon.tabs()[0].id.as_str(), "tab.home");
    assert_eq!(ribbon.tabs()[1].id.as_str(), "tab.view");
    let source = ribbon.command(&"format.bold".into()).unwrap();
    assert_eq!(source.kind, CommandKind::Toggle);
    let first = ribbon.resolve(&"bold.primary".into()).unwrap();
    let second = ribbon.resolve(&"bold.favorite".into()).unwrap();
    assert!(ptr::eq(first.command.unwrap(), source));
    assert!(ptr::eq(second.command.unwrap(), source));
    assert!(ptr::eq(first.tab, ribbon.tab(&"tab.home".into()).unwrap()));
    assert!(ptr::eq(
        second.group,
        ribbon.group(&"group.favorites".into()).unwrap()
    ));
    let (PlacementRef::Item(a), PlacementRef::Item(b)) = (first.placement, second.placement) else {
        panic!("Both Bold occurrences are ordinary items")
    };
    assert_ne!(a.id, b.id);
    assert_eq!(a.size, ControlSize::Large);
    assert_eq!(a.icon_for(a.size), Some("bold.svg"));
    assert_eq!(b.icon_for(b.size), Some("compact-bold.svg"));
    assert_eq!(
        ribbon
            .resolve(&"paste.favorite".into())
            .unwrap()
            .command
            .unwrap()
            .kind,
        CommandKind::Action
    );
    assert!(ribbon.resolve(&"format.bold".into()).is_none());
    assert!(ribbon.command(&"tab.home".into()).is_none());
    assert!(ribbon.tab(&"group.font".into()).is_none());
    assert!(ribbon.group(&"missing".into()).is_none());
}

#[test]
fn identifiers_survive_reparenting_reordering_and_repeated_labels() {
    let mut draft = editor().build().unwrap().into_draft();
    draft.commands.reverse();
    draft.tabs.reverse();
    let font = draft.tabs[1].groups.remove(0);
    draft.tabs[0].groups.push(font);
    for tab in &mut draft.tabs {
        tab.label.fallback = "Same".into();
    }
    let ribbon = draft.build().unwrap();
    let moved = ribbon.resolve(&"bold.primary".into()).unwrap();
    assert_eq!(moved.tab.id.as_str(), "tab.view");
    assert_eq!(moved.group.id.as_str(), "group.font");
    assert_eq!(moved.command.unwrap().id.as_str(), "format.bold");
    assert_eq!(
        ribbon
            .resolve(&"bold.favorite".into())
            .unwrap()
            .tab
            .id
            .as_str(),
        "tab.home"
    );
}

#[test]
fn launcher_binding_and_visibility_are_independent() {
    let ribbon = editor().build().unwrap();
    let route = ribbon.resolve(&"font.launcher".into()).unwrap();
    assert_eq!(route.command.unwrap().id.as_str(), "font.options");
    let PlacementRef::Launcher(bound) = route.placement else {
        panic!("Expected a launcher")
    };
    assert!(!bound.visible);
    let mut draft = ribbon.into_draft();
    let launcher = draft.tabs[0].groups[0].launcher.as_mut().unwrap();
    launcher.visible = true;
    launcher.command = None;
    let ribbon = draft.build().unwrap();
    let route = ribbon.resolve(&"font.launcher".into()).unwrap();
    assert!(route.command.is_none());
    assert!(matches!(route.placement, PlacementRef::Launcher(l) if l.visible));
    assert_eq!(ribbon.commands().len(), 3);
}

#[test]
fn localized_names_and_icon_fallback_do_not_change_identity() {
    let mut draft = editor();
    let label = &mut draft.commands[0].label;
    assert_eq!(label.accessible_text(None), "Bold");
    assert_eq!(label.accessible_text(Some("Tebal")), "Tebal");
    label.accessible_name = Some("Cetak tebal".into());
    let item = &mut draft.tabs[0].groups[0].items[0];
    item.large_icon = Some("bold-large.svg".into());
    assert_eq!(item.icon_for(ControlSize::Large), Some("bold-large.svg"));
    assert_eq!(item.icon_for(ControlSize::Medium), Some("bold.svg"));
    let ribbon = draft.build().unwrap();
    let bold = ribbon.command(&"format.bold".into()).unwrap();
    assert_eq!(
        bold.label.localization_key.as_deref(),
        Some("commands.bold")
    );
    assert_eq!(bold.label.accessible_text(Some("Tebal")), "Cetak tebal");
}

#[test]
fn empty_containers_and_unused_sources_are_valid() {
    assert!(RibbonDraft::default().build().unwrap().tabs().is_empty());
    let mut tab = Tab::new("view", "View");
    tab.groups.push(Group::new("empty", "Empty"));
    let draft = RibbonDraft {
        commands: vec![Command::new("future", "Future", CommandKind::Action)],
        tabs: vec![tab],
    };
    assert_eq!(draft.clone().build().unwrap().into_draft(), draft);
}

#[test]
fn ids_are_exact_case_sensitive_and_scoped_by_source_or_placement() {
    let mut draft = editor();
    draft
        .commands
        .push(Command::new("Format.Bold", "Bold", CommandKind::Action));
    draft.tabs[0].groups[0]
        .items
        .push(Placement::new("format.bold", "Format.Bold"));
    let ribbon = draft.build().unwrap();
    let route = ribbon.resolve(&"format.bold".into()).unwrap();
    assert_eq!(route.command.unwrap().kind, CommandKind::Action);
    assert!(ribbon.command(&"FORMAT.BOLD".into()).is_none());
}

#[test]
fn invalid_ids_are_never_silently_normalized() {
    for bad in ["", " ", " id", "id\u{a0}", "a\nb", "a\0b", "a\u{85}b"] {
        let mut draft = editor();
        draft.tabs[1].id = bad.to_owned().into();
        let errors = draft.build().unwrap_err();
        assert_eq!(errors.0.len(), 1);
        assert_eq!(errors.0[0].kind, Error::InvalidId);
        assert_eq!(errors.0[0].id, bad);
        assert_eq!(errors.0[0].location, Location::Tab(1));
    }
}

#[test]
fn duplicate_source_ids_cross_container_boundaries_and_keep_the_first_location() {
    let mut draft = editor();
    draft.commands[1].id = "format.bold".into();
    draft.tabs[0].id = "format.bold".into();
    draft.tabs[0].groups[0].id = "format.bold".into();
    draft.tabs[0].groups[1].items.pop();
    let errors = draft.build().unwrap_err();
    assert_eq!(errors.0.len(), 3);
    for error in errors.0 {
        assert_eq!(
            error.kind,
            Error::DuplicateId {
                first: Location::Command(0)
            }
        );
    }
}

#[test]
fn failed_edits_can_be_corrected_before_publication() {
    let mut draft = editor();
    draft.tabs[0].groups[1].items[0].id = "bold.primary".into();
    draft.tabs[0].groups[0].launcher.as_mut().unwrap().command = Some("missing".into());
    let errors = draft.validate().unwrap_err();
    assert_eq!(errors.0.len(), 2);
    assert_eq!(errors.0[0].kind, Error::UnknownCommand);
    assert_eq!(errors.0[0].id, "missing");
    assert!(matches!(errors.0[1].kind, Error::DuplicateId { .. }));

    draft.tabs[0].groups[0].launcher.as_mut().unwrap().command = None;
    draft.tabs[0].groups[1].items[0].id = "bold.other".into();
    assert!(draft.validate().is_ok());
    let ribbon = draft.build().unwrap();
    assert!(ribbon.resolve(&"bold.other".into()).is_some());
    assert!(ribbon.resolve(&"bold.favorite".into()).is_none());
}

#[test]
fn diagnostics_follow_catalog_then_tree_order_even_for_hidden_launchers() {
    let mut draft = editor();
    draft.commands[0].label.fallback = "  ".into();
    let font = &mut draft.tabs[0].groups[0];
    font.items[0].command = "group.font".into();
    let launcher = font.launcher.as_mut().unwrap();
    launcher.id = "bold.primary".into();
    launcher.command = Some("format.bold".into());
    draft.tabs[0].groups[1].items[0].command = " invalid".into();
    draft.tabs[1].label.fallback.clear();

    let errors = draft.validate().unwrap_err();
    assert_eq!(errors, draft.build().unwrap_err());
    let first = Location::Item {
        tab: 0,
        group: 0,
        item: 0,
    };
    let slot = Location::Launcher { tab: 0, group: 0 };
    let actual: Vec<_> = errors
        .0
        .iter()
        .map(|e| (e.location, e.id.as_str(), e.kind))
        .collect();
    assert_eq!(
        actual,
        [
            (Location::Command(0), "format.bold", Error::BlankLabel),
            (first, "group.font", Error::UnknownCommand),
            (slot, "bold.primary", Error::DuplicateId { first }),
            (slot, "format.bold", Error::ToggleLauncher),
            (
                Location::Item {
                    tab: 0,
                    group: 1,
                    item: 0
                },
                " invalid",
                Error::InvalidCommandReference
            ),
            (Location::Tab(1), "tab.view", Error::BlankLabel),
        ]
    );
}
