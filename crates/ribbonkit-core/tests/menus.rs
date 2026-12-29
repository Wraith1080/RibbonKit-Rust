//! Public authoring, validation and session routing without a UI runtime.
use ribbonkit_core::{
    Command, CommandKind, Control, DefinitionErrorKind as Error, Dismissal, Group, Input, Label,
    Launcher, Location, LogicalLength, Menu, MenuAction, MenuEntry, MenuRow, MenuSlot, Placement,
    PlacementRef, RibbonDraft, RibbonSession, SessionError, SplitLayout, Tab, Target, Update,
};
use std::sync::Arc;

fn section() -> MenuEntry {
    MenuEntry::Section {
        id: "format".into(),
        label: Label::new("Format"),
    }
}

fn example() -> RibbonDraft {
    let mut rich = MenuRow::new(
        "paste.text",
        MenuAction::Command {
            command: "paste".into(),
            label: Some(Label::new("Keep text only")),
        },
    );
    rich.icon = Some("plain".into());
    rich.large_icon = Some("plain.large".into());
    rich.help = Some(Label::new("Paste without formatting"));
    rich.slot = Some(MenuSlot {
        key: "sample".into(),
        width: LogicalLength::new(440.).unwrap(),
        height: LogicalLength::new(0.25).unwrap(),
    });
    let mut menu = Menu::new([
        section(),
        rich.into(),
        MenuEntry::Separator,
        MenuRow::branch(
            "special",
            "Special",
            Menu::new([
                section(),
                MenuRow::command("nested.guides", "guides").into(),
            ]),
        )
        .into(),
    ]);
    menu.heading = Some(Label::new("Paste options"));
    let mut group = Group::new("tools", "Tools");
    group.items = vec![
        Placement::with_control(
            "primary",
            Control::Split {
                primary: "paste".into(),
                layout: SplitLayout::Vertical,
                menu,
            },
        ),
        Placement::drop_down(
            "options",
            "Options",
            Menu::new([MenuRow::command("other.guides", "guides").into()]),
        ),
        Placement::split(
            "guide.split",
            "guides",
            Menu::new([MenuRow::command("other.paste", "paste").into()]),
        ),
        Placement::new("plain", "guides"),
    ];
    group.items[1].separator_before = true;
    let mut launcher = Launcher::new("launch", "More");
    launcher.visible = true;
    group.launcher = Some(launcher);
    let mut tab = Tab::new("home", "Home");
    tab.groups.push(group);
    RibbonDraft {
        fields: Vec::new(),
        commands: vec![
            Command::new("paste", "Paste", CommandKind::Action),
            Command::new("guides", "Show guides", CommandKind::Toggle),
        ],
        tabs: vec![tab, Tab::new("view", "View")],
    }
}

fn occurrence(id: &str) -> Target {
    Target::Placement(id.into())
}

fn activate(id: &str) -> Input {
    Input::Activate(id.into())
}

#[test]
fn rich_rows_resolve_with_stable_ancestry_and_round_trip() {
    let draft = example();
    let definition = draft.clone().build().unwrap();
    let root = definition.resolve(&"primary".into()).unwrap();
    assert_eq!(root.label.fallback, "Paste");
    assert_eq!(root.menu_ancestors().count(), 0);
    let row = definition.resolve(&"paste.text".into()).unwrap();
    assert_eq!(row.label.fallback, "Keep text only");
    assert!(std::ptr::eq(root.command.unwrap(), row.command.unwrap()));
    let nested = definition.resolve(&"nested.guides".into()).unwrap();
    assert!(matches!(nested.placement, PlacementRef::MenuRow(_)));
    assert_eq!(nested.label.fallback, "Show guides");
    assert_eq!(
        nested
            .menu_ancestors()
            .map(|id| id.as_str())
            .collect::<Vec<_>>(),
        ["primary", "special"]
    );
    assert_eq!(nested.tab.id.as_str(), "home");
    assert_eq!(nested.group.id.as_str(), "tools");
    assert!(matches!(
        nested.group.items[2].control,
        Control::Split {
            layout: SplitLayout::Horizontal,
            ..
        }
    ));
    assert!(definition.resolve(&"format".into()).is_none());
    assert_eq!(definition.into_draft(), draft);
    for invalid in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(LogicalLength::new(invalid).is_none());
    }
    for valid in [0.25, 440.] {
        assert_eq!(LogicalLength::new(valid).unwrap().get(), valid);
    }
}

#[test]
fn openers_never_dispatch_and_dismissal_is_decided_at_acceptance() {
    let mut s = RibbonSession::new(example().build().unwrap());
    for id in ["options", "special"] {
        assert!(
            s.definition()
                .resolve(&id.into())
                .unwrap()
                .command
                .is_none()
        );
        assert!(s.menu_state(&id.into()).unwrap().unwrap().enabled);
        assert_eq!(
            s.dispatch(activate(id)).unwrap_err(),
            SessionError::NotActivatable(id.into())
        );
    }
    assert!(s.menu_state(&"plain".into()).unwrap().is_none());
    for id in ["primary", "paste.text", "launch"] {
        let outcome = s.dispatch(activate(id)).unwrap();
        assert!(!outcome.changed);
        let click = outcome.activation.unwrap();
        assert_eq!(click.dismissal, Dismissal::CloseAncestors);
        assert_eq!(click.is_launcher, id == "launch");
        assert_eq!(click.command.is_none(), click.is_launcher);
        assert_eq!(click.placement.as_str(), id);
    }
    for (id, expected) in [
        ("guide.split", true),
        ("nested.guides", false),
        ("other.guides", true),
    ] {
        let outcome = s.dispatch(activate(id)).unwrap();
        assert!(outcome.changed);
        let click = outcome.activation.unwrap();
        assert_eq!(click.dismissal, Dismissal::KeepOpen);
        assert_eq!(click.checked, Some(expected));
        for copy in ["plain", "guide.split", "other.guides", "nested.guides"] {
            assert_eq!(
                s.placement_state(&copy.into()).unwrap().checked,
                Some(expected)
            );
        }
        assert_eq!(
            s.menu_state(&"guide.split".into())
                .unwrap()
                .unwrap()
                .checked,
            None
        );
    }
}

#[test]
fn disabled_primary_does_not_disable_the_menu_but_hidden_sources_and_ancestors_gate_rows() {
    let mut s = RibbonSession::new(example().build().unwrap());
    let source = Target::Command("paste".into());
    let disable = Update::Enabled(source.clone(), false);
    assert!(s.apply([disable.clone()]).unwrap());
    assert!(!s.apply([disable]).unwrap());
    assert_eq!(
        s.dispatch(activate("primary")).unwrap_err(),
        SessionError::Disabled(occurrence("primary"))
    );
    assert!(s.menu_state(&"primary".into()).unwrap().unwrap().enabled);
    assert!(s.dispatch(activate("nested.guides")).unwrap().changed);
    assert!(!s.placement_state(&"paste.text".into()).unwrap().enabled);
    for gate in [
        Target::Tab("home".into()),
        Target::Group("tools".into()),
        occurrence("primary"),
        occurrence("special"),
    ] {
        s.apply([Update::Enabled(gate.clone(), false)]).unwrap();
        assert!(!s.menu_state(&"special".into()).unwrap().unwrap().enabled);
        assert_eq!(
            s.dispatch(activate("nested.guides")).unwrap_err(),
            SessionError::Disabled(occurrence("nested.guides"))
        );
        s.apply([Update::Enabled(gate, true)]).unwrap();
    }
    s.apply([Update::Visible(source, false)]).unwrap();
    assert!(!s.menu_state(&"primary".into()).unwrap().unwrap().visible);
    assert_eq!(
        s.dispatch(activate("nested.guides")).unwrap_err(),
        SessionError::Hidden(occurrence("nested.guides"))
    );
    assert!(s.dispatch(activate("other.guides")).unwrap().changed);
    assert!(s.dispatch(Input::SelectTab("view".into())).unwrap().changed);
    assert_eq!(
        s.dispatch(activate("other.guides")).unwrap_err(),
        SessionError::InactiveTab("home".into())
    );
}

#[test]
fn disabled_visible_content_can_be_inspected_but_empty_branches_and_headings_do_not_count() {
    let mut draft = example();
    draft.tabs[0].groups[0]
        .items
        .push(Placement::drop_down("empty", "Empty", Menu::default()));
    let mut s = RibbonSession::new(draft.build().unwrap());
    assert!(!s.placement_state(&"empty".into()).unwrap().enabled);
    let source = Target::Command("guides".into());
    s.apply([
        Update::Enabled(source.clone(), false),
        Update::Visible(occurrence("paste.text"), false),
    ])
    .unwrap();
    assert!(s.menu_state(&"primary".into()).unwrap().unwrap().enabled);
    assert!(s.placement_state(&"options".into()).unwrap().enabled);
    assert!(s.placement_state(&"other.guides".into()).unwrap().visible);
    s.apply([Update::Visible(occurrence("special"), false)])
        .unwrap();
    assert!(!s.menu_state(&"primary".into()).unwrap().unwrap().enabled);
    assert!(!s.placement_state(&"nested.guides".into()).unwrap().visible);
    s.apply([
        Update::Visible(occurrence("special"), true),
        Update::Visible(source, false),
    ])
    .unwrap();
    for id in ["special", "primary", "options"] {
        assert!(!s.menu_state(&id.into()).unwrap().unwrap().enabled);
    }
    assert!(s.placement_state(&"primary".into()).unwrap().enabled);
}

#[test]
fn replacement_reindexes_rows_preserving_only_live_overrides_in_each_session() {
    let mut draft = example();
    let shared = Arc::new(draft.clone().build().unwrap());
    let mut a = RibbonSession::new(shared.clone());
    let mut b = RibbonSession::new(shared);
    a.apply([
        Update::Visible(occurrence("nested.guides"), false),
        Update::Checked("guides".into(), true),
    ])
    .unwrap();
    b.apply([Update::Enabled(occurrence("plain"), false)])
        .unwrap();
    let items = &mut draft.tabs[0].groups[0].items;
    let Control::Split { menu, .. } = &mut items[0].control else {
        unreachable!()
    };
    menu.entries.reverse();
    let Control::DropDown { menu, .. } = &mut items[1].control else {
        unreachable!()
    };
    menu.entries[0] = MenuRow::command("other.guides", "paste").into();
    items.reverse();
    a.replace_definition(draft.build().unwrap());
    assert!(!a.placement_state(&"nested.guides".into()).unwrap().visible);
    assert_eq!(
        a.placement_state(&"plain".into()).unwrap().checked,
        Some(true)
    );
    assert!(a.placement_state(&"plain".into()).unwrap().enabled);
    assert_eq!(
        a.dispatch(activate("other.guides"))
            .unwrap()
            .activation
            .unwrap()
            .command,
        Some("paste".into())
    );
    assert!(!b.placement_state(&"plain".into()).unwrap().enabled);
    assert_eq!(
        b.placement_state(&"nested.guides".into()).unwrap().checked,
        Some(false)
    );
    assert!(b.dispatch(activate("other.guides")).unwrap().changed);
    assert!(b.placement_state(&"nested.guides".into()).unwrap().visible);
    assert!(
        a.apply([Update::Visible(occurrence("nested.guides"), true)])
            .unwrap()
    );
    assert_eq!(
        a.dispatch(activate("nested.guides"))
            .unwrap()
            .activation
            .unwrap()
            .checked,
        Some(false)
    );
    assert_eq!(
        b.placement_state(&"nested.guides".into()).unwrap().checked,
        Some(true)
    );
}

#[test]
fn depth_limit_counts_root_and_rejects_a_fifth_menu_before_visiting_it() {
    let draft = |levels| {
        let mut menu = Menu::new([MenuRow::command("leaf", "paste").into()]);
        for level in (1..levels).rev() {
            menu = Menu::new([
                MenuEntry::Separator,
                MenuRow::branch(format!("level{level}"), "More", menu).into(),
            ]);
        }
        let mut draft = example();
        draft.tabs[0].groups[0].items = vec![Placement::drop_down("root", "Root", menu)];
        draft
    };
    let mut s = RibbonSession::new(draft(4).build().unwrap());
    let route = s.definition().resolve(&"leaf".into()).unwrap();
    assert_eq!(
        route
            .menu_ancestors()
            .map(|p| p.as_str())
            .collect::<Vec<_>>(),
        ["root", "level1", "level2", "level3"]
    );
    s.apply([Update::Enabled(occurrence("level2"), false)])
        .unwrap();
    assert_eq!(
        s.dispatch(activate("leaf")).unwrap_err(),
        SessionError::Disabled(occurrence("leaf"))
    );
    let mut deep = draft(5);
    deep.commands.clear();
    let errors = deep.build().unwrap_err().0;
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, Error::MenuTooDeep);
    assert_eq!(errors[0].id, "level4");
    let Location::MenuEntry { path, .. } = errors[0].location else {
        panic!()
    };
    assert_eq!(path.as_slice(), [1, 1, 1, 1]);
}

#[test]
fn diagnostics_are_in_tree_order_with_first_occurrence_across_menus_and_launcher() {
    let mut draft = example();
    draft.commands[1].label.fallback.clear();
    let group = &mut draft.tabs[0].groups[0];
    let mut bad = MenuRow::command("nested.guides", "unknown");
    bad.help = Some(Label::new(" "));
    let mut menu = Menu::new([
        section(),
        section(),
        bad.into(),
        MenuRow::branch("primary", " ", Menu::default()).into(),
        MenuRow::command(" bad", "invalid\n").into(),
    ]);
    menu.heading = Some(Label::new("  "));
    group.items[1] = Placement::drop_down("options", "", menu);
    let launch = group.launcher.as_mut().unwrap();
    launch.id = "nested.guides".into();
    launch.command = Some("guides".into());
    let errors = draft.validate().unwrap_err();
    assert_eq!(draft.build().unwrap_err(), errors);
    let errors = errors.0;
    let Error::DuplicateId { first: nested } = errors[4].kind else {
        panic!()
    };
    let Location::MenuEntry {
        tab: 0,
        group: 0,
        item: 0,
        path,
    } = nested
    else {
        panic!()
    };
    assert_eq!(path.as_slice(), [3, 1]);
    let Error::DuplicateId { first: section } = errors[3].kind else {
        panic!()
    };
    let Location::MenuEntry { item: 1, path, .. } = section else {
        panic!()
    };
    assert_eq!(path.as_slice(), [0]);
    let primary = Location::Item {
        tab: 0,
        group: 0,
        item: 0,
    };
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.id.as_str(), e.kind))
            .collect::<Vec<_>>(),
        [
            ("guides", Error::BlankLabel),
            ("options", Error::BlankLabel),
            ("options", Error::BlankMenuHeading),
            ("format", Error::DuplicateId { first: section }),
            ("nested.guides", Error::DuplicateId { first: nested }),
            ("nested.guides", Error::BlankMenuHelp),
            ("unknown", Error::UnknownCommand),
            ("primary", Error::DuplicateId { first: primary }),
            ("primary", Error::BlankLabel),
            (" bad", Error::InvalidId),
            ("invalid\n", Error::InvalidCommandReference),
            ("nested.guides", Error::DuplicateId { first: nested }),
            ("guides", Error::ToggleLauncher),
        ]
    );
}

#[test]
fn slots_require_a_valid_key_and_a_representable_panel_height() {
    let mut draft = example();
    let row = |id: &str, key: &str| {
        let mut row = MenuRow::command(id, "paste");
        row.slot = Some(MenuSlot {
            key: key.into(),
            width: LogicalLength::new(10.).unwrap(),
            height: LogicalLength::new(f32::MAX).unwrap(),
        });
        MenuEntry::from(row)
    };
    let menu = Menu::new([row("first", " "), row("second", "sample")]);
    draft.tabs[0].groups[0].items = vec![Placement::drop_down("menu", "Options", menu)];
    let errors = draft.validate().unwrap_err().0;
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].kind, Error::InvalidId);
    assert_eq!(errors[1].kind, Error::MenuExtentOverflow);
    assert_eq!(errors[1].id, "second");
}

#[test]
fn wide_menus_index_each_occurrence_and_resolve_without_scanning_siblings() {
    for count in [1_000, 10_000] {
        let mut draft = example();
        let ids: Vec<ribbonkit_core::PlacementId> =
            (0..count).map(|i| format!("row{i}").into()).collect();
        let menu = Menu::new(
            ids.iter()
                .map(|id| MenuRow::command(id.clone(), "paste").into()),
        );
        draft.tabs[0].groups[0].items = vec![Placement::drop_down("wide", "Options", menu)];
        let start = std::time::Instant::now();
        let definition = draft.build().unwrap();
        let built = start.elapsed();
        let start = std::time::Instant::now();
        for id in ids.iter().rev() {
            let route = definition.resolve(id).unwrap();
            assert!(matches!(route.placement, PlacementRef::MenuRow(row) if row.id == *id));
        }
        eprintln!(
            "{count} rows: build {built:?}, resolve all {:?}",
            start.elapsed()
        );
    }
}
