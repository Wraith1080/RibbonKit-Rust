//! A fixed strip or row. The parent div supplies the same overflow mask for
//! prepaint and paint. Move the real GPUI subtree once, before hit testing.
use crate::Ribbon;
use gpui::{
    AnyElement, App, Bounds, Context, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Window, accesskit, div, point, prelude::*, px,
};
use ribbonkit_core::{TabId, Target};
use ribbonkit_themes::{Direction, Rect};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Default)]
pub(super) struct Scroll(Rc<RefCell<State>>);

// Selection and focus are independent. A host selection can change under
// a stationary focused header. Don't scroll back to it on the next frame.
#[derive(Default)]
pub(super) struct HeaderAnchor {
    focus: Option<TabId>,
    selected: Option<TabId>,
    follow_focus: bool,
}

impl HeaderAnchor {
    pub fn update(
        &mut self,
        focus: Option<&Target>,
        selected: Option<&TabId>,
        strip: &Scroll,
    ) -> Option<&TabId> {
        let focus = match focus {
            Some(Target::Tab(id)) => Some(id),
            _ => None,
        };
        let changed = self.selected.as_ref() != selected;
        if changed {
            self.selected = selected.cloned();
            self.follow_focus = false;
        }
        if self.focus.as_ref() != focus {
            self.focus = focus.cloned();
            self.follow_focus = focus.is_some();
            // Entering the selected header must also reveal it after a manual pan.
            if self.follow_focus {
                strip.0.borrow_mut().reveal = None;
            }
        }
        if self.follow_focus {
            self.focus.as_ref()
        } else {
            self.selected.as_ref()
        }
    }
}

#[derive(Default)]
struct State {
    bounds: Bounds<Pixels>,
    offset: f32,
    width: f32,
    extent: f32,
    limit: f32,
    reveal: Option<(Target, Rect)>,
    clip: accesskit::Rect,
    arrangements: u64,
}

impl State {
    fn arrange(&mut self, width: f32, extent: f32, reveal: Option<(Target, Rect)>) {
        self.extent = extent;
        self.limit = (extent - width).max(0.);
        // Don't undo an intentional wheel scroll on the next hover or redraw.
        if (self.width != width || self.reveal != reveal)
            && let Some((_, rect)) = &reveal
        {
            self.offset = if rect.width >= width {
                rect.start
            } else {
                self.offset
                    .clamp(rect.start + (rect.width - width), rect.start)
            };
        }
        self.offset = self.offset.clamp(0., self.limit);
        self.reveal = reveal;
        self.width = width;
    }

    fn scroll(&mut self, delta: f32) -> bool {
        let next = (self.offset + delta).clamp(0., self.limit);
        if next == self.offset || self.width <= 0. || !next.is_finite() {
            return false;
        }
        self.offset = next;
        true
    }
}

impl Scroll {
    pub fn width(&self) -> f32 {
        self.0.borrow().width
    }

    pub fn extent(&self) -> f32 {
        self.0.borrow().extent
    }

    pub fn offset(&self) -> f32 {
        self.0.borrow().offset
    }

    pub fn request_reveal(&self) {
        self.0.borrow_mut().reveal = None;
    }

    pub fn reset(&self) {
        let mut state = self.0.borrow_mut();
        state.offset = 0.;
        state.reveal = None;
    }

    pub fn clip(&self, node: &mut accesskit::Node) {
        if let Some(bounds) = node.bounds() {
            let visible = bounds.intersect(self.0.borrow().clip);
            if visible.is_empty() {
                node.clear_bounds();
            } else {
                node.set_bounds(visible);
            }
        }
    }

    pub fn clipped(&self) -> bool {
        self.0.borrow().limit > 0.
    }

    pub fn arrangements(&self) -> u64 {
        self.0.borrow().arrangements
    }

    pub fn viewport(
        &self,
        content: Div,
        frame: Rect,
        parent: Rect,
        reveal: Option<(Target, Rect)>,
        ribbon: &Ribbon,
        cx: &Context<Ribbon>,
    ) -> Div {
        let rtl = ribbon.options.direction == Direction::Rtl;
        let start = frame.start - parent.start;
        let end = (parent.width - start - frame.width).max(0.);
        let scroll = self.clone();
        let strip = Rc::ptr_eq(&self.0, &ribbon.strip.0);
        div()
            .absolute()
            .left(px(if rtl { end } else { start }))
            .right(px(if rtl { start } else { end }))
            .top(px(frame.top - parent.top))
            .h(px(frame.height))
            .overflow_hidden()
            .on_scroll(
                cx.listener(move |r, event: &gpui::ScrollEvent, window, cx| {
                    if r.suspended || event.modifiers.control || event.modifiers.platform {
                        return;
                    }
                    let delta = event.delta.pixel_delta(window.line_height());
                    // A horizontal gesture is physical. A wheel advances in reading order.
                    let distance = if delta.x == px(0.) {
                        -delta.y
                    } else if rtl {
                        delta.x
                    } else {
                        -delta.x
                    };
                    if scroll.0.borrow_mut().scroll(distance.into()) {
                        r.press = None;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(Viewport {
                pointer_watch: strip.then(|| cx.weak_entity()),
                armed: ribbon
                    .press
                    .as_ref()
                    .filter(|p| matches!(p.target, Target::Tab(_)) == strip)
                    .map(Rc::downgrade),
                child: content.relative().size_full().into_any_element(),
                scroll: self.clone(),
                extent: frame.width,
                rtl,
                reveal: reveal.map(|(key, mut rect)| {
                    rect.start -= frame.start;
                    (key, rect)
                }),
                count: ribbon.options.diagnostics,
            })
    }
}

struct Viewport {
    armed: Option<std::rc::Weak<crate::input::Armed>>,
    pointer_watch: Option<gpui::WeakEntity<Ribbon>>,
    child: AnyElement,
    scroll: Scroll,
    extent: f32,
    rtl: bool,
    reveal: Option<(Target, Rect)>,
    count: bool,
}

impl Element for Viewport {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = {
            let mut state = self.scroll.0.borrow_mut();
            // Wheel movement already cancels the press. Focus reveal of a
            // partially visible target can pan within the same viewport.
            let previous = (state.bounds, state.clip);
            state.bounds = bounds;
            state.arrange(bounds.size.width.into(), self.extent, self.reveal.clone());
            if self.count {
                state.arrangements += 1;
            }
            // GPUI constructs node bounds in device pixels before calling the
            // leaf's prepaint. Publish the parent mask before descending.
            let clip = window.content_mask().bounds;
            let device = |p: Pixels| f32::from(p) as f64 * window.scale_factor() as f64;
            state.clip = accesskit::Rect {
                x0: device(clip.left()),
                x1: device(clip.right()),
                y0: device(clip.top()),
                y1: device(clip.bottom()),
            };
            if previous != (bounds, state.clip)
                && let Some(press) = self.armed.take()
            {
                crate::input::Armed::cancel_after_dispatch(press, cx);
            }
            if self.rtl {
                state.offset
            } else {
                -state.offset
            }
        };
        window.with_element_offset(point(px(offset), px(0.)), |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(ribbon) = self.pointer_watch.take() {
            crate::input::watch_pointer(ribbon, window);
        }
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RibbonOptions;
    use gpui::{ScrollDelta, ScrollEvent, TestAppContext, size};
    use ribbonkit_core::{Command, CommandKind, Group, Placement, RibbonDraft, RibbonSession, Tab};
    use std::cell::Cell;

    #[test]
    fn narrow_hosts_scroll_and_hit_only_visible_content_in_both_directions() {
        for direction in [Direction::Ltr, Direction::Rtl] {
            let mut app = TestAppContext::single();
            let clicks = Rc::new(Cell::new(0));
            let sink = clicks.clone();
            let (ribbon, cx) = app.add_window_view(|w, cx| {
                let mut tabs: Vec<_> = (0..8)
                    .map(|i| Tab::new(format!("tab{i}"), "Header"))
                    .collect();
                let mut group = Group::new("group", "Commands");
                group.items = (0..8)
                    .map(|i| Placement::new(format!("item{i}"), "edit"))
                    .collect();
                tabs[0].groups.push(group);
                let definition = RibbonDraft {
                    tabs,
                    commands: vec![Command::new("edit", "Edit", CommandKind::Action)],
                }
                .build()
                .unwrap();
                Ribbon::new(
                    RibbonSession::new(definition),
                    RibbonOptions::try_new("test", "Commands")
                        .unwrap()
                        .direction(direction),
                    w,
                    cx,
                    move |_, _, _| sink.set(sink.get() + 1),
                )
            });
            cx.simulate_resize(size(px(110.), px(220.)));
            cx.run_until_parked();
            let (strip, body, y, scale) = cx.update(|w, app| {
                w.draw(app).clear(app);
                let r = ribbon.read(app);
                let rect = r.view.layout.groups[0].items[0].target;
                (
                    r.strip.clone(),
                    r.body.clone(),
                    px(rect.top + rect.height / 2.),
                    w.scale_factor(),
                )
            });
            assert!(strip.0.borrow().limit > 0. && body.0.borrow().limit > 0.);
            let rtl = direction == Direction::Rtl;
            let scroll = |y, x| ScrollEvent {
                position: point(px(55.), y),
                delta: ScrollDelta::Pixels(point(px(if rtl { x } else { -x }), px(0.))),
                ..Default::default()
            };
            cx.simulate_event(scroll(y, 20.));
            assert_eq!(body.0.borrow().offset, 20.);
            assert_eq!(strip.0.borrow().offset, 0.);
            cx.simulate_event(scroll(px(16.), 15.));
            assert_eq!(strip.0.borrow().offset, 15.);
            assert_eq!(body.0.borrow().offset, 20.);
            cx.update(|w, app| {
                ribbon.update(app, |r, cx| assert!(r.focus_entry(w, cx)));
            });
            cx.run_until_parked();
            assert_eq!(strip.0.borrow().offset, 0.);
            let mask = body.0.borrow().clip;
            let near = |x| {
                point(
                    px(if rtl {
                        mask.x1 as f32 / scale - x
                    } else {
                        mask.x0 as f32 / scale + x
                    }),
                    y,
                )
            };
            cx.simulate_click(near(-3.), Default::default());
            assert_eq!(clicks.get(), 0, "{mask:?} {scale} {rtl}");
            cx.simulate_click(near(3.), Default::default());
            assert_eq!(clicks.get(), 1);
            cx.update(|w, app| {
                let handle = ribbon.read(app).handles[&Target::Placement("item7".into())].clone();
                w.focus(&handle, app);
            });
            cx.run_until_parked();
            assert!(body.0.borrow().offset > 20.);
            cx.update(|w, app| {
                ribbon.update(app, |r, cx| assert!(r.focus_entry(w, cx)));
            });
            cx.run_until_parked();
            cx.update(|w, app| {
                ribbon.update(app, |r, cx| {
                    r.select_tab("tab7".into(), w, cx).unwrap();
                })
            });
            cx.run_until_parked();
            assert_eq!(body.0.borrow().offset, 0.);
            assert_eq!(strip.0.borrow().offset, strip.0.borrow().limit);
            cx.simulate_resize(size(px(1000.), px(220.)));
            cx.run_until_parked();
            assert_eq!(strip.0.borrow().offset, 0.);
        }
    }

    #[test]
    fn reveal_is_minimal_and_only_repeats_for_changed_geometry_or_focus() {
        let mut state = State::default();
        let target = |x, width| Some((Target::Tab("home".into()), Rect::new(x, 0., width, 32.)));
        state.arrange(100., 300., target(115.25, 40.));
        assert_eq!(state.offset, 55.25);
        assert!(state.scroll(37.));
        state.arrange(100., 300., target(115.25, 40.));
        assert_eq!(state.offset, 92.25);
        state.arrange(35., 300., target(115.25, 40.));
        assert_eq!(state.offset, 115.25);
        state.arrange(0., 300., target(280., 20.));
        assert!(!state.scroll(-100.));
        state.arrange(70., 300., target(280., 20.));
        assert_eq!(state.offset, 230.);
        assert!(!state.scroll(100.));
        state.arrange(500., 300., None);
        assert_eq!(state.offset, 0.);
    }
}
