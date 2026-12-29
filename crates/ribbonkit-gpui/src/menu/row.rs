//! Paint the measured row. Decorative content never gets a separate input route.
use super::{Frame, Gesture, Open, Ribbon};
use crate::{accessibility::Control, view::ink};
use gpui::{
    ClickEvent, Context, MouseButton, Role, Toggled,
    accesskit::{Action, Rect as DeviceRect},
    prelude::*,
    px, svg,
};
use ribbonkit_core::{PlacementRef, Target};
use ribbonkit_themes::{
    Direction, Rect,
    layout::{MenuLine, MenuLineKind},
};

const LEFT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 9"><path d="M5 1 1.5 4.5 5 8" fill="none" stroke="black" stroke-width="1.5"/></svg>"#;
const RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 9"><path d="M1 1 4.5 4.5 1 8" fill="none" stroke="black" stroke-width="1.5"/></svg>"#;

impl Ribbon {
    pub(super) fn menu_row(
        &self,
        menu: &Open,
        frame: &Frame,
        line: &MenuLine,
        content: Rect,
        clip: DeviceRect,
        cx: &Context<Self>,
    ) -> Control {
        let MenuLineKind::Row(id) = &line.kind else {
            unreachable!()
        };
        let route = (self.generation, menu.epoch);
        let metrics = *self.options.theme.metrics();
        let m = metrics.menu();
        let c = *self.options.theme.menu_colors();
        let rtl = self.options.direction == Direction::Rtl;
        let rect = line.bounds;
        let node = &frame.nodes.rows[&Target::Placement(id.clone())];
        let state = self.session.placement_state(id).unwrap();
        let PlacementRef::MenuRow(item) = self.session.definition().resolve(id).unwrap().placement
        else {
            unreachable!()
        };
        let help = frame.nodes.extra.help.get(&Target::Placement(id.clone()));
        let rich = item.help.is_some() || item.large_icon.is_some();
        let expanded = self
            .surfaces
            .menus
            .iter()
            .find(|m| &m.owner == id)
            .map(|m| m.epoch);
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
                    .when(rich, |d| {
                        d.font_weight(crate::presentation::MENU_HEADING_WEIGHT)
                    })
                    .when(rtl, |d| d.text_right())
                    .when(!rtl, |d| d.text_left()),
            );
        if let Some(on) = state.checked {
            row = row
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when(on, |d| d.bg(ink(c.checked)));
        }
        if let Some((_, face)) = help
            && let Some(label) = line.help
        {
            row = row.child(
                self.face_label(face, label, rect, metrics.font)
                    .text_color(ink(c.help))
                    .when(rtl, |d| d.text_right())
                    .when(!rtl, |d| d.text_left()),
            );
        }
        if let Some(slot) = line.slot
            && let Some(face) = item
                .slot
                .as_ref()
                .and_then(|s| self.options.resources.slot(&s.key, &self.icons))
        {
            let mut preview = self.place(slot, rect).overflow_hidden();
            match face {
                crate::MenuFace::Icon(key) => {
                    if let Some(path) = self.icons.menu(key) {
                        preview = preview.child(
                            svg()
                                .path(path.clone())
                                .size_full()
                                .text_color(ink(c.title)),
                        );
                    }
                }
                crate::MenuFace::Swatches(colors) => {
                    let width = slot.width / colors.len() as f32;
                    for (i, color) in colors.iter().enumerate() {
                        let chip =
                            Rect::new(slot.start + width * i as f32, slot.top, width, slot.height);
                        preview = preview.child(self.place(chip, slot).bg(ink(*color)));
                    }
                }
            }
            row = row.child(preview);
        }
        if let Some(arrow) = line.arrow {
            let glyph = metrics.opener.chevron;
            let box_rect = arrow.centered(ribbonkit_themes::Size::new(
                glyph.height + 2.,
                glyph.width + 2.,
            ));
            row = row
                .aria_expanded(expanded.is_some())
                .when(expanded.is_some(), |d| d.bg(ink(c.pressed)))
                .child(
                    self.place(box_rect, rect).child(
                        svg()
                            .data(if rtl { LEFT } else { RIGHT })
                            .size_full()
                            .text_color(ink(c.help)),
                    ),
                );
        }
        if let Some(icon) = line.icon
            && let Some(path) = item
                .large_icon
                .iter()
                .chain(&item.icon)
                .find_map(|key| self.icons.menu(key))
        {
            row = row.child(
                self.place(icon, rect).child(
                    svg()
                        .path(path.clone())
                        .size_full()
                        .text_color(ink(c.title)),
                ),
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
            if item.menu().is_some() {
                let branch = id.clone();
                let expand = cx.weak_entity();
                let collapse = cx.weak_entity();
                row = row
                    .on_a11y_action(Action::Expand, move |_, w, a| {
                        let _ = expand.update(a, |r, cx| {
                            if r.row_route(&branch) == Some(route) {
                                r.open_menu(&branch, w, cx);
                            }
                        });
                    })
                    .on_a11y_action(Action::Collapse, move |_, w, a| {
                        let _ = collapse.update(a, |r, cx| {
                            if let Some(epoch) = expanded
                                && let Some(depth) = r.menu_depth((route.0, epoch))
                            {
                                r.retire_menus(depth, true, w, cx);
                            }
                        });
                    });
            }
            let held = matches!(&menu.gesture, Some(Gesture::Row(item, _)) if item == id);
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
                            && let Some((_, h)) = menu.rows.iter().find(|(id, _)| id == &pressed)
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
        control.help = help.map(|(name, _)| name.clone());

        control.snap_edges()
    }
}
