//! A split has one place in traversal and two independently routed controls.
#[cfg(test)]
mod tests;
use crate::{
    Ribbon, SplitPart,
    accessibility::Control,
    view::{DOWN, ink},
};
use gpui::{Context, Div, Role, Stateful, Toggled, accesskit::Action, prelude::*, px, svg};
use ribbonkit_core::{SplitLayout, Target};
use ribbonkit_themes::{
    Direction, Insets, Rect, SplitState,
    layout::{ButtonBox, ItemParts},
};

impl Ribbon {
    pub(super) fn split_button(
        &self,
        item: &ButtonBox,
        parent: Rect,
        cx: &Context<Self>,
    ) -> Control {
        let ItemParts::Split {
            layout,
            primary,
            arrow,
            chevron,
        } = item.parts
        else {
            unreachable!()
        };
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let theme = &self.options.theme;
        let m = theme.metrics();
        let colors = theme.colors();
        let source = self.session.placement_state(&item.id).unwrap();
        let expandable = self.menu_enabled(&item.id);
        let closing = self.transitions.closing();
        let state = SplitState {
            pressed: self
                .press
                .as_ref()
                .filter(|p| p.target.as_ref() == Some(&key))
                .map(|_| SplitPart::Primary),
            checked: source.checked == Some(true),
            open: !closing && self.open_menu_id() == Some(&item.id),
            ..Default::default()
        };
        let layers = |hovered| {
            theme.menu_colors().split_layers(
                SplitState { hovered, ..state },
                source.enabled,
                expandable,
            )
        };
        let base = layers(None);
        let vertical = layout == SplitLayout::Vertical;
        let mut group = self
            .place(item.target, parent)
            .id(format!("{}/split", node.element));
        if !closing {
            group = group
                .group(node.id.clone())
                .role(Role::Group)
                .accessibility_id(format!("{}/split", node.id))
                .aria_label(node.name.clone());
        }

        for (part, bounds) in [(SplitPart::Primary, primary), (SplitPart::Arrow, arrow)] {
            let is_arrow = part == SplitPart::Arrow;
            let enabled = if is_arrow { expandable } else { source.enabled };
            // Inset the outside edges only. Both fills meet at the measured hit seam.
            let chrome = joined_chrome(item.chrome, bounds, vertical, is_arrow);
            let rounded = |radius| {
                let d = self.place(chrome, bounds).rounded(px(radius));
                match (vertical, is_arrow, self.options.direction) {
                    (true, false, _) => d.rounded_b(px(0.)),
                    (true, true, _) => d.rounded_t(px(0.)),
                    (false, false, Direction::Ltr) | (false, true, Direction::Rtl) => {
                        d.rounded_r(px(0.))
                    }
                    _ => d.rounded_l(px(0.)),
                }
            };
            let mut button = self
                .place(bounds, item.target)
                .id(if is_arrow { "arrow" } else { "primary" })
                .opacity(theme.control_opacity(enabled))
                .text_color(ink(colors.primary_text));
            if !closing {
                button = self.wire_split_part(button, &key, item, part, source.checked, cx);
            }
            let fill =
                |s: ribbonkit_themes::SplitLayers| if is_arrow { s.arrow } else { s.primary };
            let mut background = rounded(m.control_radius)
                .id("background")
                .when_some(fill(base), |d, color| d.bg(ink(color)));
            let hover = enabled && !closing && !state.open && state.pressed.is_none();
            if hover && source.enabled && expandable {
                let other = if is_arrow {
                    SplitPart::Primary
                } else {
                    SplitPart::Arrow
                };
                if let Some(color) = fill(layers(Some(other))) {
                    background = background.group_hover(node.id.clone(), move |s| s.bg(ink(color)));
                }
            }
            button = button.child(background);
            if hover && let Some(color) = fill(layers(Some(part))) {
                button = button.child(
                    rounded(m.control_radius)
                        .id("active")
                        .group_hover("part", move |s| s.bg(ink(color))),
                );
            }
            if !is_arrow && let Some((rect, path)) = item.icon.zip(node.face.icon.as_ref()) {
                button = button.child(
                    self.place(rect, bounds).child(
                        svg()
                            .path(path.clone())
                            .size_full()
                            .text_color(ink(colors.primary_text)),
                    ),
                );
            }
            if is_arrow == vertical
                && let Some(rect) = item.label
            {
                button = button.child(self.face_label(&node.face, rect, bounds, m.font));
            }
            if is_arrow {
                button = button.child(
                    self.place(chevron, bounds).child(
                        svg()
                            .data(DOWN)
                            .size_full()
                            .text_color(ink(theme.classic_colors().chevron)),
                    ),
                );
            }
            if self.keyboard_focus.as_ref() == Some(&key)
                && self.arrow_focus == is_arrow
                && enabled
                && !closing
            {
                let inset = m.focus_inset;
                let ring = chrome.inset(Insets::symmetric(inset, inset));
                button = button.child(
                    self.place(ring, bounds)
                        .rounded(px((m.control_radius - inset).max(0.)))
                        .border(px(m.focus_width))
                        .border_color(ink(colors.focus_ink(fill(base).unwrap_or(colors.body)))),
                );
            }
            group = group.child(
                Control::new(button, enabled && !closing)
                    .clipped(self.viewport_for(&key))
                    .snap_edges(),
            );
        }
        if let Some(color) = base.checked_edge {
            group = group.child(
                self.place(item.chrome, item.target)
                    .rounded(px(m.control_radius))
                    .border_1()
                    .border_color(ink(color)),
            );
        }
        if state.open {
            group = group.child(self.menu_anchor(cx));
        }
        Control::new(group, !closing && (source.enabled || expandable))
            .clipped(self.viewport_for(&key))
            .snap_edges()
    }

    fn wire_split_part(
        &self,
        mut button: Stateful<Div>,
        key: &Target,
        item: &ButtonBox,
        part: SplitPart,
        checked: Option<bool>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let is_arrow = part == SplitPart::Arrow;
        let node = &self.view.nodes[key];
        button = button.role(Role::Button);
        button = if is_arrow {
            button
                .accessibility_id(format!("{}/arrow", node.id))
                .aria_label(self.options.resources.arrow_label(&item.id, &node.name))
                .aria_expanded(self.open_menu_id() == Some(&item.id))
        } else {
            button
                .accessibility_id(node.id.clone())
                .aria_label(node.name.clone())
                .when_some(checked, |b, checked| {
                    b.aria_toggled(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                })
        };
        if let Some(handle) = self.part_handle(key, is_arrow) {
            button = self.bind_part(
                button.group("part").track_focus(handle),
                key.clone(),
                item.target,
                is_arrow,
                cx,
            );
        } else {
            button = button.on_a11y_action(Action::Click, |_, _, _| {});
        }
        if is_arrow {
            let target = key.clone();
            button = button.on_mouse_move(cx.listener(move |r, _, _, cx| {
                if r.press.as_ref().is_some_and(|p| {
                    p.button == crate::input::Press::Mouse && p.target.as_ref() == Some(&target)
                }) {
                    r.cancel_press(cx);
                }
            }));
        }
        button
    }
}

fn joined_chrome(outer: Rect, part: Rect, vertical: bool, arrow: bool) -> Rect {
    match (vertical, arrow) {
        (true, false) => Rect {
            height: part.top + part.height - outer.top,
            ..outer
        },
        (true, true) => Rect {
            top: part.top,
            height: outer.top + outer.height - part.top,
            ..outer
        },
        (false, false) => Rect {
            width: part.start + part.width - outer.start,
            ..outer
        },
        (false, true) => Rect {
            start: part.start,
            width: outer.start + outer.width - part.start,
            ..outer
        },
    }
}
