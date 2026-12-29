use ribbonkit_core::{
    Command, CommandKind,
    ControlSize::{Large, Medium, Small},
    Group, GroupLayout, Placement, RibbonDraft, Tab,
    layout::{Column, Direction, Insets, Rect, Size, columns},
};

#[test]
fn composition_is_explicit_and_survives_a_draft_round_trip() {
    let mut group = Group::new("clipboard", "Clipboard");
    assert_eq!(group.layout, GroupLayout::Row);
    let command = Command::new("edit", "Edit", CommandKind::Action);
    for (id, size) in [("first", Large), ("copy", Small)] {
        let mut item = Placement::new(id, command.id.clone());
        item.size = size;
        group.items.push(item);
    }
    group.layout = GroupLayout::Columns;
    let mut tab = Tab::new("home", "Home");
    tab.groups.push(group);
    let draft = RibbonDraft {
        fields: Vec::new(),
        commands: vec![command],
        tabs: vec![tab],
    };
    let definition = draft.clone().build().unwrap();
    assert_eq!(
        definition.resolve(&"copy".into()).unwrap().group.layout,
        GroupLayout::Columns
    );
    assert_eq!(definition.into_draft(), draft);
}

#[test]
fn large_ends_a_stack_and_row_keeps_every_item_independent() {
    let short = Size::new(27.5, 20.);
    let wide = Size::new(50., 22.);
    let tall = Size::new(55., 77.);
    let items = [
        (Small, short),
        (Medium, wide),
        (Large, tall),
        (Large, tall),
        (Small, short),
    ];
    let stacked: Vec<_> = columns(GroupLayout::Columns, None, items).collect();
    assert_eq!(
        stacked,
        [
            Column {
                items: 0..2,
                size: Size::new(50., 42.)
            },
            Column {
                items: 2..3,
                size: tall
            },
            Column {
                items: 3..4,
                size: tall
            },
            Column {
                items: 4..5,
                size: short
            },
        ]
    );
    for (i, column) in columns(GroupLayout::Row, None, items).enumerate() {
        assert_eq!(column.items, i..i + 1);
        assert_eq!(column.size, items[i].1);
    }
    assert_eq!(columns(GroupLayout::Row, None, items).count(), items.len());
    assert_eq!(columns(GroupLayout::Columns, None, []).count(), 0);
}

#[test]
fn exact_fit_wraps_only_the_next_item_and_height_never_creates_empty_columns() {
    let slots = [(Medium, Size::new(12., 24.25)); 7];
    let spans = |limit| {
        columns(GroupLayout::Columns, limit, slots)
            .map(|c| c.items)
            .collect::<Vec<_>>()
    };
    assert_eq!(spans(Some(48.5)), [0..2, 2..4, 4..6, 6..7]);
    assert_eq!(spans(Some(48.49)).len(), 7);
    assert_eq!(spans(Some(0.)).len(), 7);
    for limit in [Some(72.75), Some(500.), None] {
        assert_eq!(spans(limit), [0..3, 3..6, 6..7]);
    }
}

#[test]
fn inset_and_mirror_keep_fractional_edges_and_clip_zero_width() {
    let rect = Rect::new(1.25, 2.75, 105.5, 31.);
    let inner = rect.inset(Insets::new(3., 4., 5., 6.));
    assert_eq!(inner, Rect::new(4.25, 6.75, 97.5, 21.));
    assert_eq!(
        inner.centered(Size::new(200., 11.)),
        Rect::new(4.25, 11.75, 97.5, 11.)
    );
    assert_eq!(inner.left(Direction::Ltr, 100.), 4.25);
    assert_eq!(inner.left(Direction::Rtl, 100.), -1.75);
    assert_eq!(
        rect.inset(Insets::symmetric(200., 50.)).size(),
        Size::default()
    );
}
