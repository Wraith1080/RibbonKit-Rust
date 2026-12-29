//! Public consumer of the portable adaptive path. No shaper or GPU is needed.
use ribbonkit_core::{
    Command, CommandKind,
    ControlSize::{self, Large, Medium, Small},
    Group, GroupLayout,
    GroupReduction::{self, Collapse, Fixed, Resize, ResizeThenCollapse},
    GroupTier::{Collapsed, Full, Intermediate, Smallest},
    Input, Launcher, Placement, ReducedSizes, RibbonDraft, RibbonSession, Tab, Target, Update,
    reduction::ReductionError,
};
use ribbonkit_themes::{
    Density::{self, Compact, Touch},
    Direction::{Ltr, Rtl},
    Metrics, Office2024, Rect, Size,
    layout::{ExpandedBox, GroupFace, GroupVariant, LayoutError, Measure, TextRequest, TextRole},
};
use std::ptr;

struct Host {
    labels: Vec<(Target, TextRole, Option<Size>)>,
    icons: Vec<(String, ControlSize)>,
    openers: usize,
    caption: Size,
    opener: Size,
    inline: Size,
    regular: bool,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            labels: Vec::new(),
            icons: Vec::new(),
            openers: 0,
            caption: Size::new(20., 14.),
            opener: Size::new(22., 16.),
            inline: Size::new(27.25, 16.),
            regular: true,
        }
    }
}

impl Measure for Host {
    fn text(&mut self, _: TextRequest<'_>) -> Size {
        panic!("expected a variant-specific request")
    }

    fn text_for(&mut self, request: TextRequest<'_>, role: TextRole) -> Size {
        self.labels
            .push((request.target.clone(), role, request.wrap));
        assert_eq!(request.wrap.is_some(), role == TextRole::Command(Large));
        assert_eq!(
            request.font.size,
            if role == TextRole::Caption { 11. } else { 12. }
        );
        match role {
            TextRole::Header => Size::new(40., 16.),
            TextRole::Caption => self.caption,
            TextRole::Opener => {
                assert_eq!(
                    request.label.localization_key.as_deref(),
                    Some("group.name")
                );
                self.openers += 1;
                self.opener
            }
            TextRole::Command(Large) => Size::new(60., request.line_limit(16.) as f32 * 16.),
            TextRole::Command(_) => self.inline,
            _ => panic!("unexpected menu or field measurement"),
        }
    }

    // Exercise the backwards-compatible effective-size adapter.
    fn has_icon(&mut self, item: &Placement) -> bool {
        self.icons.push((item.id.as_str().to_owned(), item.size));
        item.icon_for(item.size) == Some("large")
            || (self.regular && item.icon.as_deref() == Some("regular"))
    }

    fn has_group_icon(&mut self, group: &Group) -> bool {
        group.collapsed_icon.as_deref() == Some("folder")
    }
}

#[test]
fn office_2024_minimize_chrome_uses_density_targets_and_no_divider() {
    for (density, size) in [(Compact, Size::new(24., 22.)), (Touch, Size::new(44., 44.))] {
        let m = metrics(density);
        assert_eq!(m.minimize_button(), size);
        let margin = m.minimize_margin();
        assert_eq!(
            (margin.start, margin.top, margin.end, margin.bottom),
            (0., 6., 8., 0.)
        );
        assert_eq!(m.minimized_divider_height(), 0.);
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

fn group(id: &str, mode: GroupReduction, count: usize) -> Group {
    let mut group = Group::new(id, "Clipboard");
    group.label.localization_key = Some("group.name".into());
    group.layout = GroupLayout::Columns;
    group.reduction = mode;
    group.collapsed_icon = Some("folder".into());
    for i in 0..count {
        let mut item = Placement::new(format!("{id}.{i}"), "edit");
        item.icon = Some("regular".into());
        item.reduced_sizes = ReducedSizes::Two(Medium, Small);
        group.items.push(item);
    }
    group
}

fn session(groups: Vec<Group>) -> RibbonSession {
    let mut tab = Tab::new("home", "Home");
    tab.groups = groups;
    let mut other = Tab::new("other", "Other");
    other.groups.push(group("inactive", ResizeThenCollapse, 3));
    RibbonSession::new(
        RibbonDraft {
            fields: Vec::new(),
            commands: vec![Command::new("edit", "Edit", CommandKind::Toggle)],
            tabs: vec![tab, other],
        }
        .build()
        .unwrap(),
    )
}

fn expanded(variant: &GroupVariant) -> (&ExpandedBox, &[ControlSize]) {
    let GroupFace::Expanded { content, sizes } = &variant.face else {
        panic!("expected expanded content")
    };
    (content, sizes)
}

#[test]
fn exact_thresholds_include_each_margin_once_and_repack_four_commands() {
    let s = session(vec![group("a", ResizeThenCollapse, 4)]);
    for (density, widths, height) in [
        (Compact, [307., 131.5, 83., 53.], 104.),
        (Touch, [315., 143.5, 107., 53.], 161.),
    ] {
        let m = metrics(density);
        let mut host = Host::default();
        let plan = m.measure_classic(&s, &mut host).unwrap();
        let variants = plan.groups()[0].variants();
        assert_eq!(plan.widths().collect::<Vec<_>>(), widths.map(|w| w + 28.));
        assert_eq!(
            variants.iter().map(|v| v.advance).collect::<Vec<_>>(),
            widths
        );
        for (index, size) in [Large, Medium, Small].into_iter().enumerate() {
            let (content, sizes) = expanded(&variants[index]);
            assert_eq!(sizes, &[size; 4]);
            let columns: Vec<_> = content.items.iter().map(|b| b.column).collect();
            assert_eq!(
                columns,
                if index == 0 {
                    [0, 1, 2, 3]
                } else {
                    [0, 0, 0, 1]
                }
            );
            assert_eq!(content.items[0].outer.top, content.items[3].outer.top);
            for b in &content.items {
                assert!(
                    b.target.width >= m.minimum_target() && b.target.height >= m.minimum_target()
                );
                assert_eq!(b.label.is_none(), size == Small);
                assert_eq!(b.icon.unwrap().width, m.icon_size(size));
                assert!(b.outer.top + b.outer.height <= content.caption.top);
            }
        }
        assert_eq!(host.icons.len(), 12);
        assert_eq!(host.labels.len(), 12); // two tabs, caption, opener, eight command labels
        assert_eq!(host.openers, 1);
        let wraps: Vec<_> = host.labels.iter().filter_map(|r| r.2).collect();
        let max_h = if density == Compact { 35. } else { 48. };
        assert_eq!(wraps, [Size::new(76., max_h); 4]);

        let mut scratch = Vec::with_capacity(1);
        let allocation = scratch.as_ptr();
        for step in (0..=1440).chain((0..1440).rev()) {
            let width = step as f32 / 4.;
            let layout = plan.arrange(width, &mut scratch).unwrap();
            let available = (width - 28.).max(0.);
            let index = widths.iter().position(|&w| w <= available).unwrap_or(3);
            let placed = layout.groups().next().unwrap();
            assert!(ptr::eq(placed.face, &variants[index].face));
            assert_eq!(
                placed.tier,
                [Full, Intermediate, Smallest, Collapsed][index]
            );
            assert_eq!(layout.prefix_len, index);
            assert_eq!(layout.frame.row.width, available);
            assert_eq!(layout.frame.row.height, height);
            assert_eq!(layout.body.height, height + 14.);
            assert_eq!(layout.body.width, widths[index] + 28.);
            assert_eq!(layout.extent, widths[index]);
            assert_eq!(layout.overflow, (widths[index] - available).max(0.));
            assert_eq!(layout.strip.height + layout.body.height, plan.height());
            assert_eq!(scratch.as_ptr(), allocation);
        }
        assert_eq!(
            (host.icons.len(), host.labels.len(), host.openers),
            (12, 12, 1)
        );
    }
}

#[test]
fn policy_and_priority_choose_only_legal_faces_even_in_inline_only_hosts() {
    let fixed = group("fixed", Fixed, 1);
    let mut resize = group("resize", Resize, 4);
    resize.reduction_priority = Some(-3);
    let collapse = group("collapse", Collapse, 3);
    let mut both = group("both", ResizeThenCollapse, 2);
    both.reduction_priority = Some(0);
    let s = session(vec![fixed, resize, collapse, both]);
    let m = metrics(Compact);
    let mut host = Host::default();
    let plan = m.measure_classic(&s, &mut host).unwrap();
    for (group, mode) in plan
        .groups()
        .iter()
        .zip([Fixed, Resize, Collapse, ResizeThenCollapse])
    {
        assert_eq!(
            group.variants().iter().map(|v| v.tier).collect::<Vec<_>>(),
            mode.tiers()
        );
    }
    // 85 + 307 + 233 + 159. Both compact stacks of the last group hit the 72 floor.
    let mut scratch = Vec::new();
    for (budget, tiers, extent) in [
        (784., [Full; 4], 784.),
        (783., [Full, Full, Full, Intermediate], 708.),
        (707., [Full, Full, Full, Collapsed], 678.),
        (677., [Full, Intermediate, Full, Collapsed], 502.5),
        (0., [Full, Smallest, Collapsed, Collapsed], 274.),
    ] {
        let layout = plan.arrange(budget + 28., &mut scratch).unwrap();
        assert_eq!(layout.groups().map(|g| g.tier).collect::<Vec<_>>(), tiers);
        assert_eq!(layout.extent, extent);
        assert_eq!(layout.overflow, (extent - budget).max(0.));
        let mut x = 14.;
        for g in layout.groups() {
            assert_eq!(
                g.bounds.start,
                x + if g.tier == Collapsed { 1. } else { 4. }
            );
            x += g.advance;
            assert_eq!(g.separator.start, x - 2.);
        }
        assert_eq!(x, 14. + extent);
    }
    assert_eq!(host.openers, 2);
    let inline = m.measure_classic_inline(&s, &mut host).unwrap();
    assert_eq!(host.openers, 2);
    let narrow = inline.arrange(0., &mut scratch).unwrap();
    assert_eq!(
        narrow.groups().map(|g| g.tier).collect::<Vec<_>>(),
        [Full, Smallest, Full, Intermediate]
    );
    assert!(inline.flyout(&"both".into()).is_none());
    assert_eq!(m.layout(&s, &mut host).unwrap().body.width, 812.);
    assert_eq!(host.openers, 2);
}

#[test]
fn wide_inline_text_and_long_localized_openers_can_save_nothing() {
    let s = session(vec![group("a", ResizeThenCollapse, 2)]);
    let mut host = Host {
        inline: Size::new(233.5, 16.),
        opener: Size::new(198., 16.),
        ..Default::default()
    };
    let m = metrics(Compact);
    let a = m.measure_classic(&s, &mut host).unwrap();
    let mut scratch = Vec::new();
    let layout = a.arrange(100., &mut scratch).unwrap();
    assert_eq!(layout.groups().next().unwrap().tier, Smallest);
    assert_eq!(
        (layout.extent, layout.overflow, layout.prefix_len),
        (83., 11., 1)
    );
    host.opener.width = 22.;
    let b = m.measure_classic(&s, &mut host).unwrap();
    let layout = b.arrange(100., &mut scratch).unwrap();
    assert_eq!(layout.groups().next().unwrap().tier, Collapsed);
    assert_eq!((layout.extent, layout.overflow), (53., 0.));
}

#[test]
fn effective_size_controls_icon_fallback_wrapping_and_text_only_width() {
    let mut g = group("a", Resize, 2);
    g.items[0].large_icon = Some("large".into());
    g.items[1].large_icon = Some("missing".into());
    let s = session(vec![g]);
    let m = metrics(Compact);
    let mut host = Host {
        regular: false,
        inline: Size::new(180.25, 16.),
        ..Default::default()
    };
    let before = m.measure_classic(&s, &mut host).unwrap();
    let v = before.groups()[0].variants();
    let (large, _) = expanded(&v[0]);
    assert_eq!(large.items[0].icon.unwrap().width, 32.);
    assert!(large.items[1].icon.is_none());
    assert_eq!(
        host.labels.iter().filter_map(|r| r.2).collect::<Vec<_>>(),
        [Size::new(76., 35.), Size::new(76., 48.)]
    );
    for variant in &v[1..] {
        let (content, _) = expanded(variant);
        for b in &content.items {
            assert!(b.icon.is_none());
            assert_eq!(b.label.unwrap().width, 180.25);
            assert_eq!(b.target.width, 190.25);
        }
    }
    let mut scratch = Vec::new();
    assert_eq!(
        before
            .arrange(120., &mut scratch)
            .unwrap()
            .groups()
            .next()
            .unwrap()
            .tier,
        Full
    );
    host.regular = true;
    let after = m.measure_classic(&s, &mut host).unwrap();
    let v = after.groups()[0].variants();
    assert_eq!(expanded(&v[0]).0.items[1].icon.unwrap().width, 32.);
    let small = &expanded(&v[2]).0.items[0];
    assert_eq!(small.icon.unwrap().width, 16.);
    assert_eq!(small.label, None);
    assert_eq!(
        after
            .arrange(120., &mut scratch)
            .unwrap()
            .groups()
            .next()
            .unwrap()
            .tier,
        Smallest
    );
    assert_eq!(s.definition().tabs()[0].groups[0].items[0].size, Large);
}

#[test]
fn visible_vectors_and_each_occurrence_size_are_measured_only_once() {
    let mut g = group("a", Resize, 3);
    g.items[0].reduced_sizes = ReducedSizes::Two(Medium, Large);
    g.items[1].reduced_sizes = ReducedSizes::One(Small);
    g.items[2].reduced_sizes = ReducedSizes::Keep;
    let mut s = session(vec![g, group("hidden", Collapse, 1)]);
    s.apply([
        Update::Visible(Target::Group("hidden".into()), false),
        Update::Enabled(Target::Group("a".into()), false),
    ])
    .unwrap();
    let m = metrics(Compact);
    let mut host = Host::default();
    let plan = m.measure_classic(&s, &mut host).unwrap();
    assert_eq!(plan.groups().len(), 1);
    assert_eq!(host.openers, 0);
    assert_eq!(host.icons.len(), 5);
    assert_eq!(host.labels.len(), 7);
    assert_eq!(
        expanded(&plan.groups()[0].variants()[2]).1,
        [Large, Small, Large]
    );
    s.apply([Update::Visible(Target::Placement("a.1".into()), false)])
        .unwrap();
    let mut host = Host::default();
    let next = m.measure_classic(&s, &mut host).unwrap();
    let v = next.groups()[0].variants();
    assert_eq!(v.len(), 2); // Smallest now matches Full, skipping a non-adjacent duplicate.
    assert_eq!(v[1].tier, Intermediate);
    assert_eq!(host.icons.len(), 3);
    assert_eq!(expanded(&v[0]).0.items[1].id.as_str(), "a.2");
    assert!(
        s.dispatch(Input::SelectTab("other".into()))
            .unwrap()
            .changed
    );
    let other = m.measure_classic(&s, &mut host).unwrap();
    assert_eq!(other.groups()[0].id.as_str(), "inactive");
    assert_eq!(plan.groups()[0].id.as_str(), "a");
}

#[test]
fn touch_uses_the_tallest_legal_variant_even_if_full_is_shorter() {
    let mut g = group("a", ResizeThenCollapse, 3);
    for item in &mut g.items {
        item.size = Small;
        item.reduced_sizes = ReducedSizes::One(Medium);
    }
    let s = session(vec![g]);
    let m = metrics(Touch);
    let mut host = Host {
        inline: Size::new(48., 54.),
        ..Default::default()
    };
    let fixed = m.layout(&s, &mut host).unwrap();
    assert_eq!(m.frame(&fixed, 600.).row.height, 161.);
    let plan = m.measure_classic(&s, &mut host).unwrap();
    let mut tiers = vec![];
    for w in [800., 10., 125., 0.] {
        let layout = plan.arrange(w, &mut tiers).unwrap();
        assert_eq!(layout.frame.row.height, 203.); // 3 × (54 + 4 + 2), caption 21, margin 2
    }
    let mut short = group("b", Resize, 1);
    short.items[0].size = Small;
    short.items[0].reduced_sizes = ReducedSizes::Keep;
    let plan = m.measure_classic(&session(vec![short]), &mut host).unwrap();
    assert_eq!(plan.arrange(0., &mut tiers).unwrap().frame.row.height, 136.);
}

#[test]
fn opener_and_flyout_have_distinct_geometry_and_mirror_once() {
    for density in [Compact, Touch] {
        let mut g = group("a", Collapse, 3);
        let mut launcher = Launcher::new("launch", "More");
        launcher.visible = true;
        g.launcher = Some(launcher);
        let s = session(vec![g]);
        let m = metrics(density);
        let plan = m.measure_classic(&s, &mut Host::default()).unwrap();
        let mut scratch = vec![];
        let layout = plan.arrange(80.75, &mut scratch).unwrap();
        let placed = layout.groups().next().unwrap();
        let GroupFace::Collapsed(opener) = placed.face else {
            panic!("missing opener")
        };
        assert_eq!(placed.bounds.width, 48.);
        assert_eq!(layout.overflow, 0.25);
        assert_eq!(placed.place(opener.target), placed.bounds);
        assert_eq!(opener.target, opener.chrome);
        assert_eq!(opener.focus.width, opener.target.width - 4.);
        let icon = opener.icon.unwrap();
        assert_eq!(icon.size(), Size::new(32., 32.));
        assert_eq!(opener.label.top, icon.top + icon.height + 4.);
        assert_eq!(
            opener.chevron.top,
            opener.label.top + opener.label.height + 3.
        );
        assert_eq!(opener.chevron.size(), Size::new(7., 3.5));
        assert_eq!(m.opener.chevron_stroke, 1.5);
        let full = &plan.groups()[0].variants()[0];
        let flyout = plan.flyout(placed.id).unwrap();
        assert!(ptr::eq(expanded(full).0, flyout.content));
        assert_eq!(flyout.content_bounds.size(), full.bounds.size());
        assert_eq!(flyout.panel.width, full.bounds.width + 14.);
        assert_eq!(flyout.panel.height, full.bounds.height + 10.);
        assert_eq!(flyout.panel.start, 4.);
        assert_eq!(flyout.panel.top, 2.);
        assert_eq!(flyout.outer.width, flyout.panel.width + 12.);
        assert_eq!(flyout.outer.height, flyout.panel.height + 10.);
        assert_eq!(flyout.content.items.len(), 3);
        let launcher = flyout.content.launcher.as_ref().unwrap().target;
        assert_eq!(launcher.size(), m.launcher);
        let caption = flyout.content.caption;
        for direction in [Ltr, Rtl] {
            let width = 80.75;
            let center = |r: Rect| r.left(direction, width) + r.width / 2.;
            for rect in [icon, opener.label, opener.chevron, opener.focus] {
                assert_eq!(center(placed.place(rect)), center(placed.bounds));
            }
            assert_eq!(
                center(placed.separator) > center(placed.bounds),
                direction == Ltr
            );
            let w = flyout.content_bounds.width;
            assert_eq!(caption.left(direction, w) + caption.width / 2., w / 2.);
            assert_eq!(
                launcher.left(direction, w) > caption.left(direction, w),
                direction == Ltr
            );
        }
    }
}

#[test]
fn absent_assets_keep_the_group_name_and_arrow_and_empty_groups_have_no_opener() {
    for density in [Compact, Touch] {
        let m = metrics(density);
        let mut g = group("a", Collapse, 0);
        g.collapsed_icon = Some("missing".into());
        let mut launcher = Launcher::new("launch", "More");
        launcher.visible = true;
        g.launcher = Some(launcher);
        let mut s = session(vec![g, group("b", ResizeThenCollapse, 1)]);
        s.apply([Update::Visible(Target::Command("edit".into()), false)])
            .unwrap();
        let mut host = Host {
            opener: Size::new(10., 16.),
            ..Default::default()
        };
        let plan = m.measure_classic(&s, &mut host).unwrap();
        assert_eq!(host.openers, 1);
        assert_eq!(plan.groups()[1].variants().len(), 1);
        assert!(plan.flyout(&"b".into()).is_none());
        assert!(plan.flyout(&"a".into()).unwrap().content.launcher.is_some());
        let mut scratch = vec![];
        let layout = plan.arrange(0., &mut scratch).unwrap();
        let first = layout.groups().next().unwrap();
        let GroupFace::Collapsed(opener) = first.face else {
            panic!("missing opener")
        };
        assert_eq!(opener.icon, None);
        assert_eq!(opener.label.size(), host.opener);
        assert!(opener.chevron.top > opener.label.top + opener.label.height);
        assert_eq!(first.bounds.width, if density == Touch { 44. } else { 26. });
        s.apply([Update::Visible(Target::Placement("launch".into()), false)])
            .unwrap();
        assert!(
            m.measure_classic(&s, &mut host)
                .unwrap()
                .flyout(&"a".into())
                .is_none()
        );
        assert_eq!(host.openers, 1);
    }
}

#[test]
fn empty_selection_and_invalid_budgets_do_not_leak_geometry() {
    let m = metrics(Compact);
    let mut s = session(vec![]);
    let mut host = Host::default();
    let mut scratch = vec![];
    let empty = m.measure_classic(&s, &mut host).unwrap();
    let layout = empty.arrange(250., &mut scratch).unwrap();
    assert_eq!(layout.extent, 0.);
    assert_eq!(layout.frame.row.height, 104.);
    assert_eq!(layout.headers.len(), 2);
    s.apply([
        Update::Visible(Target::Tab("home".into()), false),
        Update::Visible(Target::Tab("other".into()), false),
    ])
    .unwrap();
    let none = m.measure_classic(&s, &mut host).unwrap();
    assert_eq!(host.labels.len(), 2);
    assert_eq!(none.height(), 0.);
    let layout = none.arrange(f32::INFINITY, &mut scratch).unwrap();
    assert_eq!(layout.frame, Default::default());
    assert_eq!(layout.body, Size::default());
    for bad in [-1., f32::NAN, f32::NEG_INFINITY] {
        assert_eq!(
            none.arrange(bad, &mut scratch).unwrap_err(),
            ReductionError::InvalidBudget
        );
    }
}

#[test]
fn reject_invalid_extents_even_when_the_bad_candidate_would_never_fit() {
    let mut g = group("a", ResizeThenCollapse, 2);
    g.layout = GroupLayout::Row;
    let s = session(vec![g]);
    let m = metrics(Compact);
    for value in [f32::NAN, f32::INFINITY, -1.] {
        let mut host = Host {
            opener: Size::new(value, 16.),
            ..Default::default()
        };
        assert_eq!(
            m.measure_classic(&s, &mut host).unwrap_err(),
            LayoutError::InvalidTextSize(Target::Group("a".into()))
        );
        assert!(m.measure_classic_inline(&s, &mut host).is_ok());
        host.inline.width = value;
        assert_eq!(
            m.measure_classic(&s, &mut host).unwrap_err(),
            LayoutError::InvalidTextSize(Target::Placement("a.0".into()))
        );
    }
    let mut host = Host {
        inline: Size::new(f32::MAX, 16.),
        ..Default::default()
    };
    assert_eq!(
        m.measure_classic(&s, &mut host).unwrap_err(),
        LayoutError::Overflow
    );
}
