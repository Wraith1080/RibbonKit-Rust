//! Render a fixed logical scene into a hidden native window. No desktop capture.
use crate::{Page, Showcase};
use gpui::{App, Bounds, QuitMode, WindowBounds, WindowOptions, point, prelude::*, px, size};
use std::{path::Path, time::Instant};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 560;
const WIDE_EDITOR: u32 = 900;

pub enum Set {
    Default,
    Foundation,
    Popup,
    Menu,
    Split,
    Branches,
    Options,
}

pub fn run(set: Set) {
    let menu = matches!(set, Set::Menu);
    let split = matches!(set, Set::Split);
    let branches = matches!(set, Set::Branches);
    let options = matches!(set, Set::Options);
    let foundation = options || branches || menu || split || matches!(set, Set::Foundation);
    let popup = matches!(set, Set::Popup);
    // This invisible render target has no interactive UI. Avoid publishing a short-lived
    // HWND to UIA while its scale changes. The live app and probes keep AccessKit enabled.
    let app = gpui::Application::new_inaccessible(gpui_platform::current_platform(false));
    let app = app.with_assets(crate::foundation::Assets);
    app.with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            crate::bind_keys(cx);
            let (scene_width, scene_height) = if options || branches {
                (1180, 650)
            } else if split {
                (WIDE_EDITOR, 540)
            } else if menu {
                (765, 600)
            } else if foundation {
                (765, 540)
            } else {
                (WIDTH, HEIGHT)
            };
            // set_scale_factor changes layout and painting but doesn't resize the swap chain.
            // Allocate enough physical pixels for the largest sample, then crop the padding.
            let max_width = if foundation { WIDE_EDITOR } else { WIDTH };
            let width = px((max_width * 2 + 8) as f32);
            let height = px((HEIGHT.max(scene_height.min(600)) * 2 + 8) as f32);
            let task = cx.open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    titlebar: None,
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(0.), px(0.)),
                        size(width, height),
                    ))),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let mut demo = Showcase::new(window, cx, Instant::now(), !menu, None);
                        if popup {
                            demo.proof = Some(crate::popup_proof::ProofScene::new(window, cx));
                        }
                        demo.preview = Some(size(px(scene_width as f32), px(scene_height as f32)));
                        demo
                    })
                },
            );
            cx.spawn(async move |cx| {
                let handle = task.await.expect("open hidden GPUI window");
                // Win32 defers the requested initial placement until a window is shown.
                // Resize the hidden surface explicitly and wait for its size notification.
                handle
                    .update(cx, |_, window, _| {
                        let factor = window.scale_factor();
                        window.resize(size(width / factor, height / factor));
                    })
                    .expect("resize hidden window");
                for _ in 0..100 {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(10))
                        .await;
                    if handle
                        .update(cx, |_, window, _| {
                            let viewport = window.viewport_size();
                            let scale = window.scale_factor();
                            viewport.width * scale >= px((max_width * 2) as f32)
                                && viewport.height * scale >= px((HEIGHT * 2) as f32)
                        })
                        .expect("check render target")
                    {
                        break;
                    }
                }
                if foundation {
                    for key in ["ctrl-5", "ctrl-d"] {
                        cx.update_window(handle.into(), |_, window, cx| {
                            window.draw(cx).clear(cx);
                            assert!(
                                window.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx)
                            );
                        })
                        .expect("exercise foundation shortcut");
                    }
                    handle
                        .update(cx, |this, _, _| {
                            assert!(this.page == Page::Foundation && this.dark);
                        })
                        .expect("check page and theme shortcuts");
                }
                let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(if options {
                    "../../artifacts/options"
                } else if branches {
                    "../../artifacts/branches"
                } else if split {
                    "../../artifacts/split"
                } else if menu {
                    "../../artifacts/menu"
                } else if foundation {
                    "../../artifacts/foundation"
                } else if popup {
                    "../../artifacts/popup"
                } else {
                    "../../artifacts/dpi"
                });
                std::fs::create_dir_all(&out).expect("create capture directory");
                for percent in [100, 125, 150, 200] {
                    // The laptop caps a hidden surface at the desktop width.
                    // Show a shorter sibling chain in a narrower 200% viewport.
                    let narrow_branch = branches && percent == 200;
                    let (scene_width, scene_height) =
                        if narrow_branch || (options && percent == 200) {
                            (WIDE_EDITOR, 600)
                        } else {
                            (scene_width, scene_height)
                        };
                    if popup {
                        let ribbon = handle
                            .update(cx, |this, w, cx| {
                                w.set_scale_factor(percent as f32 / 100.);
                                cx.notify();
                                this.proof.as_ref().unwrap().ribbons[0].clone()
                            })
                            .unwrap();
                        cx.update_window(handle.into(), |_, w, cx| {
                            w.draw(cx).clear(cx);
                            ribbon.update(cx, |r, cx| {
                                assert!(r.open_temporary_body("home".into(), w, cx))
                            });
                            w.draw(cx).clear(cx);
                            ribbon
                                .update(cx, |r, cx| assert!(r.open_group(&"tools".into(), w, cx)));
                            for key in ["f4", "enter"] {
                                w.draw(cx).clear(cx);
                                let keystroke = gpui::Keystroke::parse(key).unwrap();
                                w.dispatch_keystroke(keystroke.clone(), cx);
                                w.dispatch_event(
                                    gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }),
                                    cx,
                                );
                            }
                            w.draw(cx).clear(cx);
                            assert_eq!(ribbon.read(cx).popup_proof_focus(w), Some("run"));
                            let image = w.render_to_image().unwrap();
                            image::imageops::crop_imm(
                                &image,
                                0,
                                0,
                                WIDTH * percent / 100,
                                HEIGHT * percent / 100,
                            )
                            .to_image()
                            .save(out.join(format!("stack-{percent}.png")))
                            .unwrap();
                            ribbon.update(cx, |r, cx| assert!(r.close_temporary_body(w, cx)));
                            if percent == 125 {
                                w.draw(cx).clear(cx);
                                ribbon.update(cx, |r, cx| {
                                    assert!(r.open_temporary_body("home".into(), w, cx))
                                });
                                w.draw(cx).clear(cx);
                                ribbon.update(cx, |r, cx| {
                                    assert!(r.open_group(&"tools".into(), w, cx))
                                });
                                check_split_layers(w, cx, &out);
                                assert_eq!(ribbon.read(cx).popup_proof_focus(w), Some("run"));
                                ribbon.update(cx, |r, cx| assert!(r.close_temporary_body(w, cx)));
                            }
                        })
                        .expect("capture four overlapping surfaces");
                        println!("stack {percent}%");
                        continue;
                    }
                    let scenes: &[(Page, &str)] = if options {
                        &[
                            (Page::Foundation, "light-option-compact-ltr"),
                            (Page::Foundation, "dark-option-touch-rtl"),
                        ]
                    } else if branches {
                        &[
                            (Page::Foundation, "light-branch-compact-ltr"),
                            (Page::Foundation, "dark-branch-touch-rtl"),
                        ]
                    } else if split {
                        &[
                            (Page::Foundation, "light-split-compact-ltr"),
                            (Page::Foundation, "dark-split-compact-rtl"),
                            (Page::Foundation, "light-split-touch-ltr"),
                            (Page::Foundation, "dark-split-touch-rtl"),
                        ]
                    } else if menu {
                        &[
                            (Page::Foundation, "light-menu-compact-ltr"),
                            (Page::Foundation, "dark-menu-touch-rtl"),
                        ]
                    } else if foundation {
                        &[
                            (Page::Foundation, "light-compact-ltr"),
                            (Page::Foundation, "dark-touch-rtl"),
                            (Page::Foundation, "light-touch-ltr"),
                            (Page::Foundation, "dark-compact-rtl"),
                            (Page::Foundation, "arabic-rtl"),
                            (Page::Foundation, "hebrew-rtl"),
                            (Page::Foundation, "mixed-ltr"),
                            (Page::Foundation, "light-inline-full"),
                            (Page::Foundation, "light-inline-step"),
                            (Page::Foundation, "light-inline-ltr"),
                            (Page::Foundation, "dark-touch-inline-rtl"),
                            (Page::Foundation, "light-scroll-ltr"),
                            (Page::Foundation, "dark-touch-scroll-rtl"),
                            (Page::Foundation, "light-collapsed-ltr"),
                            (Page::Foundation, "dark-touch-collapsed-rtl"),
                            (Page::Foundation, "light-flyout-ltr"),
                            (Page::Foundation, "dark-touch-flyout-rtl"),
                            (Page::Foundation, "light-minimized-ltr"),
                            (Page::Foundation, "dark-touch-minimized-rtl"),
                            (Page::Foundation, "light-temporary-ltr"),
                            (Page::Foundation, "dark-touch-temporary-flyout-rtl"),
                        ]
                    } else {
                        &[
                            (Page::Motion, "motion"),
                            (Page::Type, "type"),
                            (Page::Window, "popup"),
                        ]
                    };
                    for &(page, name) in scenes {
                        let scene_width = match name {
                            "light-inline-full" | "light-inline-step" => WIDE_EDITOR,
                            _ => scene_width,
                        };
                        handle
                            .update(cx, |this, window, cx| {
                                this.preview =
                                    Some(size(px(scene_width as f32), px(scene_height as f32)));
                                this.page = page;
                                this.rtl = page == Page::Type;
                                this.dark = page == Page::Window || name.starts_with("dark-");
                                if foundation {
                                    let dark = this.dark;
                                    this.foundation_mut().capture(
                                        dark,
                                        name.contains("-touch-"),
                                        name,
                                        window,
                                        cx,
                                    );
                                }
                                this.popup = page == Page::Window;
                                window.set_scale_factor(percent as f32 / 100.);
                                cx.notify();
                            })
                            .expect("set scene");
                        let adaptive_scene = options
                            || branches
                            || menu
                            || split
                            || name.contains("-flyout-")
                            || name.contains("-collapsed-")
                            || name.contains("-temporary-")
                            || name.contains("-minimized-");
                        let mounted = adaptive_scene.then(|| {
                            handle
                                .update(cx, |this, _, _| this.foundation().ribbon())
                                .unwrap()
                        });
                        let image = cx
                            .update_window(handle.into(), |_, window, cx| {
                                window.draw(cx).clear(cx);
                                if let Some(ribbon) = mounted {
                                    if options {
                                        let id = ribbonkit_core::GroupId::from("group.options");
                                        let fit = ribbon.read(cx).inline_fit().unwrap();
                                        if fit.groups.contains(&(
                                            id.clone(),
                                            ribbonkit_core::GroupTier::Collapsed,
                                        )) {
                                            ribbon.update(cx, |r, cx| {
                                                assert!(r.open_group(&id, window, cx))
                                            });
                                            window.draw(cx).clear(cx);
                                            assert_eq!(ribbon.read(cx).open_group_id(), Some(&id));
                                        }
                                        return window.render_to_image();
                                    }
                                    if branches {
                                        let path: &[&str] = if narrow_branch {
                                            &["split.paste", "paste.picture"]
                                        } else {
                                            &["split.paste", "paste.special", "paste.format"]
                                        };
                                        ribbon.update(cx, |r, cx| {
                                            for &id in path {
                                                assert!(r.open_menu(&id.into(), window, cx));
                                            }
                                        });
                                        window.draw(cx).clear(cx);
                                        assert_eq!(ribbon.read(cx).menu_path().len(), path.len());
                                        return window.render_to_image();
                                    }
                                    if split {
                                        ribbon.update(cx, |r, cx| {
                                            use ribbonkit_core::Update;
                                            r.apply(
                                                [
                                                    Update::Checked("view.grid".into(), true),
                                                    Update::Checked("view.guides".into(), true),
                                                ],
                                                window,
                                                cx,
                                            )
                                            .unwrap();
                                        });
                                        window.draw(cx).clear(cx);
                                        use gpui::{InputEvent, MouseMoveEvent};
                                        if name.contains("-compact-") {
                                            // Hover the lower Gridlines half to expose its bottom edge.
                                            let x =
                                                if name.ends_with("-rtl") { 635. } else { 466. };
                                            window.dispatch_event(
                                                MouseMoveEvent {
                                                    position: point(px(x), px(240.)),
                                                    modifiers: Default::default(),
                                                    pressed_button: None,
                                                }
                                                .to_platform_input(),
                                                cx,
                                            );
                                            window.draw(cx).clear(cx);
                                            return window.render_to_image();
                                        }
                                        // Open Guides and hover the lower Paste half. Gridlines
                                        // keeps its checked primary and transparent companion.
                                        let id = "split.guides".into();
                                        ribbon.update(cx, |r, cx| {
                                            assert!(r.open_menu(&id, window, cx))
                                        });
                                        window.draw(cx).clear(cx);
                                        let x = if name.ends_with("-rtl") { 618. } else { 492. };
                                        window.dispatch_event(
                                            MouseMoveEvent {
                                                position: point(px(x), px(284.)),
                                                modifiers: Default::default(),
                                                pressed_button: None,
                                            }
                                            .to_platform_input(),
                                            cx,
                                        );
                                        window.draw(cx).clear(cx);
                                        assert_eq!(ribbon.read(cx).open_menu_id(), Some(&id));
                                        return window.render_to_image();
                                    }
                                    if menu {
                                        let long = name.contains("-touch-");
                                        let id = if long { "sections" } else { "select" }.into();
                                        ribbon.update(cx, |r, cx| {
                                            assert!(r.open_menu(&id, window, cx))
                                        });
                                        window.draw(cx).clear(cx);
                                        window.dispatch_keystroke(
                                            gpui::Keystroke::parse(if long {
                                                "end"
                                            } else {
                                                "home"
                                            })
                                            .unwrap(),
                                            cx,
                                        );
                                        window.draw(cx).clear(cx);
                                        assert_eq!(ribbon.read(cx).open_menu_id(), Some(&id));
                                        return window.render_to_image();
                                    }
                                    if name.contains("-minimized-") {
                                        assert!(ribbon.read(cx).is_minimized());
                                        assert!(ribbon.read(cx).inline_fit().is_none());
                                        return window.render_to_image();
                                    }
                                    if name.contains("-temporary-") {
                                        ribbon.update(cx, |r, cx| {
                                            assert!(r.open_temporary_body(
                                                "tab.home".into(),
                                                window,
                                                cx
                                            ))
                                        });
                                        window.draw(cx).clear(cx);
                                        assert!(ribbon.read(cx).is_temporary_body_open());
                                    }
                                    let fit = ribbon.read(cx).inline_fit().unwrap();
                                    println!("{name} {fit:?}");
                                    assert!(
                                        fit.groups.iter().any(
                                            |(_, t)| *t == ribbonkit_core::GroupTier::Collapsed
                                        )
                                    );
                                    if name.contains("-flyout-") {
                                        let id = if name.starts_with("light-") {
                                            "group.font"
                                        } else {
                                            "group.clipboard"
                                        };
                                        let id = ribbonkit_core::GroupId::from(id);
                                        assert!(
                                            ribbon
                                                .update(cx, |r, cx| r.open_group(&id, window, cx))
                                        );
                                        window.draw(cx).clear(cx);
                                        window.dispatch_keystroke(
                                            gpui::Keystroke::parse("home").unwrap(),
                                            cx,
                                        );
                                        window.draw(cx).clear(cx);
                                        assert_eq!(ribbon.read(cx).open_group_id(), Some(&id));
                                    }
                                }
                                if name.contains("-scroll-") {
                                    pan_rows(window, cx, 1.);
                                    window.draw(cx).clear(cx);
                                }
                                window.render_to_image()
                            })
                            .expect("draw scene")
                            .expect("read back scene");
                        let w = (scene_width * percent + 50) / 100;
                        let h = (scene_height * percent + 50) / 100;
                        assert!(
                            image.width() >= w && image.height() >= h,
                            "target {:?} too small for {w}x{h}",
                            image.dimensions()
                        );
                        let scene = image::imageops::crop_imm(&image, 0, 0, w, h).to_image();
                        // The sidebar and content backgrounds must reach the bottom
                        // at every scale. This catches a clipped or unscaled frame.
                        let sidebar = scene.get_pixel(5, h - 5);
                        let content = scene.get_pixel(w - 5, h - 5);
                        assert_eq!((sidebar[3], content[3]), (255, 255));
                        assert_ne!(sidebar, content, "missing layout at {percent}%");
                        scene
                            .save(out.join(format!("{name}-{percent}.png")))
                            .expect("write PNG");
                        if split && name.contains("-touch-") {
                            // Both halves must reach the shared edge, including near
                            // the outside corners where an inner radius would show.
                            let (x, companion, active) = if name.ends_with("-rtl") {
                                (618, 42, 51)
                            } else {
                                (492, 236, 230)
                            };
                            // The text rasterizer can shift the strip by a few pixels.
                            // Find the actual edges and compare every pixel at the join.
                            let at = |x, y| scene.get_pixel(x, y).0;
                            let gray = |v| [v, v, v, 255];
                            let columns = (x - 46) * percent / 100..(x + 46) * percent / 100;
                            let mut top = columns
                                .filter(|&col| at(col, 211 * percent / 100) == gray(companion));
                            let left = top.next().expect("Paste companion");
                            let right = top.next_back().expect("Paste width");
                            assert!(right - left >= 70 * percent / 100);
                            let seam = (254 * percent / 100..272 * percent / 100)
                                .find(|&y| at(left + 10, y) == gray(active))
                                .expect("Paste arrow hover");
                            for col in left..=right {
                                assert_eq!(
                                    at(col, seam - 1),
                                    gray(companion),
                                    "{name} {percent}% x={col}"
                                );
                                assert_eq!(
                                    at(col, seam),
                                    gray(active),
                                    "{name} {percent}% x={col}"
                                );
                            }
                        } else if menu {
                            // Probe the empty end of the heading and the inset above it.
                            // The RTL fixture is already scrolled to the final row.
                            let (x, y, fill, card) = if name.starts_with("dark-") {
                                (470, 247, 0x30, 0x20)
                            } else {
                                (375, 207, 0xf0, 0xff)
                            };
                            let at =
                                |y: u32| scene.get_pixel(x * percent / 100, y * percent / 100).0;
                            assert_eq!(at(y), [fill, fill, fill, 255], "heading {name} {percent}%");
                            assert_eq!(
                                at(y - 18),
                                [card, card, card, 255],
                                "inset {name} {percent}%"
                            );
                        } else if name.contains("-inline-") {
                            // Painter, Cut, Copy and Paste in the very same draw as the
                            // tier check. Catch a stale subtree even if the fit is right.
                            let icons = match name {
                                "light-inline-full" => {
                                    [(490, 208), (558, 208), (603, 208), (650, 208)]
                                }
                                "light-inline-step" => {
                                    [(486, 200), (486, 222), (486, 244), (597, 200)]
                                }
                                "light-inline-ltr" => {
                                    [(468, 198), (468, 222), (468, 246), (496, 198)]
                                }
                                "dark-touch-inline-rtl" => {
                                    [(478, 217), (478, 263), (478, 309), (430, 217)]
                                }
                                _ => unreachable!(),
                            };
                            verify_icons(&scene, percent, name, icons);
                            handle
                                .update(cx, |this, _, cx| {
                                    let ribbon = this.foundation().ribbon();
                                    let fit = ribbon.read(cx).inline_fit().expect("adaptive frame");
                                    println!("{fit:?}");
                                    assert_eq!(fit.groups.len(), 4);
                                    use ribbonkit_core::GroupTier;
                                    let expected = match name {
                                        "light-inline-full" => GroupTier::Full,
                                        "light-inline-step" => GroupTier::Intermediate,
                                        _ => GroupTier::Smallest,
                                    };
                                    assert_eq!(fit.groups[2].1, expected);
                                    assert_eq!(fit.groups[0].1, GroupTier::Full);
                                    assert_eq!(fit.groups[3].1, GroupTier::Full);
                                    assert!(
                                        fit.groups.iter().all(|(_, tier)| *tier
                                            != ribbonkit_core::GroupTier::Collapsed)
                                    );
                                })
                                .expect("inspect first adaptive frame");
                        } else if name.contains("-scroll-") {
                            let centers = if name.starts_with("dark-") {
                                [(392, 166), (564, 166), (402, 273), (552, 273)]
                            } else {
                                [(379, 160), (573, 160), (391, 232), (563, 232)]
                            };
                            verify_icons(&scene, percent, name, centers);
                            handle
                                .update(cx, |this, _, cx| {
                                    let ribbon = this.foundation().ribbon();
                                    let fit = ribbon.read(cx).inline_fit().unwrap();
                                    assert_eq!((fit.strip_offset, fit.body_offset), (72., 96.));
                                    assert!(fit.extent > fit.viewport + fit.body_offset);
                                })
                                .expect("independent interior positions");
                            cx.update_window(handle.into(), |_, w, cx| pan_rows(w, cx, -1.))
                                .expect("restore both offsets before the next scene");
                        } else if name.contains("-flyout-") {
                            handle
                                .update(cx, |this, w, cx| {
                                    this.foundation()
                                        .ribbon()
                                        .update(cx, |r, cx| assert!(r.close_group(w, cx)));
                                })
                                .expect("close capture flyout");
                        } else if options {
                            handle
                                .update(cx, |this, _, cx| {
                                    let ribbon = this.foundation().ribbon();
                                    let view = ribbon.read(cx);
                                    assert!(view.layout_error().is_none());
                                    assert_eq!(
                                        view.session().check_state(&"mixed".into()),
                                        Some(ribbonkit_core::CheckState::Mixed)
                                    );
                                    assert_eq!(view.inline_fit().unwrap().groups.len(), 3);
                                })
                                .expect("inspect option bindings");
                        } else if foundation && !adaptive_scene {
                            verify_foundation(&scene, percent, name);
                        }
                        println!("{name} {percent}% {w}x{h}");
                    }
                }
                if foundation && !menu && !split && !branches && !options {
                    let ribbon = handle
                        .update(cx, |this, window, cx| {
                            this.dark = false;
                            this.foundation_mut().capture(
                                false,
                                false,
                                "light-collapsed-motion",
                                window,
                                cx,
                            );
                            window.set_scale_factor(1.25);
                            cx.notify();
                            this.foundation().ribbon()
                        })
                        .expect("set transition fixture");
                    cx.update_window(handle.into(), |_, w, cx| {
                        check_motion(&ribbon, w, cx, &out, scene_width, scene_height);
                    })
                    .expect("capture interrupted motion");
                    handle
                        .update(cx, |this, window, cx| {
                            this.dark = false;
                            this.foundation_mut().capture_narrow(window, cx);
                            window.set_scale_factor(1.25);
                            cx.notify();
                        })
                        .expect("set narrow checked scene");
                    cx.update_window(handle.into(), |_, window, cx| {
                        check_pointer_layers(window, cx, &out, scene_width, scene_height);
                    })
                    .expect("exercise pointer layers");
                }
                handle
                    .update(cx, |_, window, _| window.remove_window())
                    .expect("close capture window");
            })
            .detach();
        });
}

// Fixed coordinates in the diagnostic's 800 x 560 logical scene. Exercise
// real pointer states, including a checked primary beside a hovered arrow.
fn check_split_layers(w: &mut gpui::Window, cx: &mut App, out: &Path) {
    use gpui::{InputEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    let modifiers = Default::default();
    let button = MouseButton::Left;
    w.draw(cx).clear(cx);
    for (part, x, y) in [
        ("primary", 89., 340.),
        ("arrow", 142., 340.),
        ("more", 226., 352.),
        ("command", 395., 356.),
    ] {
        let position = point(px(x), px(y));
        let hover = MouseMoveEvent {
            position,
            modifiers,
            pressed_button: None,
        };
        let down = MouseDownEvent {
            position,
            modifiers,
            button,
            click_count: 1,
            first_mouse: false,
        };
        for (state, event) in [
            ("hover", hover.to_platform_input()),
            ("pressed", down.to_platform_input()),
        ] {
            w.dispatch_event(event, cx);
            w.draw(cx).clear(cx);
            let image = w.render_to_image().unwrap();
            image::imageops::crop_imm(&image, 40, 380, 580, 165)
                .to_image()
                .save(out.join(format!("{part}-{state}-125.png")))
                .unwrap();
        }
        w.dispatch_event(
            MouseUpEvent {
                position,
                modifiers,
                button,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        w.draw(cx).clear(cx);
    }
}

fn check_motion(
    ribbon: &gpui::Entity<ribbonkit_gpui::Ribbon>,
    w: &mut gpui::Window,
    cx: &mut App,
    out: &Path,
    width: u32,
    height: u32,
) {
    let start = Instant::now();
    let scaled = |n| (n * 125u32 + 50) / 100;
    let frame = |name: &str, ms, w: &mut gpui::Window, cx: &mut App| {
        ribbon.update(cx, |r, cx| {
            r.set_capture_time(Some(start + std::time::Duration::from_millis(ms)), cx)
        });
        w.draw(cx).clear(cx);
        let image = w.render_to_image().expect("read motion frame");
        let image =
            image::imageops::crop_imm(&image, 0, 0, scaled(width), scaled(height)).to_image();
        image
            .save(out.join(format!("motion-{name}-125.png")))
            .expect("save motion frame");
        // Measure the solid blue core of the underline, independent of text.
        let blue = |x: &u32| {
            let [r, g, b, _] = image.get_pixel(*x, scaled(173)).0;
            b.saturating_sub(r) > 80 && g < 150
        };
        let mut xs = (scaled(210)..scaled(745)).filter(blue);
        let a = xs.next().expect("marker start");
        let b = xs.next_back().expect("marker end");
        println!("motion-{name} 125% underline={a}..{b}");
        [a as f32, b as f32]
    };
    w.draw(cx).clear(cx);
    ribbon.update(cx, |r, cx| {
        r.set_reduce_motion(false, cx);
        r.set_capture_time(Some(start), cx);
        assert!(r.select_tab("tab.layout".into(), w, cx).unwrap());
    });
    let home = frame("start", 0, w, cx);
    let mid = frame("mid", 90, w, cx);
    let layout = frame("end", 180, w, cx);
    assert!(layout[0] > home[1]);
    for i in 0..2 {
        assert!((mid[i] - (home[i] * 0.125 + layout[i] * 0.875)).abs() <= 1.);
    }
    ribbon.update(cx, |r, cx| {
        r.select_tab("tab.insert".into(), w, cx).unwrap()
    });
    let before = frame("interrupt", 220, w, cx);
    ribbon.update(cx, |r, cx| r.select_tab("tab.home".into(), w, cx).unwrap());
    assert_eq!(frame("retarget", 220, w, cx), before);
    let settled = frame("settled", 400, w, cx);
    for i in 0..2 {
        assert!((settled[i] - home[i]).abs() <= 1.);
    }
    ribbon.update(cx, |r, cx| {
        r.set_minimized(true, w, cx);
        assert!(r.open_temporary_body("tab.home".into(), w, cx));
    });
    frame("opening", 420, w, cx);
    frame("open", 580, w, cx);
    ribbon.update(cx, |r, cx| assert!(r.close_temporary_body(w, cx)));
    frame("closing", 630, w, cx);
    ribbon.update(cx, |r, cx| {
        assert!(r.open_temporary_body("tab.home".into(), w, cx))
    });
    frame("reopen", 630, w, cx);
    frame("restored", 810, w, cx);
    ribbon.update(cx, |r, cx| {
        r.set_minimized(false, w, cx);
        r.set_capture_time(None, cx);
    });
}

// Dispatch only to the hidden GPUI window. The stationary Small copy keeps
// the checked fill while the pointer moves across the Large copy and away.
fn check_pointer_layers(
    window: &mut gpui::Window,
    cx: &mut App,
    out: &Path,
    width: u32,
    height: u32,
) {
    use gpui::{InputEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    let position = point(px(415.), px(209.));
    let outside = point(px(340.), px(209.));
    let button = MouseButton::Left;
    let modifiers = Default::default();
    let hover = MouseMoveEvent {
        position,
        modifiers,
        pressed_button: None,
    };
    let down = MouseDownEvent {
        position,
        modifiers,
        button,
        click_count: 1,
        first_mouse: false,
    };
    let leave = MouseMoveEvent {
        position: outside,
        modifiers,
        pressed_button: Some(button),
    };
    let up = MouseUpEvent {
        position: outside,
        modifiers,
        button,
        click_count: 1,
    };
    let check = [0xd9, 0xe1, 0xed, 255];
    window.draw(cx).clear(cx);
    for (name, event, expected) in [
        ("hover", hover.to_platform_input(), [230, 230, 230, 255]),
        ("pressed", down.to_platform_input(), [218, 218, 218, 255]),
        ("drag-out", leave.to_platform_input(), check),
        ("released", up.to_platform_input(), check),
    ] {
        window.dispatch_event(event, cx);
        window.draw(cx).clear(cx);
        let image = window.render_to_image().expect("read narrow ribbon");
        let scaled = |v: u32| (v * 125 + 50) / 100;
        let scene =
            image::imageops::crop_imm(&image, 0, 0, scaled(width), scaled(height)).to_image();
        scene
            .save(out.join(format!("narrow-{name}-125.png")))
            .expect("write narrow ribbon");
        assert_eq!(
            scene.get_pixel(scaled(405), scaled(211)).0,
            expected,
            "{name} Large"
        );
        assert_eq!(
            scene.get_pixel(scaled(471), scaled(220)).0,
            check,
            "{name} Small"
        );
        println!("narrow-{name} 125%");
    }
}

// Check representative interiors and the presence of tinted SVGs. Avoid
// exact glyph comparisons across different Windows rasterizers and scales.
fn verify_foundation(scene: &image::RgbaImage, scale: u32, name: &str) {
    let at = |x: u32, y: u32| scene.get_pixel(x * scale / 100, y * scale / 100).0;
    let dark = name.starts_with("dark-");
    let touch = name.contains("-touch-");
    let (x, y) = (if dark { 712 } else { 239 }, if touch { 186 } else { 174 });
    let marker = match (dark, touch) {
        (true, true) => [0x75, 0xb6, 0xe8, 255],
        (true, false) => [0, 121, 107, 255],
        _ => [0x2b, 0x57, 0x9a, 255],
    };
    let body = if dark {
        [0x20, 0x20, 0x20, 255]
    } else {
        [255; 4]
    };
    // Sample the inset between the fixed card border and the scrollable row.
    assert_eq!(at(220, 236), body);
    if matches!(name, "arabic-rtl" | "hebrew-rtl" | "mixed-ltr") {
        // Sample shaped label regions independently of the fallback glyphs.
        let regions = match name {
            "mixed-ltr" => [
                (224, 320, 160),
                (247, 275, 244),
                (430, 505, 249),
                (632, 699, 200),
            ],
            "hebrew-rtl" => [
                (706, 732, 160),
                (670, 710, 244),
                (466, 540, 244),
                (328, 367, 200),
            ],
            _ => [
                (650, 729, 160),
                (671, 710, 244),
                (478, 541, 244),
                (345, 382, 200),
            ],
        };
        for (start, end, y) in regions {
            let ink = (start..end).any(|x| (y - 6..=y + 6).any(|y| at(x, y)[1] < 145));
            assert!(ink, "missing text in {name} at {scale}% near {start},{y}");
        }
        // The short Hebrew header puts the rounded edge near x=713.
        let marker_x = if name == "mixed-ltr" { 245 } else { 723 };
        assert!(
            (170..=177).any(|y| at(marker_x, y) == marker),
            "tab marker in {name} at {scale}%"
        );
        return;
    }
    if !dark {
        // The shadow crosses the strip seam and fades below the card.
        // Sample away from the selected marker and the ribbon frame.
        let (top, bottom) = if touch { (189, 357) } else { (177, 287) };
        let above = at(550, top - 4)[1];
        let below = at(550, bottom)[1];
        assert!(
            below < above && above < at(550, top - 12)[1],
            "card shadow in {name} at {scale}%"
        );
        assert!(
            below < at(550, bottom + 4)[1],
            "shadow falloff in {name} at {scale}%"
        );
    }
    // Compare visible ink instead of the centers of the layout rectangles.
    let (caption_x, launcher_x, band_y) = match (dark, touch) {
        (false, false) => (263, 288, 272),
        (false, true) => (288, 325, 342),
        (true, false) => (692, 667, 272),
        (true, true) => (669, 634, 342),
    };
    let ink_center_twice = |x: u32, half_width: u32| {
        let mut rows = ((band_y - 7) * scale / 100..=(band_y + 7) * scale / 100).filter(|&y| {
            ((x - half_width) * scale / 100..=(x + half_width) * scale / 100).any(|x| {
                let green = scene.get_pixel(x, y)[1];
                if dark { green > 85 } else { green < 190 }
            })
        });
        rows.next().expect("missing caption or launcher")
            + rows.next_back().expect("incomplete caption or launcher")
    };
    assert!(
        ink_center_twice(caption_x, 11).abs_diff(ink_center_twice(launcher_x, 5)) <= 2,
        "launcher more than one device pixel off center in {name} at {scale}%"
    );
    let icons = match (dark, touch) {
        (true, true) => [(669, 246), (575, 263), (535, 263), (422, 246)],
        (false, false) => [(263, 208), (325, 222), (352, 222), (456, 208)],
        (false, true) => [(288, 246), (384, 263), (424, 263), (532, 246)],
        (true, false) => [(603, 222), (495, 208), (443, 200), (443, 222)],
    };
    assert!(
        (y - 4..=y + 4).any(|y| at(x, y) == marker),
        "ribbon marker in {name} at {scale}%"
    );
    verify_icons(scene, scale, name, icons);
    if dark && touch {
        for x in [561, 646] {
            assert_eq!(at(x, 250), [0x23, 0x3f, 0x59, 255], "checked at {scale}%");
        }
    } else if dark {
        // The disabled checked wash is composited over the body at 40%.
        let [r, g, b, _] = at(677, 219);
        assert!(
            g > b && b > r && g < 55,
            "disabled teal check at {scale}% ({r},{g},{b})"
        );
    } else if touch {
        // Scan device pixels so a one-pixel contour between logical samples counts.
        let ring = (252 * scale / 100..=256 * scale / 100).any(|x| {
            let [r, _, b, _] = scene.get_pixel(x, 272 * scale / 100).0;
            b.saturating_sub(r) > 50
        });
        assert!(ring, "keyboard contour at {scale}%");
    }
}

fn pan_rows(window: &mut gpui::Window, cx: &mut App, direction: f32) {
    use gpui::{InputEvent, ScrollDelta, ScrollEvent};
    for (y, distance) in [(160., 72.), (212., 96.)] {
        window.dispatch_event(
            ScrollEvent {
                position: point(px(477.), px(y)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-direction * distance))),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    }
}

fn verify_icons(scene: &image::RgbaImage, scale: u32, name: &str, icons: [(u32, u32); 4]) {
    let dark = name.starts_with("dark-");
    for (x, y) in icons {
        let ink = ((x - 7) * scale / 100..=(x + 7) * scale / 100).any(|x| {
            ((y - 7) * scale / 100..=(y + 7) * scale / 100).any(|y| {
                let red = scene.get_pixel(x, y)[0];
                if dark { red > 160 } else { red < 120 }
            })
        });
        assert!(ink, "missing icon in {name} near {x},{y} at {scale}%");
    }
}
