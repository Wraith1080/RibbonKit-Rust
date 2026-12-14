//! Render a fixed logical scene into a hidden native window. No desktop capture.
use crate::{Page, Showcase};
use gpui::{App, Bounds, QuitMode, WindowBounds, WindowOptions, point, prelude::*, px, size};
use std::{path::Path, time::Instant};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 560;

pub fn run() {
    // This invisible render target has no interactive UI. Avoid publishing a short-lived
    // HWND to UIA while its scale changes. The live app and probes keep AccessKit enabled.
    gpui::Application::new_inaccessible(gpui_platform::current_platform(false))
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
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
                |window, cx| {
                    cx.new(|cx| {
                        let mut demo = Showcase::new(window, cx, Instant::now(), true, None);
                        demo.preview = Some(size(px(WIDTH as f32), px(HEIGHT as f32)));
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
                let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/dpi");
                std::fs::create_dir_all(&out).expect("create capture directory");
                for percent in [100, 125, 150, 200] {
                    for (page, name) in [
                        (Page::Motion, "motion"),
                        (Page::Type, "type"),
                        (Page::Window, "popup"),
                    ] {
                        handle
                            .update(cx, |this, window, cx| {
                                this.page = page;
                                this.rtl = page == Page::Type;
                                this.dark = page == Page::Window;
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
                        let w = WIDTH * percent / 100;
                        let h = HEIGHT * percent / 100;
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
