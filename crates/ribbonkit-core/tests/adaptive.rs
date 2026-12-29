//! Author and edit adaptive definitions through the public, portable API.
use ribbonkit_core::{
    Command, CommandKind, Control,
    ControlSize::{Large, Medium, Small},
    DefinitionErrorKind, Group, GroupLayout, GroupReduction,
    GroupTier::{Collapsed, Full, Intermediate, Smallest},
    Label, Location, Placement, PlacementRef, ReducedSizes, RibbonDraft, RibbonSession, Tab,
    Target, Update,
    reduction::{GroupCandidates, ReductionPlan},
};
use std::{ptr, sync::Arc};

#[path = "../../../fixtures/editor.rs"]
mod common;

#[test]
fn clipboard_uses_the_last_declared_size_and_opens_at_full_size() {
    let painter = Command::new("paint", "Format painter", CommandKind::Action);
    let cut = Command::new("cut", "Cut", CommandKind::Action);
    let copy = Command::new("copy", "Copy", CommandKind::Action);
    let paste = Command::new("paste", "Paste", CommandKind::Action);
    let mut clipboard = Group::new("home.clipboard", "Clipboard");
    clipboard.layout = GroupLayout::Columns;
    clipboard.reduction = GroupReduction::ResizeThenCollapse;
    clipboard.reduction_priority = Some(10);
    clipboard.collapsed_icon = Some("clipboard".into());

    let mut format = Placement::new("home.format", painter.id.clone());
    format.size = Large;
    format.icon = Some("paint".into());
    format.reduced_sizes = ReducedSizes::Two(Medium, Small);
    clipboard.items.push(format);
    for (id, command, icon) in [
        ("home.cut", &cut, "cut"),
        ("home.copy", &copy, "copy"),
        ("home.paste", &paste, "paste"),
    ] {
        let mut item = Placement::new(id, command.id.clone());
        item.size = Medium;
        item.icon = Some(icon.into());
        item.reduced_sizes = ReducedSizes::One(Small);
        clipboard.items.push(item);
    }

    let mut home = Tab::new("home", "Home");
    home.groups.push(clipboard);
    let definition = RibbonDraft {
        fields: Vec::new(),
        commands: vec![painter, cut, copy, paste],
        tabs: vec![home],
    }
    .build()
    .unwrap();
    let group = definition.group(&"home.clipboard".into()).unwrap();
    assert_eq!(group.layout, GroupLayout::Columns);
    assert_eq!(group.reduction_priority, Some(10));
    assert_eq!(group.collapsed_icon.as_deref(), Some("clipboard"));
    let sizes = |tier| {
        group
            .items
            .iter()
            .map(|p| p.size_for(tier))
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(Full), [Large, Medium, Medium, Medium]);
    assert_eq!(sizes(Intermediate), [Medium, Small, Small, Small]);
    assert_eq!(sizes(Smallest), [Small; 4]);
    assert_eq!(sizes(Collapsed), sizes(Full));
}

#[test]
fn migrated_exhaustive_literals_match_constructor_defaults() {
    let item = Placement {
        id: "home.cut".into(),
        control: Control::Button("cut".into()),
        separator_before: false,
        size: Large,
        reduced_sizes: ReducedSizes::Keep,
        icon: None,
        large_icon: None,
    };
    assert_eq!(item, Placement::new("home.cut", "cut"));
    let group = Group {
        id: "home.clipboard".into(),
        label: Label::new("Clipboard"),
        layout: GroupLayout::Row,
        reduction: GroupReduction::Fixed,
        reduction_priority: None,
        collapsed_icon: None,
        items: vec![],
        launcher: None,
    };
    assert_eq!(group, Group::new("home.clipboard", "Clipboard"));
    for group in common::editor().tabs.iter().flat_map(|tab| &tab.groups) {
        assert_eq!(group.reduction.tiers(), [Full]);
        for item in &group.items {
            for &tier in GroupReduction::ResizeThenCollapse.tiers() {
                assert_eq!(item.size_for(tier), item.size);
            }
        }
    }
}

#[test]
fn dormant_policy_round_trips_without_changing_shared_commands() {
    let mut draft = common::editor();
    let font = &mut draft.tabs[0].groups[0];
    font.reduction_priority = Some(i32::MIN);
    font.collapsed_icon = Some("font".into());
    font.items[0].reduced_sizes = ReducedSizes::Two(Small, Medium);
    draft.tabs[0].groups[1].items[0].reduced_sizes = ReducedSizes::Two(Small, Small);
    let fixed = draft.clone().build().unwrap();
    assert_eq!(
        fixed.group(&"group.font".into()).unwrap().reduction.tiers(),
        [Full]
    );
    let mut edited = fixed.into_draft();
    assert_eq!(edited, draft);
    edited.tabs[0].groups[0].reduction = GroupReduction::ResizeThenCollapse;
    edited.tabs[0].groups[1].reduction = GroupReduction::Resize;
    let definition = edited.build().unwrap();
    let first = definition.resolve(&"bold.primary".into()).unwrap();
    let second = definition.resolve(&"bold.favorite".into()).unwrap();
    assert!(ptr::eq(first.command.unwrap(), second.command.unwrap()));
    let (PlacementRef::Item(a), PlacementRef::Item(b)) = (first.placement, second.placement) else {
        panic!("expected two Bold items");
    };
    assert_eq!(a.size_for(Intermediate), Small);
    assert_eq!(a.size_for(Smallest), Medium);
    assert_eq!(b.size_for(Smallest), Small);
    assert_eq!(a.size_for(Collapsed), Large);
    assert_eq!(b.size_for(Collapsed), Small);
    assert_eq!(first.group.reduction_priority, Some(i32::MIN));
    assert_eq!(first.group.collapsed_icon.as_deref(), Some("font"));
    assert_eq!(first.group.launcher, draft.tabs[0].groups[0].launcher);
}

#[test]
fn adaptive_edits_keep_validation_locations_in_authored_order() {
    let mut draft = common::editor();
    let group = &mut draft.tabs[0].groups[1];
    group.reduction = GroupReduction::Collapse;
    group.reduction_priority = Some(i32::MAX);
    group.label.fallback.clear();
    group.items[1].control = Control::Button("missing".into());
    let errors = draft.validate().unwrap_err();
    assert_eq!(errors, draft.build().unwrap_err());
    assert_eq!(errors.0.len(), 2);
    assert_eq!(errors.0[0].location, Location::Group { tab: 0, group: 1 });
    assert_eq!(errors.0[0].kind, DefinitionErrorKind::BlankLabel);
    assert_eq!(
        errors.0[1].location,
        Location::Item {
            tab: 0,
            group: 1,
            item: 1
        }
    );
    assert_eq!(errors.0[1].kind, DefinitionErrorKind::UnknownCommand);
}

#[test]
fn sessions_supply_independent_visible_rows_and_keep_disabled_groups() {
    let mut draft = common::editor();
    for group in &mut draft.tabs[0].groups {
        group.reduction = GroupReduction::Collapse;
    }
    let definition = Arc::new(draft.build().unwrap());
    let mut a = RibbonSession::new(definition.clone());
    let mut b = RibbonSession::new(definition.clone());
    let font = Target::Group("group.font".into());
    a.apply([Update::Enabled(font.clone(), false)]).unwrap();
    b.apply([
        Update::Visible(font.clone(), false),
        Update::Checked("format.bold".into(), true),
    ])
    .unwrap();

    // Filter in the caller. These synthetic advances belong to visible groups only.
    let plan = |session: &RibbonSession| {
        let tab = session
            .definition()
            .tab(session.selected_tab().unwrap())
            .unwrap();
        let groups: Vec<_> = tab
            .groups
            .iter()
            .filter(|g| session.state(&Target::Group(g.id.clone())).unwrap().visible)
            .map(|g| GroupCandidates {
                reduction: g.reduction,
                priority: g.reduction_priority,
                advances: &[(Full, 100.), (Collapsed, 40.)],
            })
            .collect();
        ReductionPlan::new(&groups).unwrap()
    };
    let mut tiers = Vec::new();
    let both = plan(&a);
    let one = plan(&b);
    assert_eq!(both.fit(140.).unwrap().tiers(&mut tiers), [Full, Collapsed]);
    assert_eq!(one.fit(140.).unwrap().tiers(&mut tiers), [Full]);
    assert_eq!(both.fit(0.).unwrap().extent, 80.);
    assert_eq!(one.fit(0.).unwrap().extent, 40.);
    assert_eq!(
        a.placement_state(&"bold.favorite".into()).unwrap().checked,
        Some(false)
    );
    assert_eq!(
        b.placement_state(&"bold.favorite".into()).unwrap().checked,
        Some(true)
    );
    assert!(!a.state(&font).unwrap().enabled);
    assert!(!b.state(&font).unwrap().visible);
    assert!(ptr::eq(a.definition(), b.definition()));
}
