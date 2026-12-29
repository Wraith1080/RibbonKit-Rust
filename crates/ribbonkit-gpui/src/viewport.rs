//! Arrange each row against its bare width. Mask moving controls separately
//! from the stationary, independently actionable scroll buttons.
mod buttons;
mod geometry;
mod motion;
use crate::Ribbon;
use geometry::Axis;
use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, WeakEntity, Window, accesskit, div, point, prelude::*,
    px,
};
pub(crate) use motion::Motion;
pub use motion::{ScrollPosition, ScrollState};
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
    parent_clip: Bounds<Pixels>,
    offset: f32,
    vertical: f32,
    incoming_y: f32,
    popup_y: f32,
    height: f32,
    vertical_limit: f32,
    glide: Option<motion::Glide>,
    axis: Axis,
    origin: f32,
    row_top: f32,
    hold: Option<buttons::Hold>,
    extent: f32,
    reveal: Option<(Target, Rect)>,
    clip: accesskit::Rect,
    arrangements: u64,
}

impl State {
    fn reveal_vertical(&mut self, rect: Rect) {
        let height = f32::from(self.bounds.size.height);
        let end = rect.top + rect.height.min(height);
        self.vertical = self
            .vertical
            .max(end - height)
            .min(rect.top)
            .clamp(0., self.vertical_limit);
    }

    fn vertical_pan(&mut self, delta: f32) -> bool {
        if !delta.is_finite() {
            return false;
        }
        let next = (self.vertical + delta).clamp(0., self.vertical_limit);
        self.glide = None;
        let changed = next != self.vertical;
        self.vertical = next;
        changed
    }

    fn arrange(&mut self, width: f32, extent: f32, button: f32, reveal: Option<(Target, Rect)>) {
        let axis = Axis::new(width, extent, button);
        let changed = self.axis != axis || self.extent != extent;
        self.axis = axis;
        self.extent = extent;
        self.offset = axis.clamp(self.offset);
        // Don't undo an intentional wheel scroll on the next hover or redraw.
        if changed || self.reveal != reveal {
            self.hold = None;
            self.glide = None;
            if let Some((_, rect)) = &reveal {
                self.reveal_vertical(*rect);
                self.offset = axis.reveal(self.offset, rect.start, rect.width);
            }
        }
        self.reveal = reveal;
    }

    fn scroll(&mut self, delta: f32) -> bool {
        if !delta.is_finite() || delta == 0. {
            return false;
        }
        self.glide = None;
        let next = self.axis.clamp(self.offset + delta);
        if next == self.offset || self.axis.width <= 0. {
            return false;
        }
        self.offset = next;
        true
    }
}

impl Scroll {
    pub fn anchor(&self, rect: Rect, row_top: f32, rtl: bool) -> Bounds<Pixels> {
        let s = self.0.borrow();
        let start = px(rect.start - s.origin - s.offset);
        let x = if rtl {
            s.bounds.right() - start - px(rect.width)
        } else {
            s.bounds.left() + start
        };
        let target = Bounds::new(
            point(
                x,
                s.bounds.top() + px(rect.top - row_top - s.vertical + s.incoming_y),
            ),
            gpui::size(px(rect.width), px(rect.height)),
        );
        let (a, b) = s.axis.insets(s.offset);
        let mut visible = s.bounds;
        visible.origin.x += px(if rtl { b } else { a });
        visible.size.width -= px(a + b);
        target.intersect(&visible).intersect(&s.parent_clip)
    }

    pub fn width(&self) -> f32 {
        self.0.borrow().axis.width
    }

    pub fn extent(&self) -> f32 {
        self.0.borrow().extent
    }

    pub fn offset(&self) -> f32 {
        self.0.borrow().offset
    }

    pub fn request_reveal(&self) {
        let mut state = self.0.borrow_mut();
        state.glide = None;
        state.hold = None;
        state.reveal = None;
    }

    pub fn reveal_item(&self, mut rect: Rect) -> bool {
        let mut state = self.0.borrow_mut();
        let y = state.vertical;
        rect.top -= state.row_top;
        state.reveal_vertical(rect);
        let next = state
            .axis
            .reveal(state.offset, rect.start - state.origin, rect.width);
        let changed = state.glide.take().is_some() || next != state.offset || y != state.vertical;
        state.offset = next;
        changed
    }

    pub fn reset(&self) {
        let mut state = self.0.borrow_mut();
        state.offset = 0.;
        state.vertical = 0.;
        state.glide = None;
        state.hold = None;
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
        self.0.borrow().axis.limit > 0.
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
        let flyout = ribbon
            .groups
            .open
            .as_ref()
            .filter(|f| Rc::ptr_eq(&self.0, &f.scroll.0));
        let surface = flyout.map(|f| f.epoch);
        let body = !strip && surface.is_none();
        let closing = body && ribbon.transitions.closing();
        let short_body =
            body && ribbon.is_minimized() && parent.height < ribbon.view.layout.body.height;
        // A natural-size panel fits by construction. At fractional DPI
        // independently rounded padding edges can make its inner GPUI
        // box a pixel smaller. Only enable pan on client-constrained axes.
        let (pan_x, pan_y) = flyout.map_or((true, short_body), |f| {
            let natural =
                crate::flyout::geometry::natural_size(frame, ribbon.options.theme.metrics().flyout);
            (
                f.bounds.size.width < natural.width,
                f.bounds.size.height < natural.height,
            )
        });
        let generation = ribbon.generation;
        div()
            .absolute()
            .left(px(if rtl { end } else { start }))
            .right(px(if rtl { start } else { end }))
            .top(px(frame.top - parent.top))
            .h(px(frame.height))
            .when(surface.is_some(), |d| d.h_full())
            .overflow_hidden()
            .when(!closing, |d| {
                d.on_scroll(
                    cx.listener(move |r, event: &gpui::ScrollEvent, window, cx| {
                        if r.suspended
                            || generation != r.generation
                            || surface.is_some_and(|token| {
                                r.groups.open.as_ref().is_none_or(|f| f.epoch != token)
                            })
                            || event.modifiers.control
                            || event.modifiers.platform
                        {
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
                        let stopped = scroll.stop();
                        let vertical =
                            pan_y && delta.x == px(0.) && scroll.0.borrow().vertical_limit > 0.;
                        let moved = if vertical {
                            scroll.0.borrow_mut().vertical_pan(distance.into())
                        } else {
                            match event.delta {
                                gpui::ScrollDelta::Lines(_) => scroll
                                    .0
                                    .borrow_mut()
                                    .step_by(distance.into(), r.motion_start(cx)),
                                gpui::ScrollDelta::Pixels(_) => {
                                    scroll.0.borrow_mut().scroll(distance.into())
                                }
                            }
                        };
                        if moved {
                            r.press = None;
                            cx.stop_propagation();
                            cx.notify();
                        } else if stopped {
                            cx.notify();
                        }
                    }),
                )
            })
            .child(Viewport {
                owner: cx.weak_entity(),
                strip,
                surface,
                closing,
                moving: ribbon.transitions.active(),
                height: if pan_y { frame.height } else { 0. },
                origin: frame.start,
                row_top: frame.top,
                button: ribbon.options.theme.metrics().scroll_button_width(),
                armed: ribbon
                    .press
                    .as_ref()
                    .filter(|p| {
                        p.target
                            .as_ref()
                            .is_some_and(|t| Rc::ptr_eq(&self.0, &ribbon.viewport_for(t).0))
                    })
                    .map(Rc::downgrade),
                child: content.relative().size_full().into_any_element(),
                scroll: self.clone(),
                extent: pan_x.then_some(frame.width),
                rtl,
                reveal: reveal.map(|(key, mut rect)| {
                    rect.start -= frame.start;
                    rect.top -= frame.top;
                    (key, rect)
                }),
                count: ribbon.options.diagnostics,
            })
    }
}

struct Viewport {
    armed: Option<std::rc::Weak<crate::input::Armed>>,
    owner: WeakEntity<Ribbon>,
    strip: bool,
    surface: Option<u64>,
    closing: bool,
    moving: bool,
    height: f32,
    origin: f32,
    row_top: f32,
    button: f32,
    child: AnyElement,
    scroll: Scroll,
    extent: Option<f32>,
    rtl: bool,
    reveal: Option<(Target, Rect)>,
    count: bool,
}

// A fitted root and an ordinary GPUI child can reach the same pixel by
// different floating-point additions. Only a change in painted bounds
// invalidates the marker and incoming content endpoints.
pub(super) fn painted_edges(bounds: Bounds<Pixels>, scale: f32) -> [f32; 4] {
    [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()]
        .map(|edge| (f32::from(edge) * scale).round())
}

impl Element for Viewport {
    type RequestLayoutState = ();
    type PrepaintState = (ContentMask<Pixels>, Vec<AnyElement>);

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
    ) -> Self::PrepaintState {
        if self.moving
            && self.strip
            && painted_edges(self.scroll.0.borrow().bounds, window.scale_factor())
                != painted_edges(bounds, window.scale_factor())
        {
            let _ = self.owner.update(cx, |r, _| r.transitions.reflow());
        }
        let (incoming, popup) = if self.moving
            && !self.strip
            && self.surface.is_none()
            && let Some(owner) = self.owner.upgrade()
        {
            let tracks = &owner.read(cx).transitions;
            (tracks.incoming_y(), tracks.popup_y())
        } else {
            (0., 0.)
        };
        let (offset, y, mask, left, right) = {
            let mut state = self.scroll.0.borrow_mut();
            // Wheel movement already cancels the press. Focus reveal of a
            // partially visible target can pan within the same viewport.
            let previous = (state.bounds, state.parent_clip);
            // The temporary row's own overflow clip moves with the row and
            // intersects the stationary panel. Its vertical edges may change
            // independently. Still require a matching release over the item.
            let dy = popup - state.popup_y;
            let clip = window.content_mask().bounds;
            let translated = dy != 0.
                && state.bounds.left() == bounds.left()
                && state.bounds.right() == bounds.right()
                && state.parent_clip.left() == clip.left()
                && state.parent_clip.right() == clip.right()
                && (f32::from(bounds.top() - state.bounds.top()) - dy).abs() <= 1.
                && (f32::from(bounds.bottom() - state.bounds.bottom()) - dy).abs() <= 1.;
            state.popup_y = popup;
            state.incoming_y = incoming;
            state.parent_clip = clip;
            state.bounds = bounds;
            state.origin = self.origin;
            state.row_top = self.row_top;
            if self.surface.is_some() || self.height > 0. || state.vertical_limit > 0. {
                if state.height != self.height || previous.0.size.height != bounds.size.height {
                    state.reveal = None;
                }
                state.height = self.height;
                state.vertical_limit = (self.height - f32::from(bounds.size.height)).max(0.);
                state.vertical = state.vertical.min(state.vertical_limit);
            }
            if !translated && previous != (bounds, state.parent_clip) {
                state.glide = None;
                state.hold = None;
                if let Some(press) = self.armed.take() {
                    crate::input::Armed::cancel_after_dispatch(press, cx);
                }
            }
            state.arrange(
                bounds.size.width.into(),
                self.extent.unwrap_or_else(|| bounds.size.width.into()),
                self.button,
                self.reveal.clone(),
            );
            if self.count {
                state.arrangements += 1;
            }
            if state.glide.is_some()
                && let Some(owner) = self.owner.upgrade()
            {
                let motion = &owner.read(cx).motion;
                state.sample(motion.time);
                if state.glide.is_some() {
                    motion.request(&self.owner, window, self.count);
                }
            }
            // GPUI constructs node bounds in device pixels before calling the
            // leaf's prepaint. Publish the parent mask before descending.
            let (a, b) = state.axis.insets(state.offset);
            let (left, right) = if self.rtl { (b, a) } else { (a, b) };
            let mut visible = bounds;
            visible.origin.x += px(left);
            visible.size.width -= px(left + right);
            let mask = ContentMask { bounds: visible }.intersect(&window.content_mask());
            let clip = mask.bounds;
            let device = |p: Pixels| f32::from(p) as f64 * window.scale_factor() as f64;
            state.clip = accesskit::Rect {
                x0: device(clip.left()),
                x1: device(clip.right()),
                y0: device(clip.top()),
                y1: device(clip.bottom()),
            };
            (
                if self.rtl {
                    state.offset
                } else {
                    -state.offset
                },
                incoming - state.vertical,
                mask,
                left,
                right,
            )
        };
        window.with_content_mask(Some(mask), |window| {
            window.with_element_offset(point(px(offset), px(y)), |window| {
                self.child.prepaint(window, cx);
            });
        });
        let mut buttons = Vec::new();
        for (on_left, width) in [(true, left), (false, right)] {
            if width > 0. {
                let mut rect = bounds;
                rect.size.width = px(width);
                if !on_left {
                    rect.origin.x = bounds.right() - px(width);
                }
                if let Some(button) = self.button_at(rect, on_left, window, cx) {
                    buttons.push(button);
                }
            }
        }
        (mask, buttons)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        (mask, buttons): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.strip {
            crate::input::watch_pointer(self.owner.clone(), window);
        }
        window.with_content_mask(Some(*mask), |window| self.child.paint(window, cx));
        for button in buttons {
            button.paint(window, cx);
        }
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
    fn fractional_dpi_reflow_compares_painted_edges() {
        let edges = |x, width| {
            painted_edges(
                Bounds::new(point(px(x), px(142.4)), size(px(width), px(32.))),
                1.25,
            )
        };
        let original = edges(404.80002, 344.8);
        assert_eq!(original, edges(404.8, 344.8));
        assert_ne!(original, edges(404.0, 344.8));
        assert_ne!(original, edges(404.8, 345.6));
    }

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
                    fields: Vec::new(),
                    tabs,
                    commands: vec![Command::new("edit", "Edit", CommandKind::Action)],
                }
                .build()
                .unwrap();
                Ribbon::new(
                    RibbonSession::new(definition),
                    RibbonOptions::try_new("test", "Commands")
                        .unwrap()
                        .reduce_motion(true)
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
            assert!(strip.0.borrow().axis.limit > 0. && body.0.borrow().axis.limit > 0.);
            let rtl = direction == Direction::Rtl;
            let scroll = |y, x| ScrollEvent {
                position: point(px(55.), y),
                delta: ScrollDelta::Pixels(point(px(if rtl { x } else { -x }), px(0.))),
                ..Default::default()
            };
            let mut wheel = scroll(y, 0.);
            wheel.delta = ScrollDelta::Lines(point(0., -0.5));
            wheel.modifiers.control = true;
            cx.simulate_event(wheel.clone());
            wheel.modifiers.control = false;
            wheel.modifiers.platform = true;
            cx.simulate_event(wheel.clone());
            assert_eq!(body.offset(), 0.);
            wheel.modifiers.platform = false;
            cx.simulate_event(wheel.clone());
            assert!(body.offset() > 0.);
            // Windows maps Shift-wheel to horizontal lines before dispatch.
            wheel.modifiers.shift = true;
            wheel.delta = ScrollDelta::Lines(point(if rtl { -0.5 } else { 0.5 }, 0.));
            cx.simulate_event(wheel);
            assert_eq!(body.offset(), 0.);
            let mut diagonal = scroll(y, 10.);
            diagonal.delta = ScrollDelta::Pixels(point(px(if rtl { 10. } else { -10. }), px(-25.)));
            cx.simulate_event(diagonal);
            assert_eq!(body.offset(), 10.);
            cx.simulate_event(scroll(y, -10.));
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
            assert_eq!(body.offset(), 0.);
            cx.simulate_event(scroll(y, 20.));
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
            assert_eq!(strip.0.borrow().offset, strip.0.borrow().axis.limit);
            cx.simulate_resize(size(px(1000.), px(220.)));
            cx.run_until_parked();
            assert_eq!(strip.0.borrow().offset, 0.);
        }
    }

    #[test]
    fn reveal_is_minimal_and_only_repeats_for_changed_geometry_or_focus() {
        let mut state = State::default();
        let target = |x, width| Some((Target::Tab("home".into()), Rect::new(x, 0., width, 32.)));
        state.arrange(100., 300., 22., target(115.25, 40.));
        assert_eq!(state.offset, 77.25);
        assert!(state.scroll(37.));
        state.arrange(100., 300., 22., target(115.25, 40.));
        assert_eq!(state.offset, 114.25);
        state.arrange(35., 300., 22., target(115.25, 40.));
        assert_eq!(state.offset, 115.25);
        state.arrange(0., 300., 22., target(280., 20.));
        assert!(!state.scroll(-100.));
        state.arrange(70., 300., 22., target(280., 20.));
        assert_eq!(state.offset, 230.);
        assert!(!state.scroll(100.));
        state.arrange(500., 300., 22., None);
        assert_eq!(state.offset, 0.);
    }

    #[test]
    fn buttons_repeat_independently_and_cancel_without_focusing_or_invoking() {
        use gpui::MouseButton::Left;
        use std::time::Duration;
        for direction in [Direction::Ltr, Direction::Rtl] {
            let mut app = TestAppContext::single();
            let (ribbon, cx) = app.add_window_view(|w, cx| {
                let mut tabs: Vec<_> = (0..16)
                    .map(|i| Tab::new(format!("tab{i}"), "Long header"))
                    .collect();
                let mut group = Group::new("group", "Commands");
                group.items = (0..20)
                    .map(|i| Placement::new(format!("item{i}"), "edit"))
                    .collect();
                tabs[0].groups.push(group);
                let def = RibbonDraft {
                    fields: Vec::new(),
                    tabs,
                    commands: vec![Command::new("edit", "Edit", CommandKind::Action)],
                }
                .build()
                .unwrap();
                Ribbon::new(
                    RibbonSession::new(def),
                    RibbonOptions::try_new("two", "Two")
                        .unwrap()
                        .reduce_motion(true)
                        .diagnostics(true)
                        .direction(direction),
                    w,
                    cx,
                    |_, _, _| panic!("scroll fired a command"),
                )
            });
            cx.simulate_resize(size(px(200.), px(220.)));
            cx.simulate_accessibility_activation();
            cx.update(|w, _| w.activate_window());
            cx.update(|w, a| ribbon.update(a, |r, cx| assert!(r.focus_entry(w, cx))));
            cx.run_until_parked();
            let (strip, body, warm) = cx.update(|w, a| {
                w.draw(a).clear(a);
                let r = ribbon.read(a);
                let tree = w.debug_a11y_tree_json().unwrap();
                assert!(
                    tree.contains("Scroll tabs forward") && tree.contains("Scroll ribbon forward"),
                    "{tree}"
                );
                assert!(!tree.contains("backward"));
                (r.strip.clone(), r.body.clone(), r.diagnostics().unwrap())
            });
            let end = |row: &Scroll| {
                let b = row.0.borrow().bounds;
                point(
                    if direction == Direction::Rtl {
                        b.left() + px(10.)
                    } else {
                        b.right() - px(10.)
                    },
                    b.center().y,
                )
            };
            let tick = |cx: &mut gpui::VisualTestContext, ms| {
                cx.executor().advance_clock(Duration::from_millis(ms));
                cx.run_until_parked();
            };
            let button = end(&body);
            cx.simulate_mouse_move(button, None, Default::default());
            cx.simulate_mouse_down(button, Left, Default::default());
            cx.run_until_parked();
            assert_eq!(body.offset(), 72.);
            assert!(body.holding());
            tick(cx, 299);
            assert_eq!(body.offset(), 72.);
            tick(cx, 1);
            assert_eq!(body.offset(), 144.);
            tick(cx, 60);
            assert_eq!(body.offset(), 216.);
            cx.simulate_mouse_move(end(&strip), Left, Default::default());
            cx.simulate_mouse_move(button, Left, Default::default());
            tick(cx, 500);
            cx.simulate_mouse_up(button, Left, Default::default());
            assert_eq!((strip.offset(), body.offset()), (0., 216.));
            cx.simulate_click(end(&strip), Default::default());
            tick(cx, 500);
            assert_eq!((strip.offset(), body.offset()), (72., 216.));
            cx.update(|w, a| {
                let r = ribbon.read(a);
                assert!(r.handles[&Target::Tab("tab0".into())].is_focused(w));
                let tree = w.debug_a11y_tree_json().unwrap();
                assert!(
                    tree.contains("Scroll tabs backward")
                        && tree.contains("Scroll ribbon backward")
                );
            });
            for interruption in 0..4 {
                let p = end(&strip);
                cx.simulate_mouse_move(p, None, Default::default());
                cx.simulate_mouse_down(p, Left, Default::default());
                cx.run_until_parked();
                assert!(strip.holding());
                match interruption {
                    0 => cx.simulate_keystrokes("escape"),
                    1 => cx.update(|_, a| ribbon.update(a, |r, cx| assert!(r.cancel_press(cx)))),
                    2 => cx.simulate_resize(size(px(201.), px(220.))),
                    _ => cx.update(|w, a| ribbon.update(a, |r, cx| r.set_suspended(true, w, cx))),
                }
                cx.run_until_parked();
                let x = strip.offset();
                assert!(!strip.holding());
                tick(cx, 400);
                assert_eq!(strip.offset(), x);
                cx.simulate_mouse_up(p, Left, Default::default());
            }
            cx.update(|w, a| ribbon.update(a, |r, cx| r.set_suspended(false, w, cx)));
            cx.run_until_parked();
            let p = end(&strip);
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_mouse_down(p, Left, Default::default());
            // A missed up must eventually stop scheduling work.
            for _ in 0..40 {
                tick(cx, 300);
            }
            assert_eq!(strip.offset(), strip.0.borrow().axis.limit);
            assert!(!strip.holding());
            cx.simulate_mouse_up(p, Left, Default::default());
            let last = strip.offset();
            let p = end(&body);
            // Repeat now retargets a running glide in either reading direction.
            cx.update(|_, a| ribbon.update(a, |r, cx| r.set_reduce_motion(false, cx)));
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_mouse_down(p, Left, Default::default());
            assert!(body.holding());
            let origin = body.offset();
            let draw = |cx: &mut gpui::VisualTestContext| {
                cx.update(|w, a| w.simulate_next_frame(a));
                cx.update(|w, a| w.draw(a).clear(a));
            };
            tick(cx, 160);
            draw(cx);
            assert_eq!(body.offset(), origin + 72.);
            tick(cx, 140);
            draw(cx);
            assert_eq!(body.0.borrow().target(), origin + 144.);
            tick(cx, 60);
            draw(cx);
            assert_eq!(body.0.borrow().target(), origin + 216.);
            tick(cx, 30);
            draw(cx);
            let displayed = body.offset();
            assert!(displayed > origin + 72. && displayed < origin + 216.);
            cx.deactivate_window();
            tick(cx, 500);
            draw(cx);
            assert!(!body.holding());
            assert_eq!(body.0.borrow().target(), displayed);
            assert_eq!(body.offset(), displayed);
            assert_eq!(last, strip.offset());
            cx.update(|_, a| {
                let stats = ribbon.read(a).diagnostics().unwrap();
                assert_eq!(
                    (stats.requests, stats.projections, stats.handles),
                    (warm.requests, warm.projections, warm.handles)
                );
            });
        }
    }
}
