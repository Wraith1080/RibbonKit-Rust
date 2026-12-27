use super::{BoxPx, Frame, Gesture, Open, Ribbon};
use crate::{accessibility::Control, view::ink};
use gpui::{
    AnyElement, AvailableSpace, ClickEvent, Context, MouseButton, MouseMoveEvent, Role, Toggled,
    Window,
    accesskit::{Action, Rect as DeviceRect},
    canvas, div, point,
    prelude::*,
    px, size, svg,
};
use ribbonkit_core::{PlacementRef, Target};
use ribbonkit_themes::{
    Direction, Rect,
    layout::{MenuLineKind, PopupAnchor, PopupKind},
};

fn logical(b: BoxPx) -> Rect {
    Rect::new(
        b.left().into(),
        b.top().into(),
        b.size.width.into(),
        b.size.height.into(),
    )
}

fn bounds(r: Rect) -> BoxPx {
    BoxPx::new(
        point(px(r.start), px(r.top)),
        size(px(r.width), px(r.height)),
    )
}

fn clamp(offset: f32, extent: f32, height: f32) -> f32 {
    offset.clamp(0., (extent - height).max(0.))
}

impl Open {
    fn scroll(&mut self, value: f32) -> bool {
        let Some(f) = &self.frame else {
            return false;
        };
        let next = clamp(value, f.layout.extent, f.layout.viewport.height);
        let moved = next != self.offset;
        self.offset = next;
        self.reveal = false;
        moved
    }

    fn thumb(&self) -> Option<(Rect, f32)> {
        let layout = &self.frame.as_ref()?.layout;
        let bar = layout.scrollbar?;
        let height = (bar.height * bar.height / layout.extent)
            .max(bar.width)
            .min(bar.height);
        let ratio = (bar.height - height) / (layout.extent - bar.height);
        Some((
            Rect::new(bar.start, bar.top + self.offset * ratio, bar.width, height),
            ratio,
        ))
    }
}

impl Ribbon {
    fn prepare_panel(
        &mut self,
        route: (u64, u64),
        anchor: BoxPx,
        client: BoxPx,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, BoxPx)> {
        let menu = self.live_menu(route)?;
        let owner = menu.owner.clone();
        if menu
            .frame
            .as_ref()
            .is_none_or(|f| f.generation != route.0 || f.anchor != anchor || f.client != client)
        {
            let popup = PopupAnchor {
                anchor: logical(anchor),
                client: logical(client),
                direction: self.options.direction,
                kind: PopupKind::Below,
            };
            let Some((layout, nodes)) = self.measure_dropdown(&owner, popup, w) else {
                self.close_menu(w, cx);
                return None;
            };
            let card = bounds(layout.placement.card);
            let menu = self.live_menu(route)?;
            let scale = w.scale_factor();
            let edges = |b: BoxPx| {
                [b.left(), b.top(), b.right(), b.bottom()].map(|v| (f32::from(v) * scale).round())
            };
            if let Some(old) = &menu.frame
                && (edges(old.card) != edges(card) || edges(old.anchor) != edges(anchor))
            {
                menu.gesture = None;
            }
            menu.frame = Some(Frame {
                generation: route.0,
                client,
                anchor,
                card,
                layout,
                nodes,
            });
            menu.reveal = true;
        }
        let menu = self.live_menu(route)?;
        let frame = menu.frame.as_ref()?;
        let l = &frame.layout;
        let mut next = menu.offset;
        if menu.reveal
            && let Some(i) = menu.index(w)
            && let Some(line) = l
                .lines
                .iter()
                .find(|line| matches!(&line.kind, MenuLineKind::Row(id) if id==&menu.rows[i].0))
        {
            let row = line.bounds;
            next = next
                .max(row.top + row.height - l.viewport.height)
                .min(row.top);
        }
        menu.scroll(next);
        let menu = self.surfaces.menu.as_ref()?;
        let frame = menu.frame.as_ref()?;
        Some((
            self.menu_panel(menu, frame, w, cx).into_any_element(),
            frame.card,
        ))
    }

    // Resolve the actual clipped location after docking, panning and any
    // temporary/group transform. Defer the opaque card outside those masks.
    pub(crate) fn menu_anchor(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let route = (self.generation, self.surfaces.epoch().unwrap());
        let owner = cx.weak_entity();
        canvas(
            move |rect, w, a| {
                let client = BoxPx::new(Default::default(), w.viewport_size());
                let anchor = rect.intersect(&w.content_mask().bounds).intersect(&client);
                if let Ok(Some((mut panel, card))) =
                    owner.update(a, |r, cx| r.prepare_panel(route, anchor, client, w, cx))
                {
                    panel.layout_as_root(card.size.map(AvailableSpace::Definite), w, a);
                    w.defer_draw(panel, card.origin, 3, None);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    pub(crate) fn menu_motion(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(menu) = self.surfaces.menu.as_mut() else {
            return;
        };
        if e.pressed_button != Some(MouseButton::Left) {
            if menu.gesture.take().is_some() {
                cx.notify();
            }
            return;
        }
        let y = e.position.y;
        let next = match menu.gesture {
            Some(Gesture::Row(_, start)) if (start - y).abs() > px(4.) => {
                menu.gesture = Some(Gesture::Pan(y));
                cx.notify();
                menu.offset + f32::from(start - y)
            }
            Some(Gesture::Pan(last)) => {
                menu.gesture = Some(Gesture::Pan(y));
                menu.offset + f32::from(last - y)
            }
            Some(Gesture::Thumb(start, base)) => {
                let Some((_, ratio)) = menu.thumb() else {
                    return;
                };
                if ratio <= 0. {
                    return;
                }
                base + f32::from(y - start) / ratio
            }
            _ => return,
        };
        if menu.scroll(next) {
            cx.notify();
        }
    }

    fn menu_panel(&self, menu: &Open, frame: &Frame, w: &Window, cx: &Context<Self>) -> Control {
        let route = (self.generation, menu.epoch);
        let key = Target::Placement(menu.owner.clone());
        let public = self.options.ids.node("menu", menu.owner.as_str());
        let l = &frame.layout;
        let card = Rect::new(0., 0., l.placement.card.width, l.placement.card.height);
        let metrics = *self.options.theme.metrics();
        let m = metrics.menu();
        let c = *self.options.theme.menu_colors();
        let rtl = self.options.direction == Direction::Rtl;
        let mut panel = self
            .flyout_surface()
            .id(format!("{public}/{}", menu.epoch))
            .bg(ink(c.surface))
            .rounded(px(m.card.radius))
            .accessibility_id(public)
            .role(Role::Menu)
            .aria_label(self.view.nodes[&key].name.clone())
            .track_focus(&menu.panel)
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_scroll(cx.listener(move |r, e: &gpui::ScrollEvent, w, cx| {
                if let Some(menu) = r.live_menu(route) {
                    let dy = f32::from(e.delta.pixel_delta(w.line_height()).y);
                    if !e.modifiers.control
                        && !e.modifiers.platform
                        && menu.scroll(menu.offset - dy)
                    {
                        menu.gesture = None;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(m.card.radius))
                    .border(px(m.card.border))
                    .border_color(ink(c.border)),
            );
        if let Some(rect) = l.heading {
            let heading = &frame.nodes[&key];
            // Layout gives the text box. Paint its padding too, including the
            // area over the scrollbar, without covering the outer card inset.
            let padding = m.heading_padding;
            let band = Rect::new(
                rect.start - padding.start,
                rect.top - padding.top,
                rect.width + padding.horizontal(),
                rect.height + padding.vertical(),
            );
            panel = panel.child(
                self.place(band, card)
                    .id("heading")
                    .role(Role::Heading)
                    .aria_label(heading.name.clone())
                    .rounded(px(m.card.radius))
                    .bg(ink(c.heading_background))
                    .child(
                        self.face_label(&heading.face, rect, band, metrics.font)
                            .font_weight(crate::presentation::MENU_HEADING_WEIGHT)
                            .text_color(ink(c.heading_text))
                            .when(rtl, |d| d.text_right())
                            .when(!rtl, |d| d.text_left()),
                    ),
            );
        }
        let vp = l.viewport;
        let scale = w.scale_factor() as f64;
        let x = f32::from(frame.card.left()) + vp.left(self.options.direction, card.width);
        let y = f32::from(frame.card.top()) + vp.top;
        let clip = DeviceRect {
            x0: x as f64 * scale,
            x1: (x + vp.width) as f64 * scale,
            y0: y as f64 * scale,
            y1: (y + vp.height) as f64 * scale,
        };
        let content = Rect::new(0., menu.offset, vp.width, l.extent);
        let mut rows = self.place(vp, card).overflow_hidden();
        for line in &l.lines {
            let rect = line.bounds;
            let MenuLineKind::Row(id) = &line.kind else {
                rows = rows.child(self.place(rect, content).bg(ink(c.border)));
                continue;
            };
            let node = &frame.nodes[&Target::Placement(id.clone())];
            let state = self.session.placement_state(id).unwrap();
            let mut row = self
                .place(rect, content)
                .id(format!("{}/{}", node.element, menu.epoch))
                .accessibility_id(node.id.clone())
                .role(if state.checked.is_some() {
                    Role::MenuItemCheckBox
                } else {
                    Role::MenuItem
                })
                .aria_label(node.name.clone())
                .opacity(self.options.theme.control_opacity(state.enabled))
                .text_color(ink(c.title))
                .rounded(px(m.row_radius))
                .child(
                    self.face_label(&node.face, line.title.unwrap(), rect, metrics.font)
                        .when(rtl, |d| d.text_right())
                        .when(!rtl, |d| d.text_left()),
                );
            if let Some(on) = state.checked {
                row = row
                    .aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .when(on, |d| d.bg(ink(c.checked)));
            }
            if let Some(icon) = line.icon
                && let PlacementRef::MenuRow(item) =
                    self.session.definition().resolve(id).unwrap().placement
                && let Some(path) = item.icon.as_ref().and_then(|key| self.icons.menu(key))
            {
                row = row.child(
                    self.place(icon, rect)
                        .child(svg().path(path.clone()).size_full()),
                );
            }
            if let Some((_, h)) = menu.rows.iter().find(|(item, _)| item == id) {
                let owner = cx.weak_entity();
                let direct = owner.clone();
                let focus_owner = owner.clone();
                let pressed = id.clone();
                let click = id.clone();
                let invoke = id.clone();
                let focus = id.clone();
                let held = matches!(&menu.gesture,Some(Gesture::Row(item,_)) if item==id);
                let hover = if held {
                    c.pressed
                } else if state.checked == Some(true) {
                    c.checked_hover
                } else {
                    c.active_hover
                };
                row = row
                    .track_focus(h)
                    .cursor_pointer()
                    .hover(move |s| s.bg(ink(hover)))
                    .focus_visible(move |s| {
                        s.border(px(metrics.focus_width)).border_color(ink(c.title))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |r, e: &gpui::MouseDownEvent, w, cx| {
                            if let Some(menu) = r.live_menu(route)
                                && let Some((_, h)) =
                                    menu.rows.iter().find(|(id, _)| id == &pressed)
                            {
                                menu.gesture = Some(Gesture::Row(pressed.clone(), e.position.y));
                                w.focus(h, cx);
                                cx.notify();
                            }
                        }),
                    )
                    .on_click(move |e, w, a| {
                        Self::invoke_row(
                            &owner,
                            route,
                            &click,
                            matches!(e, ClickEvent::Mouse(_)),
                            w,
                            a,
                        );
                    })
                    .on_a11y_action(Action::Click, move |_, w, a| {
                        Self::invoke_row(&direct, route, &invoke, false, w, a);
                    })
                    .on_a11y_action(Action::Focus, move |_, w, a| {
                        let _ = focus_owner.update(a, |r, cx| r.focus_row(route, &focus, w, cx));
                    });
            } else {
                row = row.on_a11y_action(Action::Click, |_, _, _| {});
            }
            let mut control = Control::new(row, state.enabled);
            control.menu_clip = Some(clip);
            rows = rows.child(control);
        }
        panel = panel.child(rows);
        if let Some(bar) = l.scrollbar
            && let Some((thumb, ratio)) = menu.thumb()
        {
            let top = frame.card.top() + px(thumb.top);
            panel = panel.child(
                self.place(bar, card)
                    .id("scrollbar")
                    .cursor_pointer()
                    .child(
                        self.place(
                            thumb.inset(ribbonkit_themes::Insets::symmetric(bar.width / 4., 0.)),
                            bar,
                        )
                        .rounded(px(bar.width / 4.))
                        .bg(ink(c.help))
                        .opacity(0.65),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |r, e: &gpui::MouseDownEvent, w, cx| {
                            if let Some(menu) = r.live_menu(route)
                                && ratio > 0.
                            {
                                let dy = f32::from(e.position.y - top);
                                if !(0. ..=thumb.height).contains(&dy) {
                                    menu.scroll(menu.offset + (dy - thumb.height / 2.) / ratio);
                                }
                                menu.gesture = Some(Gesture::Thumb(e.position.y, menu.offset));
                                w.prevent_default();
                                cx.notify();
                            }
                        }),
                    ),
            );
        }
        let mut result = Control::new(panel, true);
        result.language = self.options.resources.language();
        result
    }
}
