//! Geometry and measurement contracts available to an independent host.
use ribbonkit_core::{
    Command, CommandKind, Control,
    ControlSize::*,
    Group, GroupLayout, GroupReduction,
    GroupTier::*,
    Label, Menu, MenuEntry, MenuRow, Placement, ReducedSizes, RibbonDraft, RibbonSession,
    SplitLayout, Tab, Target, Update,
    reduction::{GroupCandidates, ReductionPlan},
};
use ribbonkit_themes::{
    Density::{self, Compact, Touch},
    Direction::{Ltr, Rtl},
    Insets, Metrics, Mode, Office2024, Rect, Rgb, Size,
    SplitPart::*,
    SplitState,
    layout::{
        GroupFace, ItemParts, Measure, MenuLineKind, PopupAnchor, PopupKind, TextRequest, TextRole,
    },
};

#[derive(Default)]
struct Host {
    calls: usize,
    large_text_height: Option<f32>,
    help_widths: Vec<f32>,
}

impl Measure for Host {
    fn has_icon(&mut self, item: &Placement) -> bool {
        self.calls += 1;
        item.icon.as_deref() == Some("paste")
    }
    fn has_menu_icon(&mut self, key: &str) -> bool {
        key == "regular"
    }
    fn text(&mut self, _: TextRequest<'_>) -> Size {
        unreachable!()
    }
    fn text_for(&mut self, req: TextRequest<'_>, role: TextRole) -> Size {
        self.calls += 1;
        match role {
            TextRole::Help => {
                let w = req.wrap.unwrap().width;
                self.help_widths.push(w);
                Size::new(w, 16. * (760. / w).ceil())
            }
            TextRole::MenuTitle if req.label.fallback == "Tall" => Size::new(60., 40.),
            TextRole::Command(Large) => Size::new(66., self.large_text_height.unwrap_or(32.)),
            TextRole::Opener => Size::new(24., 14.),
            _ => Size::new(40., 16.),
        }
    }
}

fn metrics(density: Density) -> Metrics {
    *Office2024 {
        density,
        ..Default::default()
    }
    .resolve()
    .metrics()
}

fn session(items: Vec<Placement>) -> RibbonSession {
    let mut group = Group::new("clipboard", "Clipboard");
    group.layout = GroupLayout::Columns;
    group.reduction = GroupReduction::ResizeThenCollapse;
    group.items = items;
    let mut home = Tab::new("home", "Home");
    home.groups.push(group);
    RibbonSession::new(
        RibbonDraft {
            fields: Vec::new(),
            commands: vec![
                Command::new("paste", "Paste", CommandKind::Action),
                Command::new("tall", "Tall", CommandKind::Toggle),
            ],
            tabs: vec![home],
        }
        .build()
        .unwrap(),
    )
}

fn split() -> Placement {
    let mut item = Placement::with_control(
        "split",
        Control::Split {
            primary: "paste".into(),
            layout: SplitLayout::Vertical,
            menu: Menu::default(),
        },
    );
    item.icon = Some("paste".into());
    item.large_icon = Some("missing".into());
    item.reduced_sizes = ReducedSizes::Two(Medium, Small);
    item
}

fn anchor() -> PopupAnchor {
    PopupAnchor {
        client: Rect::new(0., 0., 640., 400.),
        anchor: Rect::new(550., 330., 60., 30.),
        direction: Ltr,
        kind: PopupKind::Below,
    }
}

#[test]
fn vertical_split_centers_the_caption_and_chevron_clear_of_the_bottom_edge() {
    let s = session(vec![split()]);
    for density in [Compact, Touch] {
        let m = metrics(density);
        let mut reference = None;
        for height in [16., 32.] {
            let mut host = Host {
                large_text_height: Some(height),
                ..Default::default()
            };
            let layout = m.layout(&s, &mut host).unwrap();
            let item = &layout.groups[0].items[0];
            let ItemParts::Split {
                primary,
                arrow,
                chevron,
                ..
            } = item.parts
            else {
                panic!()
            };
            let geometry = (item.icon, primary, arrow);
            assert_eq!(*reference.get_or_insert(geometry), geometry);
            let label = item.label.unwrap();
            let gap = m.split(Large).vertical_gap;
            assert!(label.top >= arrow.top);
            assert_eq!(chevron.top - (label.top + label.height), gap);
            let bottom = item.chrome.top + item.chrome.height;
            let clearance = bottom - (chevron.top + chevron.height);
            assert!(clearance >= gap);
            assert_eq!(
                clearance - (label.top - arrow.top),
                gap.max(m.button.large_padding.bottom)
            );
            if height == 16. {
                assert_eq!(label.height, height);
                for scale in [1., 1.25, 1.5, 2.] {
                    assert!(
                        (bottom * scale).round() - ((chevron.top + chevron.height) * scale).round()
                            >= 4.
                    );
                }
            }
        }
    }
}

#[test]
fn split_regions_reorient_reuse_measurements_and_mirror_on_a_shared_edge() {
    for density in [Compact, Touch] {
        let m = metrics(density);
        let mut host = Host::default();
        // On Touch the horizontal split alone is wider than the vertical
        // one. Reducing its neighbor lets both share a column.
        let mut options = Placement::drop_down("options", "Options", Menu::default());
        options.reduced_sizes = ReducedSizes::One(Medium);
        let s = session(vec![split(), options]);
        let fixed = m.layout(&s, &mut host).unwrap();
        assert!(matches!(
            fixed.groups[0].items[1].parts,
            ItemParts::DropDown { .. }
        ));
        let plan = m.measure_classic(&s, &mut host).unwrap();
        let calls = host.calls;
        let widths: Vec<_> = plan.widths().collect();
        let mut tiers = Vec::new();
        let mut orientations = Vec::new();
        for &width in widths.iter().chain(widths.iter().rev()) {
            let layout = plan.arrange(width, &mut tiers).unwrap();
            let group = layout.groups().next().unwrap();
            let GroupFace::Expanded { content, .. } = group.face else {
                continue;
            };
            let item = content.items[0].map_rects(|r| group.place(r));
            if group.tier == Full {
                assert_eq!(item, fixed.groups[0].items[0]);
            }
            for dir in [Ltr, Rtl] {
                let mapped = item.map_rects(|r| Rect {
                    start: r.left(dir, width),
                    ..r
                });
                let ItemParts::Split {
                    layout,
                    primary,
                    arrow,
                    chevron,
                } = mapped.parts
                else {
                    panic!()
                };
                orientations.push(layout);
                if density == Touch {
                    for half in [primary, arrow] {
                        assert!(half.width >= 44. && half.height >= 44.);
                    }
                }
                assert!(chevron.top >= arrow.top && chevron.start >= arrow.start);
                for scale in [1., 1.25, 1.5, 2.] {
                    let snap = |v: f32| (v * scale).round();
                    if group.tier == Full {
                        assert_eq!(layout, SplitLayout::Vertical);
                        assert_eq!(primary.width, arrow.width);
                        assert_eq!(snap(primary.top + primary.height), snap(arrow.top));
                        assert!(mapped.label.unwrap().top >= arrow.top);
                        assert_eq!(mapped.icon.unwrap().width, m.icon_size(Large));
                    } else {
                        assert_eq!(layout, SplitLayout::Horizontal);
                        assert_eq!(arrow.width, if density == Touch { 44. } else { 15. });
                        let (left, right) = if dir == Ltr {
                            (primary, arrow)
                        } else {
                            (arrow, primary)
                        };
                        assert_eq!(snap(left.start + left.width), snap(right.start));
                    }
                }
            }
        }
        assert!(
            orientations.contains(&SplitLayout::Horizontal)
                && orientations.contains(&SplitLayout::Vertical)
        );
        let full = plan.flyout(&"clipboard".into()).unwrap();
        assert!(matches!(
            full.content.items[0].parts,
            ItemParts::Split {
                layout: SplitLayout::Vertical,
                ..
            }
        ));
        assert_eq!(host.calls, calls);
    }
}

#[test]
fn missing_icon_and_column_breaks_survive_reorder_and_hide() {
    let mut paste = split();
    paste.icon = None;
    let mut a = Placement::new("a", "paste");
    a.size = Medium;
    let mut b = a.clone();
    b.id = "b".into();
    b.separator_before = true;
    let mut host = Host::default();
    let mut s = session(vec![a.clone(), b.clone(), paste]);
    let m = metrics(Touch);
    let layout = m.layout(&s, &mut host).unwrap();
    let items = &layout.groups[0].items;
    assert_eq!(items[1].column, 1);
    assert_eq!(items[1].divider.unwrap().width, 1.);
    assert!(matches!(
        items[2].parts,
        ItemParts::Split {
            layout: SplitLayout::Horizontal,
            ..
        }
    ));
    assert!(items[2].label.is_some() && items[2].target.width >= 116.);
    s.apply([Update::Visible(Target::Placement("a".into()), false)])
        .unwrap();
    assert!(
        m.layout(&s, &mut host).unwrap().groups[0].items[0]
            .divider
            .is_none()
    );
    let reversed = session(vec![b, a]);
    let layout = m.layout(&reversed, &mut host).unwrap();
    assert!(
        layout.groups[0]
            .items
            .iter()
            .all(|b| b.column == 0 && b.divider.is_none())
    );
}

#[test]
fn priority_fit_boundaries_are_reversible() {
    let candidates = [
        GroupCandidates {
            reduction: GroupReduction::ResizeThenCollapse,
            priority: Some(1),
            advances: &[
                (Full, 212.),
                (Intermediate, 164.),
                (Smallest, 164.),
                (Collapsed, 72.),
            ],
        },
        GroupCandidates {
            reduction: GroupReduction::Fixed,
            priority: None,
            advances: &[(Full, 88.)],
        },
    ];
    let plan = ReductionPlan::new(&candidates).unwrap();
    let cases = [
        (328., Full),
        (327.75, Intermediate),
        (280.25, Intermediate),
        (280., Intermediate),
        (279.75, Collapsed),
        (188., Collapsed),
        (180., Collapsed),
    ];
    for &(width, tier) in cases.iter().chain(cases.iter().rev()) {
        let fit = plan.fit(width - 28.).unwrap();
        assert_eq!(fit.tiers(&mut Vec::new()), [tier, Full]);
        assert_eq!(fit.overflow, if width == 180. { 8. } else { 0. });
    }
}

#[test]
fn popup_anchors_flip_clip_and_use_physical_shadow_edges() {
    let margin = metrics(Compact).menu().card.shadow_margin;
    let card = Size::new(200., 140.);
    let mut p = anchor();
    assert_eq!(
        p.place(card, margin).unwrap().card,
        Rect::new(432., 190., 200., 140.)
    );
    p.direction = Rtl;
    assert_eq!(
        p.place(card, margin).unwrap().card,
        Rect::new(410., 190., 200., 140.)
    );
    p.kind = PopupKind::Submenu;
    p.anchor = Rect::new(12., 80., 180., 32.);
    assert_eq!(p.place(card, margin).unwrap().card.start * 1.25, 240.);
    for direction in [Ltr, Rtl] {
        for kind in [PopupKind::Submenu, PopupKind::Below, PopupKind::Gallery] {
            for x in [16., 630.] {
                for y in [22., 410.] {
                    let a = PopupAnchor {
                        direction,
                        kind,
                        client: Rect::new(20., 30., 640., 400.),
                        anchor: Rect::new(x, y, 60., 32.),
                    };
                    let result = a.place(card, margin).unwrap();
                    assert!(result.anchor.width < 60. && result.anchor.height < 32.);
                    let r = result.card;
                    assert!(
                        r.start >= 24.
                            && r.top >= 32.
                            && r.start + r.width <= 656.
                            && r.top + r.height <= 422.
                    );
                    if kind == PopupKind::Below {
                        assert_eq!(r.top, if y == 22. { 54. } else { 270. });
                    }
                    if kind == PopupKind::Submenu {
                        assert_eq!(r.start, if x == 16. { 76. } else { 430. });
                    }
                }
            }
        }
    }
    p.anchor = Rect::new(100., 90., 440., 30.);
    assert_eq!(p.place(card, margin).unwrap().card.top, 120.);
    p.anchor.start = 640.;
    assert!(p.place(card, margin).is_none());
    assert!(anchor().place(Size::default(), Insets::default()).is_none());
}

fn rows() -> Menu {
    Menu::new([
        MenuRow::command("one", "paste").into(),
        MenuRow::command("two", "tall").into(),
        MenuRow::command("three", "paste").into(),
    ])
}

#[test]
fn gaps_round_individually_and_hidden_rows_take_no_space() {
    let mut s = session(vec![Placement::drop_down("options", "Options", rows())]);
    let m = metrics(Compact);
    let measure = |s: &RibbonSession, scale| {
        m.measure_menu(s, &"options".into(), anchor(), scale, &mut Host::default())
            .unwrap()
            .unwrap()
    };
    for (scale, extent) in [(1., 116.), (1.25, 115.2), (1.5, 116.), (2., 116.)] {
        let panel = measure(&s, scale);
        assert!((panel.extent - extent).abs() < 0.001);
        assert_eq!(panel.viewport, Rect::new(7., 7., 200., panel.extent));
        assert_eq!(panel.lines[1].bounds.height, 48.);
        assert_eq!(panel.placement.card.height, 14. + panel.extent);
        assert!(panel.scrollbar.is_none());
    }
    s.apply([Update::Visible(Target::Placement("two".into()), false)])
        .unwrap();
    assert_eq!(measure(&s, 1.).extent, 66.);
}

#[test]
fn rich_content_constrains_before_wrapping_and_reserves_one_scrollbar() {
    let mut rich = MenuRow::command("rich", "paste");
    rich.icon = Some("regular".into());
    rich.large_icon = Some("missing".into());
    rich.help = Some(Label::new("Long help"));
    let mut menu = Menu::new([
        MenuEntry::Section {
            id: "empty".into(),
            label: Label::new("Hidden"),
        },
        MenuEntry::Section {
            id: "shown".into(),
            label: Label::new("Formats"),
        },
        rich.into(),
        MenuEntry::Separator,
        MenuRow::branch("branch", "More", rows()).into(),
        MenuEntry::Separator,
    ]);
    menu.heading = Some(Label::new("Paste options"));
    let mut s = session(vec![Placement::drop_down("options", "Paste", menu)]);
    let mut p = anchor();
    p.client = Rect::new(0., 0., 280., 190.);
    p.anchor = Rect::new(4., 0., 32., 24.);
    let mut host = Host::default();
    let m = metrics(Compact);
    let panel = m
        .measure_menu(&s, &"options".into(), p, 1., &mut host)
        .unwrap()
        .unwrap();
    assert_eq!(host.help_widths, [214., 202.]);
    assert!(panel.heading.unwrap().top < panel.viewport.top);
    assert_eq!(panel.scrollbar.unwrap().width, 12.);
    assert_eq!(panel.lines.len(), 4);
    assert!(matches!(panel.lines[0].kind, MenuLineKind::Section(_)));
    assert_eq!(panel.lines[1].icon.unwrap().width, 16.);
    assert_eq!(panel.lines[1].help.unwrap().width, 202.);
    assert!(panel.lines[3].arrow.is_some());
    assert!(panel.extent > panel.viewport.height);
    p.client.height = 45.;
    assert!(
        m.measure_menu(&s, &"options".into(), p, 1., &mut host)
            .unwrap()
            .is_none()
    );
    s.apply([
        Update::Visible(Target::Command("paste".into()), false),
        Update::Visible(Target::Placement("branch".into()), false),
    ])
    .unwrap();
    assert!(
        m.measure_menu(&s, &"options".into(), anchor(), 1., &mut host)
            .unwrap()
            .is_none()
    );
}

#[test]
fn divider_changes_tier_width_even_when_all_command_sizes_stay_fixed() {
    let first = Placement::new("one", "paste");
    let mut second = Placement::new("two", "paste");
    second.separator_before = true;
    let s = session(vec![first, second]);
    let plan = metrics(Compact)
        .measure_classic_inline(&s, &mut Host::default())
        .unwrap();
    let variants = plan.groups()[0].variants();
    assert_eq!(variants.len(), 3);
    for (v, height) in variants.iter().zip([44., 32., 20.]) {
        let GroupFace::Expanded { content, sizes } = &v.face else {
            panic!()
        };
        assert_eq!(sizes, &[Large, Large]);
        assert_eq!(content.items[1].divider.unwrap().height, height);
    }
    assert_eq!(variants[0].advance - variants[2].advance, 4.);
}

#[test]
fn touch_caps_only_the_scrolling_list_and_keeps_every_row() {
    let menu = Menu::new((0..12).map(|i| MenuRow::command(format!("item{i}"), "paste").into()));
    let s = session(vec![Placement::drop_down("menu", "Choices", menu)]);
    let mut p = anchor();
    p.client.height = 1000.;
    let layout = metrics(Touch)
        .measure_menu(&s, &"menu".into(), p, 1., &mut Host::default())
        .unwrap()
        .unwrap();
    assert_eq!(layout.placement.card.height, 340.);
    assert_eq!(layout.extent, 12. * 44. + 11. * 2.);
    assert_eq!(layout.viewport.height, 326.);
    assert_eq!(layout.lines.len(), 12);
    assert!(layout.scrollbar.is_some());
}

#[test]
fn input_and_gallery_roles_keep_accent_independent_of_density() {
    let accent = Rgb(0, 121, 107);
    for (mode, surface, edge, hover, tile) in [
        (Mode::Light, 255, 209, 97, 224),
        (Mode::Dark, 32, 85, 184, 64),
    ] {
        for density in [Compact, Touch] {
            let theme = Office2024 {
                mode,
                density,
                accent: Some(accent),
                ..Default::default()
            }
            .resolve();
            let colors = theme.input_colors();
            let gray = |v| Rgb(v, v, v);
            assert_eq!(colors.surface, gray(surface));
            assert_eq!(colors.border, gray(edge));
            assert_eq!(colors.hover_border, gray(hover));
            assert_eq!(colors.gallery_hover_border, gray(tile));
            assert_eq!(
                (
                    colors.focus_border,
                    colors.selection,
                    colors.selection_opacity
                ),
                (accent, accent, 0.35)
            );
            let input = theme.metrics().input();
            let gallery = theme.metrics().gallery();
            assert_eq!(
                (input.width, input.indicator, input.radio_dot),
                (130., 14., 6.)
            );
            assert_eq!(input.mixed_bar, Size::new(7., 2.));
            assert_eq!(gallery.card.padding, Insets::symmetric(5., 5.));
            assert_eq!(gallery.repeat_arrows, density == Compact);
            assert_eq!(
                (input.min_height, gallery.strip_height, gallery.opener_width),
                if density == Compact {
                    (24., 54., 17.)
                } else {
                    (44., 60., 44.)
                }
            );
        }
    }
}

#[test]
fn paired_washes_follow_part_eligibility_and_preserve_check() {
    for (mode, companion, hover) in [(Mode::Light, 236, 230), (Mode::Dark, 42, 51)] {
        let theme = Office2024 {
            mode,
            accent: Some(Rgb(0, 121, 107)),
            ..Default::default()
        }
        .resolve();
        let c = theme.menu_colors();
        let state = SplitState {
            hovered: Some(Primary),
            ..Default::default()
        };
        let both = c.split_layers(state, true, true);
        assert_eq!(both.primary, Some(Rgb(hover, hover, hover)));
        assert_eq!(both.arrow, Some(Rgb(companion, companion, companion)));
        assert_eq!(c.split_layers(state, false, true).arrow, None);
        let checked = SplitState {
            checked: true,
            ..Default::default()
        };
        let rest = c.split_layers(checked, true, true);
        assert_eq!(rest.arrow, None);
        assert_eq!(rest.checked_edge, Some(theme.colors().checked));
        let open = c.split_layers(
            SplitState {
                open: true,
                hovered: Some(Arrow),
                ..checked
            },
            true,
            true,
        );
        assert_eq!(open.primary, rest.primary);
        assert_eq!(open.arrow, Some(theme.colors().pressed));
    }
}

#[test]
fn scrolled_branch_uses_the_visible_row_after_gap_rounding_and_rtl_flip() {
    let s = session(vec![Placement::drop_down(
        "options",
        "Options",
        Menu::new([
            MenuRow::command("first", "paste").into(),
            MenuRow::branch("branch", "More", rows()).into(),
        ]),
    )]);
    for (scale, gap) in [(1.25, 1.6), (1.5, 2.)] {
        let m = metrics(Compact);
        let mut p = anchor();
        p.direction = Rtl;
        p.anchor = Rect::new(8., 10., 20., 22.);
        let panel = m
            .measure_menu(&s, &"options".into(), p, scale, &mut Host::default())
            .unwrap()
            .unwrap();
        let id = "branch".into();
        let start = 32. + gap;
        let visible = panel.row_anchor(&id, start + 12., Rtl).unwrap();
        assert!((visible.height - 20.).abs() < 0.001);
        assert_eq!(visible.top, panel.placement.card.top + panel.viewport.top);
        let child = PopupAnchor {
            anchor: visible,
            kind: PopupKind::Submenu,
            ..p
        }
        .place(Size::new(210., 96.), m.menu().card.shadow_margin)
        .unwrap();
        assert_eq!(child.card.start, visible.start + visible.width);
        assert!(panel.row_anchor(&id, start + 32., Rtl).is_none());
    }
}

#[test]
fn radio_columns_and_divider_survive_adaptive_fit_and_restore_full_in_flyout() {
    use ribbonkit_core::{ChoiceCatalog, ChoiceItem, Field, FieldKind, FieldValue, Target, Update};
    let catalog =
        ChoiceCatalog::new((0..7).map(|i| ChoiceItem::new(i.to_string(), "Line spacing")));
    let field = Field::new(
        "spacing",
        "Spacing",
        FieldKind::Choice(catalog),
        FieldValue::Selected("1".into()),
    );
    let mut group = Group::new("options", "Options");
    group.layout = GroupLayout::Columns;
    group.reduction = GroupReduction::ResizeThenCollapse;
    let mut radio = Placement::radio_set("lines", "spacing");
    radio.separator_before = true;
    group.items = vec![Placement::check_box("check", "toggle"), radio];
    let mut tab = Tab::new("controls", "Controls");
    tab.groups.push(group);
    let mut s = RibbonSession::new(
        RibbonDraft {
            commands: vec![Command::new("toggle", "Toggle", CommandKind::Toggle)],
            fields: vec![field],
            tabs: vec![tab],
        }
        .build()
        .unwrap(),
    );
    for density in [Compact, Touch] {
        let mut host = Host::default();
        let plan = metrics(density).measure_classic(&s, &mut host).unwrap();
        let calls = host.calls;
        let mut scratch = vec![];
        let narrow = plan.arrange(1., &mut scratch).unwrap();
        assert!(matches!(
            narrow.groups().next().unwrap().face,
            GroupFace::Collapsed(_)
        ));
        let full = plan.flyout(&"options".into()).unwrap();
        let set = &full.content.items[1];
        assert!(set.divider.is_some());
        assert_eq!(set.radios.len(), 7);
        assert_eq!(set.radios[0].target.start, set.radios[2].target.start);
        assert!(set.radios[3].target.start > set.radios[0].target.start);
        assert_eq!(set.radios[6].target.top, set.radios[0].target.top);
        for r in &set.radios {
            assert_eq!(r.indicator.width, 14.);
            assert!(r.indicator.start + r.indicator.width < r.label.start);
            assert!(r.target.height >= if density == Touch { 44. } else { 24. });
            assert!(r.target.top + r.target.height <= set.target.top + set.target.height);
        }
        assert_eq!(host.calls, calls);
    }
    s.apply([
        Update::Visible(Target::Placement("check".into()), false),
        Update::Visible(Target::Choice("spacing".into(), "0".into()), false),
    ])
    .unwrap();
    let layout = metrics(Compact).layout(&s, &mut Host::default()).unwrap();
    let set = &layout.groups[0].items[0];
    assert!(set.divider.is_none());
    assert_eq!(set.radios[0].id.as_str(), "1");
}
