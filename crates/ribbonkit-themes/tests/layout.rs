use ribbonkit_core::{
    Command, CommandKind,
    ControlSize::{self, Large, Medium, Small},
    Density, Group, GroupLayout, Input, Launcher, Placement, RibbonDraft, RibbonSession, Tab,
    Target, Update,
};
use ribbonkit_themes::{
    Direction::{Ltr, Rtl},
    Metrics, Mode, Office2024, Rect, Rgb, Size,
    layout::{LayoutError, Measure, RibbonLayout, TextRequest},
};

// Synthetic shaped extents, independent of string byte counts and installed fonts.
struct Fixture {
    header: Size,
    caption: Size,
    medium: Size,
    large: Size,
    wraps: Vec<Size>,
    measured: Vec<Target>,
}

impl Default for Fixture {
    fn default() -> Self {
        Self {
            header: Size::new(40., 16.),
            caption: Size::new(32., 14.),
            medium: Size::new(27.25, 16.),
            large: Size::new(40., 16.),
            wraps: Vec::new(),
            measured: Vec::new(),
        }
    }
}

impl Measure for Fixture {
    fn text(&mut self, request: TextRequest<'_>) -> Size {
        self.measured.push(request.target.clone());
        assert_eq!(request.font.family, "Segoe UI");
        match request.target {
            Target::Group(_) => {
                assert_eq!(request.font.size, 11.);
                self.caption
            }
            Target::Tab(_) => {
                assert_eq!(request.font.size, 12.);
                self.header
            }
            Target::Placement(_) => {
                assert_eq!(request.font.size, 12.);
                if let Some(limit) = request.wrap {
                    self.wraps.push(limit);
                    let lines = request.line_limit(16.);
                    Size::new(
                        self.large.width.min(limit.width),
                        self.large.height.min(lines as f32 * 16.),
                    )
                } else {
                    assert_eq!(request.line_limit(16.), 1);
                    self.medium
                }
            }
            Target::Command(_) | Target::Field(_) | Target::Choice(..) => {
                panic!("expected a placement-specific request")
            }
        }
    }

    fn has_icon(&mut self, item: &Placement) -> bool {
        item.icon_for(item.size) == Some("edit.svg")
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

fn draft(sizes: &[ControlSize]) -> RibbonDraft {
    let mut group = Group::new("clipboard", "Clipboard");
    group.layout = GroupLayout::Columns;
    for (i, &size) in sizes.iter().enumerate() {
        let mut item = Placement::new(format!("p{i}"), "edit");
        item.size = size;
        item.icon = Some("edit.svg".into());
        group.items.push(item);
    }
    let mut launcher = Launcher::new("more", "More options");
    launcher.visible = true;
    group.launcher = Some(launcher);
    let mut home = Tab::new("home", "Home");
    home.groups.push(group);
    RibbonDraft {
        fields: Vec::new(),
        commands: vec![Command::new("edit", "Edit", CommandKind::Toggle)],
        tabs: vec![home, Tab::new("view", "View")],
    }
}

fn session(sizes: &[ControlSize]) -> RibbonSession {
    RibbonSession::new(draft(sizes).build().unwrap())
}

#[test]
fn typed_presentations_are_measured_only_when_visible_in_both_plans() {
    use ribbonkit_core::Menu;
    let metrics = metrics(Density::Compact);
    let mut divided = Placement::new("extra", "edit");
    divided.separator_before = true;
    for item in [
        Placement::drop_down("extra", "Options", Menu::default()),
        Placement::split("extra", "edit", Menu::default()),
        divided,
    ] {
        let mut draft = draft(&[Large]);
        draft.tabs[0].groups[0].items.push(item);
        let mut session = RibbonSession::new(draft.build().unwrap());
        let mut host = Fixture::default();
        assert_eq!(
            metrics.layout(&session, &mut host).unwrap().groups[0]
                .items
                .len(),
            2
        );
        assert!(metrics.measure_classic(&session, &mut host).is_ok());
        assert!(host.measured.contains(&Target::Placement("extra".into())));
        host.measured.clear();
        session
            .apply([Update::Visible(Target::Placement("extra".into()), false)])
            .unwrap();
        assert_eq!(
            metrics.layout(&session, &mut host).unwrap().groups[0]
                .items
                .len(),
            1
        );
        assert!(metrics.measure_classic(&session, &mut host).is_ok());
        assert!(!host.measured.contains(&Target::Placement("extra".into())));
    }
}

#[test]
fn unsupported_field_bindings_never_become_executable_buttons() {
    use ribbonkit_core::{Control, Field, FieldKind, FieldValue};
    let mut draft = draft(&[Large]);
    draft.fields.push(Field::new(
        "size",
        "Size",
        FieldKind::Text,
        FieldValue::Text("12".into()),
    ));
    draft.tabs[0].groups[0].items.push(Placement::with_control(
        "editor",
        Control::TextBox {
            field: "size".into(),
            read_only: false,
        },
    ));
    let mut session = RibbonSession::new(draft.build().unwrap());
    let mut host = Fixture::default();
    let metrics = metrics(Density::Compact);
    let unsupported = LayoutError::UnsupportedPlacement("editor".into());
    assert_eq!(
        metrics.layout(&session, &mut host).err(),
        Some(unsupported.clone())
    );
    assert_eq!(
        metrics.measure_classic(&session, &mut host).err(),
        Some(unsupported)
    );
    session
        .apply([Update::Visible(Target::Field("size".into()), false)])
        .unwrap();
    assert_eq!(
        metrics.layout(&session, &mut host).unwrap().groups[0]
            .items
            .len(),
        1
    );
    assert!(metrics.measure_classic(&session, &mut host).is_ok());
}

fn layout(m: &Metrics, session: &RibbonSession) -> RibbonLayout {
    m.layout(session, &mut Fixture::default()).unwrap()
}

#[test]
fn clipboard_has_a_large_command_beside_three_medium_commands() {
    let m = metrics(Density::Compact);
    let mut host = Fixture::default();
    let plan = m
        .layout(&session(&[Large, Medium, Medium, Medium]), &mut host)
        .unwrap();
    assert_eq!(host.measured.len(), 7); // Two tabs, one caption, four labels, one pass.
    assert_eq!(plan.strip, Size::new(134., 36.));
    assert_eq!(plan.body, Size::new(153.25, 118.));
    assert_eq!(plan.height(), 154.);
    assert_eq!(plan.headers[0].target, Rect::new(2., 4., 64., 32.));
    assert_eq!(plan.headers[0].label, Rect::new(14., 11., 40., 16.));
    assert_eq!(plan.headers[1].hover_marker, Rect::new(76., 33.5, 44., 2.5));
    assert_eq!(plan.marker, Some(Rect::new(12., 33., 44., 3.)));
    let frame = m.frame(&plan, 800.);
    assert_eq!(frame.card, Rect::new(7., 37., 786., 110.));
    assert_eq!(frame.row, Rect::new(14., 40., 772., 104.));
    let group = &plan.groups[0];
    assert_eq!(group.bounds, Rect::new(18., 42., 114.25, 102.));
    assert_eq!(group.separator, Rect::new(137.25, 50., 1., 84.));
    assert_eq!(group.caption, Rect::new(42., 126., 66.25, 14.));
    let paste = &group.items[0];
    assert_eq!(paste.outer, paste.target);
    assert_eq!(paste.target, Rect::new(18., 43.5, 54., 78.));
    assert_eq!(paste.chrome, Rect::new(19., 44.5, 52., 76.));
    assert_eq!(paste.icon, Some(Rect::new(29., 52.5, 32., 32.)));
    assert_eq!(paste.label, Some(Rect::new(25., 88.5, 40., 32.)));
    for (i, item) in group.items[1..].iter().enumerate() {
        assert_eq!(item.column, 1);
        assert_eq!(
            item.target,
            Rect::new(72., 49.5 + 22. * i as f32, 60.25, 22.)
        );
        assert_eq!(item.icon.unwrap().width, 16.);
        assert_eq!(item.label.unwrap().start, 98.);
    }
}

#[test]
fn medium_rows_align_across_groups_with_and_without_large_commands_and_icons() {
    let mut d = draft(&[Large, Medium, Medium, Medium, Medium]);
    let mut editing = Group::new("editing", "Editing");
    editing.layout = GroupLayout::Columns;
    for id in ["find", "replace", "select"] {
        let mut item = Placement::new(id, "edit");
        item.size = Medium;
        editing.items.push(item);
    }
    d.tabs[0].groups.push(editing);
    let session = RibbonSession::new(d.build().unwrap());
    for density in [Density::Compact, Density::Touch] {
        let mut host = Fixture {
            medium: Size::new(30., 15.),
            ..Default::default()
        };
        let plan = metrics(density).layout(&session, &mut host).unwrap();
        let clipboard = &plan.groups[0].items;
        let editing = &plan.groups[1].items;
        for (with_icon, text_only) in clipboard[1..4].iter().zip(editing) {
            assert!(with_icon.icon.is_some() && text_only.icon.is_none());
            assert_eq!(with_icon.target.top, text_only.target.top);
            assert_eq!(with_icon.target.height, text_only.target.height);
            assert_eq!(with_icon.label.unwrap().top, text_only.label.unwrap().top);
        }
        assert_eq!(clipboard[4].target.top, editing[0].target.top);
    }
}

#[test]
fn one_visible_column_has_a_floor_without_stretching_commands() {
    let m = metrics(Density::Compact);
    for sizes in [&[Large][..], &[Medium, Small, Small], &[Small]] {
        let mut host = Fixture {
            caption: Size::new(20., 14.),
            ..Default::default()
        };
        let mut s = session(sizes);
        let plan = m.layout(&s, &mut host).unwrap();
        let group = &plan.groups[0];
        assert_eq!(group.bounds.width, 72.);
        let center = |r: Rect| r.start + r.width / 2.;
        let launcher = group.launcher.as_ref().unwrap();
        assert_eq!(
            launcher.target.start - (group.caption.start + group.caption.width),
            4.
        );
        for item in &group.items {
            assert_eq!(center(item.target), center(group.bounds));
            assert!(item.target.width < group.bounds.width);
        }
        s.apply([Update::Visible(Target::Placement("more".into()), false)])
            .unwrap();
        let hidden = m.layout(&s, &mut host).unwrap();
        assert_eq!(hidden.groups[0].items, group.items);
        host.caption.width = 153.25;
        let wide = m.layout(&s, &mut host).unwrap();
        assert!(wide.groups[0].bounds.width > group.bounds.width);
        for (item, old) in wide.groups[0].items.iter().zip(&group.items) {
            assert_eq!(item.target.size(), old.target.size());
            assert_eq!(center(item.target), center(wide.groups[0].bounds));
        }
    }
    // Hiding the second Small column must never make the group grow.
    let mut d = draft(&[Small, Small]);
    let group = &mut d.tabs[0].groups[0];
    group.layout = GroupLayout::Row;
    group.launcher = None;
    let mut s = RibbonSession::new(d.build().unwrap());
    assert_eq!(layout(&m, &s).groups[0].bounds.width, 72.);
    s.apply([Update::Visible(Target::Placement("p1".into()), false)])
        .unwrap();
    assert_eq!(layout(&m, &s).groups[0].bounds.width, 72.);
}

#[test]
fn touch_grows_for_three_targets_and_recenters_other_groups() {
    let m = metrics(Density::Touch);
    let mut draft = draft(&[Small, Medium, Small, Small]);
    let mut extra = Group::new("second", "Additional commands");
    let mut lone = Placement::new("lone", "edit");
    lone.size = Medium;
    extra.items.push(lone);
    draft.tabs[0].groups.push(extra);
    let session = RibbonSession::new(draft.build().unwrap());
    let plan = layout(&m, &session);
    assert_eq!(plan.headers[0].target.size(), Size::new(68., 44.));
    assert_eq!(plan.marker.unwrap().width, 48.);
    let row = m.frame(&plan, 800.).row;
    assert_eq!(row.height, 161.);
    let group = &plan.groups[0];
    assert_eq!(
        group.launcher.as_ref().unwrap().target.size(),
        Size::new(44., 14.)
    );
    assert_eq!(group.bounds.height, 159.);
    let first = &group.items[0];
    assert_eq!(first.target.width, group.items[1].target.width);
    assert_eq!(first.icon.unwrap().size(), Size::new(20., 20.));
    assert_eq!(first.label, None);
    assert_eq!(first.outer.height, 46.);
    assert_eq!(first.outer.width, first.target.width + 4.);
    assert_eq!(first.target.height, 44.);
    assert_eq!(first.chrome, first.target);
    assert_eq!(group.items[3].column, 1);
    assert_eq!(group.items[3].outer.top, first.outer.top);
    assert_eq!(
        group.items[3].outer.start,
        first.outer.start + first.outer.width
    );
    let other = &plan.groups[1];
    assert_eq!(other.bounds.top, group.bounds.top);
    assert_eq!(other.items[0].outer.top, first.outer.top + 46.);
    assert_eq!(other.caption.top, group.caption.top);
    assert!(other.bounds.start > group.separator.start);
    assert_eq!(other.separator.height, 141.);
}

#[test]
fn wrapped_large_text_respects_the_available_whole_lines_and_caption() {
    for (density, limit, label_height, target_height) in [
        (Density::Compact, 35., 32., 78.),
        (Density::Touch, 48., 48., 136.),
    ] {
        let mut host = Fixture {
            large: Size::new(230.5, 112.),
            ..Default::default()
        };
        let plan = metrics(density)
            .layout(&session(&[Large]), &mut host)
            .unwrap();
        assert_eq!(host.wraps, [Size::new(76., limit)]);
        let group = &plan.groups[0];
        let item = &group.items[0];
        let label = item.label.unwrap();
        assert_eq!(item.target.height, target_height);
        assert_eq!(label.size(), Size::new(76., label_height));
        assert!(label.top + label.height <= group.caption.top);
        assert_eq!(
            label.top,
            item.icon.unwrap().top + item.icon.unwrap().height + 4.
        );
    }
}

#[test]
fn a_hidden_middle_item_closes_the_gap_while_disabled_and_checked_keep_geometry() {
    let mut s = session(&[Medium, Small, Medium, Small]);
    let m = metrics(Density::Compact);
    let original = layout(&m, &s);
    assert_eq!(original.groups[0].items[3].column, 1);
    assert!(s.dispatch(Input::Activate("p1".into())).unwrap().changed);
    s.apply([Update::Enabled(Target::Command("edit".into()), false)])
        .unwrap();
    assert_eq!(original, layout(&m, &s));
    s.apply([Update::Visible(Target::Placement("p1".into()), false)])
        .unwrap();
    let next = layout(&m, &s);
    let items = &next.groups[0].items;
    assert_eq!(
        items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        ["p0", "p2", "p3"]
    );
    assert!(items.iter().all(|i| i.column == 0));
    assert_eq!(items[2].outer.top, items[0].outer.top + 44.);
    assert!(next.body.width < original.body.width);
    s.apply([Update::Visible(Target::Command("edit".into()), false)])
        .unwrap();
    let empty = layout(&m, &s);
    assert!(empty.groups[0].items.is_empty());
    assert!(empty.groups[0].launcher.is_some());
}

#[test]
fn compact_wraps_at_height_and_row_centers_independently() {
    let mut draft = draft(&[Medium, Small, Medium]);
    let mut host = Fixture {
        medium: Size::new(37., 25.),
        ..Default::default()
    };
    let m = metrics(Density::Compact);
    let stacked = m
        .layout(
            &RibbonSession::new(draft.clone().build().unwrap()),
            &mut host,
        )
        .unwrap();
    let items = &stacked.groups[0].items;
    assert_eq!(items[0].target.height, 31.);
    assert_eq!(items[1].column, 0);
    assert_eq!(items[2].column, 1);
    draft.tabs[0].groups[0].layout = GroupLayout::Row;
    let row = m
        .layout(&RibbonSession::new(draft.build().unwrap()), &mut host)
        .unwrap();
    let items = &row.groups[0].items;
    assert_eq!(items[1].outer.size(), Size::new(28., 24.));
    assert_eq!(items[2].column, 2);
    assert_eq!(items[1].outer.top - items[0].outer.top, 3.5);
}

#[test]
fn rtl_mirrors_every_box_once_and_long_captions_center_with_or_without_a_launcher() {
    for density in [Density::Compact, Density::Touch] {
        let m = metrics(density);
        let mut s = session(&[Large, Medium, Small]);
        for visible in [true, false] {
            s.apply([Update::Visible(Target::Placement("more".into()), visible)])
                .unwrap();
            let mut host = Fixture {
                caption: Size::new(283.375, 14.),
                ..Default::default()
            };
            let plan = m.layout(&s, &mut host).unwrap();
            let g = &plan.groups[0];
            assert_eq!(g.caption.width, 283.375);
            assert_eq!(g.launcher.is_some(), visible);
            for w in [0., 90., 752.625] {
                let mut boxes = vec![g.bounds, g.caption, g.separator, plan.marker.unwrap()];
                for header in &plan.headers {
                    boxes.extend([header.target, header.label, header.hover_marker]);
                }
                for item in &g.items {
                    boxes.extend([item.outer, item.target, item.chrome]);
                    boxes.extend(item.icon);
                    boxes.extend(item.label);
                }
                if let Some(launcher) = &g.launcher {
                    boxes.push(launcher.target);
                    assert!(
                        launcher.target.left(Rtl, w) + launcher.target.width + m.launcher_gap
                            <= g.caption.left(Rtl, w)
                    );
                    assert!(
                        launcher.target.start >= g.caption.start + g.caption.width + m.launcher_gap
                    );
                }
                for r in boxes {
                    assert!((Rtl.left(w, r.left(Rtl, w), r.width) - r.left(Ltr, w)).abs() < 0.01);
                }
                for dir in [Ltr, Rtl] {
                    let center = |r: Rect| r.left(dir, w) + r.width * 0.5;
                    assert_eq!(center(g.caption), center(g.bounds));
                    let medium = &g.items[1];
                    let icon = center(medium.icon.unwrap());
                    let label = center(medium.label.unwrap());
                    assert_eq!(icon < label, dir == Ltr);
                    assert_eq!(center(g.items[0].outer) < center(medium.outer), dir == Ltr);
                }
            }
        }
    }
}

#[test]
fn selection_and_visibility_drive_projection_without_measuring_inactive_content() {
    let m = metrics(Density::Compact);
    let mut s = session(&[Large]);
    let home = Target::Tab("home".into());
    let view = Target::Tab("view".into());
    let group = Target::Group("clipboard".into());
    let initial = layout(&m, &s);
    s.apply([Update::Enabled(home.clone(), false)]).unwrap();
    assert_eq!(initial, layout(&m, &s));
    s.apply([Update::Visible(group.clone(), false)]).unwrap();
    assert!(layout(&m, &s).groups.is_empty());
    s.apply([Update::Visible(group, true)]).unwrap();
    assert!(s.dispatch(Input::SelectTab("view".into())).unwrap().changed);
    let mut host = Fixture::default();
    let empty = m.layout(&s, &mut host).unwrap();
    assert_eq!(host.measured, [home.clone(), view.clone()]);
    assert!(empty.groups.is_empty());
    assert_eq!(empty.body.height, initial.body.height);
    assert_eq!(empty.headers, initial.headers);
    assert_eq!(empty.marker.unwrap().start, 76.);
    s.apply([Update::Visible(view.clone(), false)]).unwrap();
    let fallback = layout(&m, &s);
    assert_eq!(fallback.headers.len(), 1);
    assert_eq!(fallback.groups, initial.groups);
    s.apply([Update::Visible(home, false)]).unwrap();
    assert_eq!(layout(&m, &s), RibbonLayout::default());
}

#[test]
fn iconless_small_falls_back_to_a_label_and_changing_assets_keeps_its_id() {
    let m = metrics(Density::Compact);
    let mut draft = draft(&[Small]);
    let mut s = RibbonSession::new(draft.clone().build().unwrap());
    let original = layout(&m, &s);
    let before = &original.groups[0].items[0];
    assert!(before.icon.is_some() && before.label.is_none());
    draft.tabs[0].groups[0].items[0].icon = Some("missing.svg".into());
    s.replace_definition(draft.build().unwrap());
    let next = layout(&m, &s);
    let after = &next.groups[0].items[0];
    assert_eq!(after.id, before.id);
    assert!(after.icon.is_none());
    assert_eq!(after.label.unwrap().width, 27.25);
    assert_eq!(after.target.width, 37.25);
    assert_eq!(
        s.definition().group(&"clipboard".into()).unwrap().items[0].size,
        Small
    );
}

#[test]
fn constrained_frames_and_color_changes_reuse_the_natural_plan() {
    let s = session(&[Large, Small, Medium]);
    let m = metrics(Density::Compact);
    let plan = layout(&m, &s);
    let theme = Office2024 {
        mode: Mode::Dark,
        accent: Some(Rgb(0, 121, 107)),
        colored_title: true,
        ..Default::default()
    }
    .resolve();
    assert_eq!(plan, layout(theme.metrics(), &s));
    for width in [0., 1.5, 9.75, 50., 1500.] {
        let frame = m.frame(&plan, width);
        for rect in [frame.strip, frame.card, frame.row] {
            assert!(rect.width >= 0. && rect.start + rect.width <= width);
        }
        assert_eq!(frame.row.width, (width - 28.).max(0.));
        assert_eq!(frame.row.height, 104.);
    }
}

#[test]
fn all_fixed_adaptive_geometry_matches_m2_even_when_the_viewport_disappears() {
    use ribbonkit_themes::layout::GroupFace;
    for density in [Density::Compact, Density::Touch] {
        for composition in [GroupLayout::Row, GroupLayout::Columns] {
            let m = metrics(density);
            let mut d = draft(&[Large, Medium, Small, Medium, Small]);
            d.tabs[0].groups[0].layout = composition;
            let mut second = Group::new("second", "Second");
            second.items.push(Placement::new("last", "edit"));
            d.tabs[0].groups.push(second);
            let s = RibbonSession::new(d.build().unwrap());
            let mut host = Fixture::default();
            let fixed = m.layout(&s, &mut host).unwrap();
            let old_requests = std::mem::take(&mut host.measured);
            let measured = m.measure_classic(&s, &mut host).unwrap();
            assert_eq!(host.measured, old_requests);
            let mut scratch = Vec::new();
            for width in [800., fixed.body.width, 125.25, 10., 0.] {
                let layout = measured.arrange(width, &mut scratch).unwrap();
                assert_eq!(layout.frame, m.frame(&fixed, width));
                assert_eq!(layout.strip, fixed.strip);
                assert_eq!(layout.body, fixed.body);
                assert_eq!(layout.headers, fixed.headers);
                assert_eq!(layout.marker, fixed.marker);
                assert_eq!(layout.groups().len(), fixed.groups.len());
                for (placed, g) in layout.groups().zip(&fixed.groups) {
                    assert_eq!(placed.id, &g.id);
                    assert_eq!(placed.bounds, g.bounds, "host width {width}");
                    assert_eq!(placed.separator, g.separator);
                    let GroupFace::Expanded { content, .. } = placed.face else {
                        panic!("fixed opener")
                    };
                    assert_eq!(placed.place(content.caption), g.caption);
                    assert_eq!(
                        content
                            .launcher
                            .as_ref()
                            .map(|l| (&l.id, placed.place(l.target))),
                        g.launcher.as_ref().map(|l| (&l.id, l.target))
                    );
                    assert_eq!(content.items.len(), g.items.len());
                    for (local, old) in content.items.iter().zip(&g.items) {
                        assert_eq!(local.id, old.id);
                        assert_eq!(local.column, old.column);
                        assert_eq!(placed.place(local.target), old.target);
                        assert_eq!(placed.place(local.chrome), old.chrome);
                        assert_eq!(placed.place(local.outer), old.outer);
                        assert_eq!(local.icon.map(|r| placed.place(r)), old.icon);
                        assert_eq!(local.label.map(|r| placed.place(r)), old.label);
                    }
                }
            }
        }
    }
}

#[test]
fn bad_measurements_cannot_publish_nonfinite_geometry() {
    let m = metrics(Density::Compact);
    let s = session(&[Large]);
    for value in [f32::NAN, -1., f32::INFINITY] {
        let mut host = Fixture {
            caption: Size::new(24., value),
            ..Default::default()
        };
        assert_eq!(
            m.layout(&s, &mut host),
            Err(LayoutError::InvalidTextSize(Target::Group(
                "clipboard".into()
            )))
        );
    }
    let mut host = Fixture {
        header: Size::new(f32::MAX, 14.),
        ..Default::default()
    };
    assert_eq!(m.layout(&s, &mut host), Err(LayoutError::Overflow));
}

fn contains(parent: Rect, child: Rect) -> bool {
    let tolerance = 0.01;
    child.width >= 0.
        && child.height >= 0.
        && child.start >= parent.start - tolerance
        && child.top >= parent.top - tolerance
        && child.start + child.width <= parent.start + parent.width + tolerance
        && child.top + child.height <= parent.top + parent.height + tolerance
}

fn separate(a: Rect, b: Rect) -> bool {
    a.start + a.width <= b.start + 0.01
        || b.start + b.width <= a.start + 0.01
        || a.top + a.height <= b.top + 0.01
        || b.top + b.height <= a.top + 0.01
}

#[test]
fn all_four_item_size_sequences_keep_targets_disjoint_and_content_inside_chrome() {
    for density in [Density::Compact, Density::Touch] {
        let m = metrics(density);
        for composition in [GroupLayout::Row, GroupLayout::Columns] {
            for mut case in 0..81 {
                let sizes = [(); 4].map(|_| {
                    let size = [Large, Medium, Small][case % 3];
                    case /= 3;
                    size
                });
                let mut draft = draft(&sizes);
                draft.tabs[0].groups[0].layout = composition;
                let session = RibbonSession::new(draft.build().unwrap());
                let mut host = Fixture {
                    caption: Size::new(45.125, 14.3),
                    medium: Size::new(37.7, 18.1),
                    ..Default::default()
                };
                let plan = m.layout(&session, &mut host).unwrap();
                let group = &plan.groups[0];
                let launcher = group.launcher.as_ref().unwrap().target;
                assert!(contains(group.bounds, launcher));
                assert!(separate(group.caption, launcher));
                assert_eq!(group.items.len(), sizes.len());
                for (index, item) in group.items.iter().enumerate() {
                    assert_eq!(item.id.as_str(), format!("p{index}"));
                    assert!(contains(group.bounds, item.outer));
                    assert!(contains(item.outer, item.target));
                    assert!(contains(item.target, item.chrome));
                    assert!(item.target.width >= m.minimum_target());
                    assert!(item.target.height >= m.minimum_target());
                    assert!(separate(item.outer, group.caption));
                    assert!(separate(item.outer, launcher));
                    let icon = item.icon.unwrap();
                    assert!(contains(item.chrome, icon));
                    if let Some(label) = item.label {
                        assert!(contains(item.chrome, label));
                        assert!(separate(icon, label));
                    }
                    for previous in &group.items[..index] {
                        assert!(separate(item.outer, previous.outer));
                    }
                }
            }
        }
    }
}
