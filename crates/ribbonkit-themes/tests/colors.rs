use ribbonkit_themes::{ButtonLayers, ButtonState, Colors, Density, Mode, Office2024, Rgb};

const TEAL: Rgb = Rgb(0, 121, 107);
const BLUE: Rgb = Rgb(43, 87, 154);

fn rgb(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgb(r, g, b)
}

fn settings(mode: Mode) -> Office2024 {
    Office2024 {
        mode,
        ..Default::default()
    }
}

#[test]
fn classic_overflow_uses_opaque_office_surfaces_and_pressed_openers() {
    for (mode, background, edge) in [
        (Mode::Light, 0xffffff, 0xd1d1d1),
        (Mode::Dark, 0x202020, 0x555555),
    ] {
        let theme = settings(mode).resolve();
        let c = theme.colors();
        let roles = theme.classic_colors();
        assert_eq!(roles.strip_scroll, rgb(background));
        assert_eq!(roles.body_scroll, c.body);
        assert_eq!(roles.flyout, rgb(background));
        assert_eq!(roles.flyout_border, rgb(edge));
        assert_eq!(roles.opener_text, c.primary_text);
        assert_eq!(roles.chevron, c.secondary_text);
        for checked in [false, true] {
            for hovered in [false, true] {
                for pressed in [false, true] {
                    let fill = c.opener_fill(ButtonState {
                        checked,
                        hovered,
                        pressed,
                    });
                    assert_eq!(
                        fill,
                        if checked || pressed {
                            c.pressed
                        } else if hovered {
                            c.hover
                        } else {
                            c.body
                        }
                    );
                }
            }
        }
        let flyout = theme.metrics().flyout;
        assert_eq!((flyout.border, flyout.radius), (1., 6.));
        assert_eq!(
            (
                flyout.shadow.blur_radius,
                flyout.shadow.offset_y,
                flyout.shadow.opacity
            ),
            (8., 2., 0.25)
        );
        let custom = Office2024 {
            mode,
            accent: Some(TEAL),
            colored_title: true,
            density: Density::Touch,
        }
        .resolve();
        assert_eq!(custom.classic_colors(), roles);
        assert_eq!(custom.metrics().flyout, flyout);
        assert_eq!(custom.control_opacity(false), 0.4);
    }
}

#[test]
fn automatic_light_matches_office_2024() {
    let defaults = Office2024::default();
    assert_eq!(defaults.mode, Mode::Light);
    assert_eq!(defaults.density, Density::Compact);
    assert_eq!(defaults.accent, None);
    assert!(!defaults.colored_title);
    assert_eq!(
        *defaults.resolve().colors(),
        Colors {
            surround: rgb(0xffffff),
            tab_strip: rgb(0xffffff),
            body: rgb(0xffffff),
            control_surface: rgb(0xffffff),
            body_border: rgb(0xe0e0e0),
            group_separator: rgb(0xe0e0e0),
            primary_text: rgb(0x1a1a1a),
            secondary_text: rgb(0x616161),
            accent: rgb(0x2b579a),
            title_background: rgb(0xf3f3f3),
            title_text: rgb(0x1a1a1a),
            selected_tab_text: rgb(0x2b579a),
            selected_tab_underline: rgb(0x2b579a),
            hover_tab_underline: rgb(0xb8b8b8),
            hover: rgb(0xe6e6e6),
            pressed: rgb(0xdadada),
            checked: rgb(0xd9e1ed),
            checked_hover: rgb(0xc4d0e3),
        }
    );
}

#[test]
fn dark_overlay_inherits_blue_but_uses_a_lighter_tab_marker() {
    assert_eq!(
        *settings(Mode::Dark).resolve().colors(),
        Colors {
            surround: rgb(0x181818),
            tab_strip: rgb(0x181818),
            body: rgb(0x202020),
            control_surface: rgb(0x202020),
            body_border: rgb(0x3a3a3a),
            group_separator: rgb(0x404040),
            primary_text: rgb(0xf2f2f2),
            secondary_text: rgb(0xb8b8b8),
            accent: rgb(0x2b579a),
            title_background: rgb(0x181818),
            title_text: rgb(0xf2f2f2),
            selected_tab_text: rgb(0x75b6e8),
            selected_tab_underline: rgb(0x75b6e8),
            hover_tab_underline: rgb(0x858585),
            hover: rgb(0x333333),
            pressed: rgb(0x404040),
            checked: rgb(0x233f59),
            checked_hover: rgb(0x2b4d6c),
        }
    );
}

#[test]
fn explicit_accents_change_only_the_wpf_override_roles() {
    for (mode, accent, checked, checked_hover) in [
        (Mode::Light, TEAL, 0xd1e7e4, 0xb8d9d6),
        (Mode::Dark, TEAL, 0x003a33, 0x004940),
        (Mode::Light, Rgb::BLACK, 0xd1d1d1, 0xb8b8b8),
        (Mode::Dark, Rgb::BLACK, 0x000000, 0x000000),
        (Mode::Light, Rgb::WHITE, 0xffffff, 0xffffff),
        (Mode::Dark, Rgb::WHITE, 0x7a7a7a, 0x999999),
    ] {
        let mut options = settings(mode);
        let base = options.resolve();
        options.accent = Some(accent);
        let custom = options.resolve();
        assert_eq!(
            *custom.colors(),
            Colors {
                accent,
                selected_tab_text: accent,
                selected_tab_underline: accent,
                checked: rgb(checked),
                checked_hover: rgb(checked_hover),
                ..*base.colors()
            }
        );
        assert_eq!(custom.metrics(), base.metrics());
    }
}

#[test]
fn half_channels_round_to_even_in_both_directions() {
    let options = Office2024 {
        accent: Some(Rgb(230, 180, 130)),
        ..Default::default()
    };
    // Light wash yields 250.5, 241.5 and 232.5 before rounding.
    assert_eq!(options.resolve().colors().checked, Rgb(250, 242, 232));
}

#[test]
fn resetting_explicit_blue_restores_the_dark_overlay_and_title_independently() {
    let mut a = settings(Mode::Dark);
    let b = a;
    let original = b.resolve();
    a.colored_title = true;
    let auto_title = a.resolve();
    assert_eq!(auto_title.colors().title_background, BLUE);
    assert_eq!(auto_title.colors().title_text, Rgb::WHITE);
    a.accent = Some(BLUE);
    let explicit = a.resolve();
    assert_eq!(explicit.colors().selected_tab_text, BLUE);
    assert_ne!(explicit.colors().checked, auto_title.colors().checked);
    assert_eq!(b.resolve(), original);
    a.accent = None;
    assert_eq!(a.resolve(), auto_title);
    a.colored_title = false;
    assert_eq!(a.resolve(), original);
}

#[test]
fn title_uses_linear_channels_and_wpf_threshold() {
    for mode in [Mode::Light, Mode::Dark] {
        for (accent, ink) in [
            (Rgb::WHITE, Rgb::BLACK),
            (Rgb::BLACK, Rgb::WHITE),
            (rgb(0x757575), Rgb::WHITE),
            (rgb(0x767676), Rgb::BLACK),
            (TEAL, Rgb::WHITE),
            (rgb(0xff0000), Rgb::BLACK),
        ] {
            let mut options = Office2024 {
                accent: Some(accent),
                ..settings(mode)
            };
            let neutral = options.resolve();
            options.colored_title = true;
            assert_eq!(
                *options.resolve().colors(),
                Colors {
                    title_background: accent,
                    title_text: ink,
                    ..*neutral.colors()
                }
            );
            options.colored_title = false;
            assert_eq!(options.resolve(), neutral);
        }
    }
}

#[test]
fn mode_round_trip_preserves_density_accent_and_other_instances() {
    let mut a = Office2024 {
        density: Density::Touch,
        accent: Some(TEAL),
        colored_title: true,
        mode: Mode::Light,
    };
    let before = a.resolve();
    let b = Office2024::default();
    a.mode = Mode::Dark;
    let dark = a.resolve();
    assert_eq!(dark.colors().title_background, TEAL);
    assert_eq!(dark.colors().checked, rgb(0x003a33));
    assert_eq!(before.metrics(), dark.metrics());
    assert_eq!(b.resolve().colors().accent, BLUE);
    a.mode = Mode::Light;
    assert_eq!(a.resolve(), before);
    a.density = Density::Compact;
    assert_eq!(a.resolve().colors(), before.colors());
    assert_ne!(a.resolve().metrics(), before.metrics());
}

#[test]
fn neutral_toggle_washes_stack_in_template_order() {
    for mode in [Mode::Light, Mode::Dark] {
        let theme = settings(mode).resolve();
        let colors = theme.colors();
        let mut state = ButtonState::default();
        assert_eq!(colors.button_layers(state).fill(), None);
        state.checked = true;
        assert_eq!(colors.button_layers(state).fill(), Some(colors.checked));
        state.hovered = true;
        let both = colors.button_layers(state);
        assert_eq!(
            both,
            ButtonLayers {
                check: Some(colors.checked),
                hover: Some(colors.hover),
                press: None
            }
        );
        assert_eq!(both.fill(), Some(colors.hover));
        assert_ne!(both.fill(), Some(colors.checked_hover));
        state.pressed = true;
        assert_eq!(colors.button_layers(state).fill(), Some(colors.pressed));
        state.checked = false;
        assert_eq!(colors.button_layers(state).check, None);
        assert_eq!(colors.button_layers(state).fill(), Some(colors.pressed));
        assert_eq!(theme.control_opacity(false), 0.4);
        assert_eq!(theme.control_opacity(true), 1.0);
    }
}

#[test]
fn contrast_diagnostics_preserve_low_contrast_custom_colors() {
    assert_eq!(Rgb::WHITE.contrast_ratio(Rgb::BLACK), 21.0);
    let strip = settings(Mode::Dark).resolve().colors().tab_strip;
    for (accent, expected) in [(BLUE, 2.48), (TEAL, 3.34)] {
        let theme = Office2024 {
            accent: Some(accent),
            ..settings(Mode::Dark)
        }
        .resolve();
        assert_eq!(theme.colors().selected_tab_text, accent);
        assert!((accent.contrast_ratio(strip) - expected).abs() < 0.005);
    }
}

#[test]
fn focus_uses_the_live_accent_or_the_stronger_contrast_on_the_painted_surface() {
    for (mode, accent, expected) in [
        (Mode::Light, None, BLUE),
        (Mode::Dark, None, Rgb::WHITE),
        (Mode::Dark, Some(TEAL), TEAL),
        (Mode::Light, Some(Rgb::WHITE), Rgb::BLACK),
    ] {
        let theme = Office2024 {
            mode,
            accent,
            ..Default::default()
        }
        .resolve();
        let c = theme.colors();
        assert_eq!(c.focus_ink(c.tab_strip), expected);
        for surface in [c.body, c.checked, c.hover, c.pressed, c.accent] {
            let ink = c.focus_ink(surface);
            assert!(ink.contrast_ratio(surface) >= 3.);
            if ink != c.accent {
                assert!(c.accent.contrast_ratio(surface) < 3.);
                assert!(ink.contrast_ratio(surface) >= Rgb::BLACK.contrast_ratio(surface));
                assert!(ink.contrast_ratio(surface) >= Rgb::WHITE.contrast_ratio(surface));
            }
        }
    }
}
