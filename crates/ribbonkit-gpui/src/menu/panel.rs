use super::{BoxPx, Frame, Gesture, Open, Ribbon};
use crate::{accessibility::Control, view::ink};
use gpui::{
    AvailableSpace, Context, MouseButton, MouseMoveEvent, Role, Window,
    accesskit::Rect as DeviceRect, canvas, div, point, prelude::*, px, size,
};
use ribbonkit_core::Target;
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
    // One prepaint pass for the whole chain, including owners in a translated
    // group or temporary body. Drop a clipped suffix before creating elements.
    fn paint_menus(
        &mut self,
        mut anchor: BoxPx,
        client: BoxPx,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for depth in 0..self.surfaces.menus.len() {
            let menu = &self.surfaces.menus[depth];
            let route = (self.generation, menu.epoch);
            if depth > 0 {
                let parent = &self.surfaces.menus[depth - 1];
                let frame = parent.frame.as_ref().unwrap();
                let Some(row) =
                    frame
                        .layout
                        .row_anchor(&menu.owner, parent.offset, self.options.direction)
                else {
                    self.retire_menus(depth, true, w, cx);
                    break;
                };
                anchor = bounds(row);
            }
            if self.prepare_panel(route, anchor, client, w).is_none() {
                self.retire_menus(depth, true, w, cx);
                break;
            }
        }
        for (depth, menu) in self.surfaces.menus.iter().enumerate() {
            let frame = menu.frame.as_ref().unwrap();
            let mut panel = self.menu_panel(menu, frame, w, cx).into_any_element();
            panel.layout_as_root(frame.card.size.map(AvailableSpace::Definite), w, cx);
            w.defer_draw(panel, frame.card.origin, 3 + depth, None);
        }
    }

    fn prepare_panel(
        &mut self,
        route: (u64, u64),
        anchor: BoxPx,
        client: BoxPx,
        w: &mut Window,
    ) -> Option<()> {
        let depth = self.menu_depth(route)?;
        let child = self.surfaces.menus.get(depth + 1).map(|m| m.owner.clone());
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
                kind: if depth == 0 {
                    PopupKind::Below
                } else {
                    PopupKind::Submenu
                },
            };
            let (layout, nodes) = self.measure_dropdown(&owner, popup, w)?;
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
            && let Some(id) = child
                .as_ref()
                .or_else(|| menu.index(w).map(|i| &menu.rows[i].0))
            && let Some(line) = l
                .lines
                .iter()
                .find(|line| matches!(&line.kind, MenuLineKind::Row(row) if row==id))
        {
            let row = line.bounds;
            next = next
                .max(row.top + row.height - l.viewport.height)
                .min(row.top);
        }
        menu.scroll(next);
        Some(())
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
                let _ = owner.update(a, |r, cx| {
                    if r.surfaces.epoch() == Some(route.1) && r.generation == route.0 {
                        r.paint_menus(anchor, client, w, cx);
                    }
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    pub(crate) fn menu_motion(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(menu) = self.surfaces.menus.iter_mut().find(|m| m.gesture.is_some()) else {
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
        let name = self
            .view
            .nodes
            .get(&key)
            .or_else(|| {
                self.surfaces
                    .menus
                    .iter()
                    .find_map(|m| m.frame.as_ref()?.nodes.rows.get(&key))
            })
            .unwrap()
            .name
            .clone();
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
            .aria_label(name)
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
            let heading = &frame.nodes.rows[&key];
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
            if let MenuLineKind::Section(id) = &line.kind {
                let (name, face) = &frame.nodes.extra.sections[id];
                let mut heading = Control::new(
                    self.place(rect, content)
                        .id(format!("section/{}", id.as_str()))
                        .role(Role::Heading)
                        .aria_label(name.clone())
                        .bg(ink(c.heading_background))
                        .rounded(px(m.row_radius))
                        .child(
                            self.face_label(face, line.title.unwrap(), rect, metrics.font)
                                .font_weight(crate::presentation::MENU_HEADING_WEIGHT)
                                .text_color(ink(c.heading_text))
                                .when(rtl, |d| d.text_right())
                                .when(!rtl, |d| d.text_left()),
                        ),
                    true,
                );
                heading.menu_clip = Some(clip);
                rows = rows.child(heading.snap_edges());
                continue;
            }
            if matches!(line.kind, MenuLineKind::Row(_)) {
                rows = rows.child(self.menu_row(menu, frame, line, content, clip, cx));
            } else {
                rows = rows.child(self.place(rect, content).bg(ink(c.border)));
            }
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
