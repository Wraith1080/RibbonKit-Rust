//! Render a fixed logical scene into a hidden native window. No desktop capture.
use crate::{Page, Showcase};
use gpui::{App, Bounds, QuitMode, WindowBounds, WindowOptions, point, prelude::*, px, size};
use std::{path::Path, time::Instant};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 560;

pub fn run(foundation: bool, m2: bool) {
    // This invisible render target has no interactive UI. Avoid publishing a short-lived
    // HWND to UIA while its scale changes. The live app and probes keep AccessKit enabled.
    let app = gpui::Application::new_inaccessible(gpui_platform::current_platform(false));
    let app = if m2 {
        app.with_assets(crate::foundation::Assets)
    } else {
        app
    };
    app.with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            crate::bind_keys(cx);
            let (scene_width, scene_height) = if foundation {
                (765, 540)
            } else {
                (WIDTH, HEIGHT)
            };
            // set_scale_factor changes layout and painting but doesn't resize the swap chain.
            // Allocate enough physical pixels for the largest sample, then crop the padding.
            let width = px((WIDTH * 2 + 8) as f32);
            let height = px((HEIGHT * 2 + 8) as f32);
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
                        let mut demo = Showcase::new(window, cx, Instant::now(), true, None);
                        if m2 {
                            demo.mount_preview(window, cx);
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
                            viewport.width * scale >= px((WIDTH * 2) as f32)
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
                        .update(cx, |this, window, cx| {
                            assert!(this.page == Page::Foundation && this.dark);
                            if !m2 {
                                this.check_foundation_focus(window, cx);
                            }
                        })
                        .expect("check focus recovery");
                }
                let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(if m2 {
                    "../../artifacts/m2-preview"
                } else if foundation {
                    "../../artifacts/foundation"
                } else {
                    "../../artifacts/dpi"
                });
                std::fs::create_dir_all(&out).expect("create capture directory");
                for percent in [100, 125, 150, 200] {
                    let scenes: &[(Page, &str)] = if foundation {
                        &[
                            (Page::Foundation, "light-compact-ltr"),
                            (Page::Foundation, "dark-touch-rtl"),
                        ]
                    } else {
                        &[
                            (Page::Motion, "motion"),
                            (Page::Type, "type"),
                            (Page::Window, "popup"),
                        ]
                    };
                    for &(page, name) in scenes {
                        handle
                            .update(cx, |this, window, cx| {
                                this.page = page;
                                this.rtl = page == Page::Type;
                                this.dark = page == Page::Window || name == "dark-touch-rtl";
                                if m2 {
                                    this.foundation.capture_preview(this.dark, window, cx);
                                } else if foundation {
                                    this.foundation.capture(this.dark);
                                }
                                this.popup = page == Page::Window;
                                window.set_scale_factor(percent as f32 / 100.);
                                cx.notify();
                            })
                            .expect("set scene");
                        let image = cx
                            .update_window(handle.into(), |_, window, cx| {
                                window.draw(cx).clear(cx);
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
                        if m2 {
                            verify_preview(&scene, percent, name == "dark-touch-rtl");
                        } else if foundation {
                            verify_foundation(&scene, percent, name == "dark-touch-rtl");
                        }
                        scene
                            .save(out.join(format!("{name}-{percent}.png")))
                            .expect("write PNG");
                        println!("{name} {percent}% {w}x{h}");
                    }
                }
                handle
                    .update(cx, |_, window, _| window.remove_window())
                    .expect("close capture window");
            })
            .detach();
        });
}

// Check representative interiors and the presence of tinted SVGs. Avoid
// exact glyph comparisons across different Windows rasterizers and scales.
fn verify_preview(scene: &image::RgbaImage, scale: u32, dark: bool) {
    let at = |x: u32, y: u32| scene.get_pixel(x * scale / 100, y * scale / 100).0;
    let (x, y, marker, body, icons) = if dark {
        (
            712,
            186,
            [0x75, 0xb6, 0xe8, 255],
            [0x20, 0x20, 0x20, 255],
            [(671, 246), (579, 263), (539, 263)],
        )
    } else {
        (
            239,
            174,
            [0x2b, 0x57, 0x9a, 255],
            [255; 4],
            [(257, 208), (314, 222), (341, 222)],
        )
    };
    assert_eq!(at(430, 236), body);
    assert!(
        (y - 4..=y + 4).any(|y| at(x, y) == marker),
        "preview marker at {scale}%"
    );
    for (x, y) in icons {
        let ink = (x - 7..=x + 7).any(|x| {
            (y - 7..=y + 7).any(|y| {
                let red = at(x, y)[0];
                if dark { red > 160 } else { red < 120 }
            })
        });
        assert!(ink, "missing icon near {x},{y} at {scale}%");
    }
    if dark {
        for x in [569, 650] {
            assert_eq!(at(x, 250), [0x23, 0x3f, 0x59, 255], "checked at {scale}%");
        }
    }
}

// Sample solid interiors at the minimum logical size. Keep glyph rasterization
// out of the assertions and allow a few pixels of vertical font variation.
fn verify_foundation(scene: &image::RgbaImage, scale: u32, dark_rtl: bool) {
    let at = |x: u32, y: u32| scene.get_pixel(x * scale / 100, y * scale / 100).0;
    let (marker_x, marker_y, marker, body, footer_y) = if dark_rtl {
        (
            706,
            187,
            [0x75, 0xb6, 0xe8, 255],
            [0x20, 0x20, 0x20, 255],
            502,
        )
    } else {
        (246, 177, [0x2b, 0x57, 0x9a, 255], [255; 4], 460)
    };
    assert_eq!(at(231, 215), body, "body at {scale}%");
    assert!(
        (marker_y - 4..=marker_y + 4).any(|y| at(marker_x, y) == marker),
        "selected tab at {scale}%"
    );
    assert!(
        (footer_y - 4..=footer_y + 4).any(|y| at(215, y) == marker),
        "footer at {scale}%"
    );
    if dark_rtl {
        // The large checked Bold has moved right of the smaller favorite.
        for (x, y) in [(580, 225), (370, 261)] {
            assert_eq!(
                at(x, y),
                [0x23, 0x3f, 0x59, 255],
                "checked fill at {scale}%"
            );
        }
    }
}
