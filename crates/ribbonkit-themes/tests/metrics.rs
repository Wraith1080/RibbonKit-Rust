use ribbonkit_core::{ControlSize, Density};
use ribbonkit_themes::{Direction, Insets, Metrics, Mode, Office2024, Rgb, Size};

fn metrics(density: Density) -> Metrics {
    *Office2024 {
        density,
        ..Default::default()
    }
    .resolve()
    .metrics()
}

#[test]
fn palette_changes_leave_every_measurement_intact() {
    for density in [Density::Compact, Density::Touch] {
        let expected = metrics(density);
        assert_eq!(expected.body_radius, 8.0);
        assert_eq!(expected.body_border, 1.0);
        assert_eq!(expected.control_radius, 4.0);
        assert_eq!(expected.tab_border, 0.0);
        for mode in [Mode::Light, Mode::Dark] {
            for accent in [None, Some(Rgb(0, 121, 107))] {
                for colored_title in [false, true] {
                    let settings = Office2024 {
                        mode,
                        accent,
                        colored_title,
                        density,
                    };
                    assert_eq!(*settings.resolve().metrics(), expected);
                }
            }
        }
    }
}

#[test]
fn tab_headers_preserve_fractional_measurements_and_touch_minimums() {
    let compact = metrics(Density::Compact);
    let touch = metrics(Density::Touch);
    assert_eq!(
        compact.tab_padding,
        Insets {
            start: 12.,
            top: 7.,
            end: 12.,
            bottom: 9.
        }
    );
    assert_eq!(
        touch.tab_padding,
        Insets {
            start: 14.,
            top: 10.,
            end: 14.,
            bottom: 10.
        }
    );
    let content = Size::new(36.25, 15.5);
    assert_eq!(compact.tab_size(content), Size::new(60.25, 31.5));
    assert_eq!(touch.tab_size(content), Size::new(64.25, 44.0));
    assert_eq!(touch.tab_size(Size::new(8.0, 30.5)), Size::new(44.0, 50.5));
}

#[test]
fn touch_groups_can_grow_while_large_buttons_have_fixed_height() {
    let compact = metrics(Density::Compact);
    let touch = metrics(Density::Touch);
    assert_eq!(compact.groups_row_height(50.0), 104.0);
    assert_eq!(compact.groups_row_height(153.5), 104.0);
    assert_eq!(touch.groups_row_height(50.0), 136.0);
    assert_eq!(touch.groups_row_height(153.5), 153.5);
    let narrow = Size::new(57.0, 89.0);
    let wide = Size::new(96.25, 155.0);
    assert_eq!(compact.button_size(ControlSize::Large, narrow), narrow);
    assert_eq!(
        touch.button_size(ControlSize::Large, narrow),
        Size::new(72.0, 136.0)
    );
    assert_eq!(
        touch.button_size(ControlSize::Large, wide),
        Size::new(96.25, 136.0)
    );
}

#[test]
fn ordinary_targets_icons_and_chrome_follow_density() {
    let compact = metrics(Density::Compact);
    let touch = metrics(Density::Touch);
    assert_eq!(compact.chrome_margin, 1.0);
    assert_eq!(touch.chrome_margin, 0.0);
    assert_eq!(compact.icon_size(ControlSize::Large), 32.0);
    assert_eq!(touch.icon_size(ControlSize::Large), 36.0);
    for size in [ControlSize::Small, ControlSize::Medium] {
        assert_eq!(compact.icon_size(size), 16.0);
        assert_eq!(touch.icon_size(size), 20.0);
        let small = Size::new(22.0, 25.0);
        assert_eq!(compact.button_size(size, small), small);
        assert_eq!(touch.button_size(size, small), Size::new(44.0, 44.0));
        assert_eq!(
            touch.button_size(size, Size::new(70.5, 25.0)),
            Size::new(70.5, 44.0)
        );
    }
}

#[test]
fn launcher_stays_short_and_leaves_caption_centered_in_both_directions() {
    for (density, width) in [(Density::Compact, 18.0), (Density::Touch, 44.0)] {
        let m = metrics(density);
        assert_eq!(m.launcher, Size::new(width, 14.0));
        assert_eq!(m.group_label_insets(false), Insets::default());
        let slots = m.group_label_insets(true);
        assert_eq!(m.launcher_glyph_size, 8.);
        assert_eq!(m.launcher_gap, 4.);
        assert_eq!(slots.start, width + m.launcher_gap);
        assert_eq!(slots.end, slots.start);
        let group = 161.5;
        let label = group - slots.start - slots.end;
        for direction in [Direction::Ltr, Direction::Rtl] {
            let x = direction.left(group, slots.start, label);
            assert_eq!(x + label / 2.0, group / 2.0);
            let launcher = direction.left(group, group - width, width);
            assert_eq!(
                launcher,
                if direction == Direction::Ltr {
                    x + label + m.launcher_gap
                } else {
                    0.0
                }
            );
        }
    }
}
