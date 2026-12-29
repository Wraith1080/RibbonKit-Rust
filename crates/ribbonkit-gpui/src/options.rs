//! Check and radio faces. Only the active radio tracks the set's focus handle.
use crate::{Ribbon, accessibility::Control, presentation::Face, view::ink};
use gpui::{Context, Div, Role, SharedString, Stateful, Toggled, prelude::*, px, svg};
use ribbonkit_core::{CheckState, ItemId, PlacementRef, Target};
use ribbonkit_themes::{Rect, Size, layout::ItemBox};

const CHECK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14"><path d="M3 7 L6 10 L11 4" stroke="black" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" fill="none"/></svg>"#;

pub(super) fn toggled(state: CheckState) -> Toggled {
    match state {
        CheckState::On => Toggled::True,
        CheckState::Off => Toggled::False,
        CheckState::Mixed => Toggled::Mixed,
    }
}

struct Row<'a> {
    target: Rect,
    indicator: Rect,
    label: Rect,
    face: &'a Face,
    member: Option<&'a ItemId>,
    group: SharedString,
    state: CheckState,
    active: bool,
}

impl Ribbon {
    pub(super) fn radio_eligible(&self, key: &Target, member: &ItemId) -> bool {
        let Target::Placement(id) = key else {
            return false;
        };
        let Some(route) = self.session.definition().resolve(id) else {
            return false;
        };
        let PlacementRef::Item(item) = route.placement else {
            return false;
        };
        let ribbonkit_core::Control::RadioSet(field) = &item.control else {
            return false;
        };
        self.session
            .state(&Target::Choice(field.clone(), member.clone()))
            .is_ok_and(|s| s.visible && s.enabled)
    }

    pub(super) fn active_radio(
        &self,
        key: &Target,
        field: &ribbonkit_core::FieldId,
    ) -> Option<ItemId> {
        self.radio_focus
            .as_ref()
            .filter(|(target, id)| target == key && self.radio_eligible(key, id))
            .map(|(_, id)| id.clone())
            .or_else(|| self.session.radio_entry(field))
    }

    fn draw_option(&self, mut control: Control, key: &Target, row: Row<'_>) -> Control {
        let theme = &self.options.theme;
        let metrics = theme.metrics();
        let m = metrics.input();
        let colors = theme.colors();
        let input = theme.input_colors();
        let selected = row.state != CheckState::Off;
        let radio = row.member.is_some();
        let radius = if radio { m.indicator / 2. } else { m.radius };
        let focused = control.enabled && row.active && self.keyboard_focus.as_ref() == Some(key);
        let pressed = self
            .press
            .as_ref()
            .is_some_and(|p| p.target.as_ref() == Some(key) && p.member.as_ref() == row.member);
        let glyph = ink(colors.focus_ink(colors.accent));
        let background = if selected {
            colors.accent
        } else {
            input.surface
        };
        let border = if selected {
            colors.accent
        } else {
            colors.secondary_text
        };
        let mark = if radio {
            Size::new(m.radio_dot, m.radio_dot)
        } else {
            m.mixed_bar
        };
        let ring = row
            .indicator
            .centered(Size::new(m.focus_outline, m.focus_outline));
        let button = control
            .button
            .rounded(px(metrics.control_radius))
            .when(pressed, |b| b.bg(ink(colors.pressed)))
            .when(control.enabled && !pressed, |b| {
                b.hover(|b| b.bg(ink(colors.hover)))
            })
            .when(focused, |b| {
                b.child(
                    self.place(ring, row.target)
                        .rounded(px(radius + (m.focus_outline - m.indicator) / 2.))
                        .border(px(m.border))
                        .border_color(ink(input.focus_border)),
                )
            })
            .child(
                self.place(row.indicator, row.target)
                    .rounded(px(radius))
                    .bg(ink(background))
                    .border(px(m.border))
                    .border_color(ink(border))
                    .when(control.enabled && !selected, |b| {
                        b.group_hover(row.group, |s| s.border_color(ink(colors.accent)))
                    }),
            )
            .when(selected, |b| {
                if radio || row.state == CheckState::Mixed {
                    b.child(
                        self.place(row.indicator.centered(mark), row.target)
                            .rounded(px(mark.height / 2.))
                            .bg(glyph),
                    )
                } else {
                    b.child(
                        self.place(row.indicator, row.target)
                            .child(svg().data(CHECK).size_full().text_color(glyph)),
                    )
                }
            })
            .child(self.face_label(row.face, row.label, row.target, metrics.font));
        control.button = button;
        control
    }

    pub(super) fn option_check(&self, item: &ItemBox, parent: Rect, cx: &Context<Self>) -> Control {
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let leaf = self.leaf(&key, item.target, parent, cx);
        self.draw_option(
            leaf,
            &key,
            Row {
                target: item.target,
                indicator: item.icon.unwrap(),
                label: item.label.unwrap(),
                face: &node.face,
                member: None,
                group: node.id.clone(),
                state: self.session.check_state(&item.id).unwrap(),
                active: true,
            },
        )
    }

    pub(super) fn option_set(&self, item: &ItemBox, parent: Rect, cx: &Context<Self>) -> Control {
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let field = &self
            .session
            .definition()
            .resolve(&item.id)
            .unwrap()
            .field
            .unwrap()
            .id;
        let active = self.active_radio(&key, field);
        let selected = self.session.selected_item(field);
        let theme = &self.options.theme;
        let live = !self.transitions.closing();
        let handle = self.handles.get(&key).filter(|_| live);
        let group = self
            .place(item.target, parent)
            .id(format!("{}/{}", node.id, self.field_epoch))
            .when(live, |b| {
                b.accessibility_id(node.id.clone())
                    .role(Role::RadioGroup)
                    .aria_label(node.name.clone())
            })
            .children(item.radios.iter().map(|radio| {
                let choice = Target::Choice(field.clone(), radio.id.clone());
                let label = &self.view.nodes[&choice];
                let public = self.options.ids.radio(item.id.as_str(), radio.id.as_str());
                let enabled = handle.is_some() && self.session.state(&choice).unwrap().enabled;
                let current = active.as_ref() == Some(&radio.id);
                let state = if selected == Some(&radio.id) {
                    CheckState::On
                } else {
                    CheckState::Off
                };
                let mut button: Stateful<Div> = self
                    .place(radio.target, item.target)
                    .id(label.id.clone())
                    // Windows reads Toggled for SelectionItem, but Selected for
                    // the parent's GetSelection. Publish both from the same value.
                    .when(live, |b| {
                        b.accessibility_id(public.clone())
                            .role(Role::RadioButton)
                            .aria_label(label.name.clone())
                            .aria_toggled(toggled(state))
                            .aria_selected(state == CheckState::On)
                    })
                    .text_color(ink(theme.colors().primary_text))
                    .opacity(theme.control_opacity(enabled || !live));
                if let Some(handle) = handle.filter(|_| enabled) {
                    button = self.bind_option(
                        button
                            .group(public.clone())
                            .when(current, |b| b.track_focus(handle)),
                        key.clone(),
                        radio.target,
                        false,
                        Some(radio.id.clone()),
                        cx,
                    );
                } else if live {
                    button = button.on_a11y_action(gpui::accesskit::Action::Click, |_, _, _| {});
                }
                let control = Control::new(button, enabled).clipped(self.viewport_for(&key));
                self.draw_option(
                    control,
                    &key,
                    Row {
                        target: radio.target,
                        indicator: radio.indicator,
                        label: radio.label,
                        face: &label.face,
                        member: Some(&radio.id),
                        group: public,
                        state,
                        active: current,
                    },
                )
            }));
        let mut control = Control::new(group, handle.is_some()).clipped(self.viewport_for(&key));
        control.required = matches!(&self.session.definition().field(field).unwrap().kind,ribbonkit_core::FieldKind::Choice(c) if !c.allow_empty);
        control
    }
}
