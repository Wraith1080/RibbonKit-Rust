use crate::{Ribbon, accessibility::Control, presentation::Node};
use gpui::{
    BoxShadow, Context, Div, Rgba, Role, Stateful, Toggled, Window, div, prelude::*, px, rgb, svg,
};
use ribbonkit_core::Target;
use ribbonkit_themes::{
    ButtonState, Direction, Font, Insets, Rect, Rgb,
    layout::{ButtonBox, GroupBox, HeaderBox, LauncherBox},
};

const LAUNCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" stroke="black" stroke-width="1.2" stroke-linecap="round" fill="none"><path d="M1 3.5V1h2.5M2.5 2.5 7 7M7 4.5V7H4.5"/></svg>"#;
const LAUNCH_RTL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" stroke="black" stroke-width="1.2" stroke-linecap="round" fill="none"><path d="M7 3.5V1H4.5M5.5 2.5 1 7M1 4.5V7h2.5"/></svg>"#;

pub(super) fn ink(Rgb(r, g, b): Rgb) -> Rgba {
    rgb(u32::from_be_bytes([0, r, g, b]))
}

pub(super) const DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 5.5"><path d="M1 1 4.5 4.5 8 1" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

fn focused_rect(
    ribbon: &Ribbon,
    group: &GroupBox,
    focused: Option<&Target>,
) -> Option<(Target, Rect)> {
    let key @ Target::Placement(id) = focused? else {
        return None;
    };
    let rect = group
        .items
        .iter()
        .find(|b| &b.id == id)
        .map(|b| {
            // A tall set can span multiple columns and exceed the viewport.
            if !b.radios.is_empty()
                && let Some(field) = ribbon
                    .session
                    .definition()
                    .resolve(id)
                    .and_then(|r| r.field)
                && let Some(active) = ribbon.active_radio(key, &field.id)
                && let Some(row) = b.radios.iter().find(|r| r.id == active)
            {
                return row.target;
            }
            b.target
        })
        .or_else(|| {
            group
                .launcher
                .as_ref()
                .filter(|l| &l.id == id)
                .map(|l| l.target)
        })?;
    Some((key.clone(), rect))
}

// Follow authored traversal order even when anchoring children to the right.
// Only the outer viewport width is determined by the parent during layout.
impl Ribbon {
    pub(super) fn place(&self, rect: Rect, parent: Rect) -> Div {
        let start = px(rect.start - parent.start);
        let element = div()
            .absolute()
            .top(px(rect.top - parent.top))
            .w(px(rect.width))
            .h(px(rect.height));
        match self.options.direction {
            Direction::Ltr => element.left(start),
            Direction::Rtl => element.right(start),
        }
    }

    fn label(&self, node: &Node, rect: Rect, parent: Rect, font: Font) -> Div {
        self.face_label(&node.face, rect, parent, font)
    }

    pub(super) fn face_label(
        &self,
        node: &crate::presentation::Face,
        rect: Rect,
        parent: Rect,
        font: Font,
    ) -> Div {
        self.place(rect, parent)
            .flex()
            .flex_col()
            .justify_center()
            .overflow_hidden()
            .font_family(font.family)
            .text_size(px(font.size))
            .line_height(px(node.line_height))
            .when(!node.wrapped, |label| label.whitespace_nowrap())
            .text_center()
            .child(node.display.clone())
    }

    pub(super) fn leaf(
        &self,
        target: &Target,
        bounds: Rect,
        parent: Rect,
        cx: &Context<Self>,
    ) -> Control {
        let node = &self.view.nodes[target];
        let role = match target {
            Target::Tab(_) => Role::Tab,
            Target::Placement(id) if self.session.check_state(id).is_some() => Role::CheckBox,
            Target::Placement(_) | Target::Group(_) => Role::Button,
            _ => unreachable!("only headers, openers and placements accept input"),
        };
        let handle = self.handles.get(target);
        let theme = &self.options.theme;
        let colors = theme.colors();
        // A closing popup reuses the measured faces only. Its controls have
        // no input listeners, focus handles or AccessKit identities.
        if self.transitions.closing() && !matches!(target, Target::Tab(_)) {
            let enabled = match target {
                Target::Placement(id) => self.session.placement_state(id),
                _ => self.session.state(target),
            }
            .is_ok_and(|s| s.enabled);
            return Control::new(
                self.place(bounds, parent)
                    .id(node.element.clone())
                    .opacity(theme.control_opacity(enabled))
                    .text_color(ink(colors.primary_text)),
                false,
            );
        }
        let enabled = handle.is_some();
        let (element, public) = if let Target::Group(id) = target {
            let name = self.options.ids.node("group-opener", id.as_str());
            (name.clone(), name)
        } else if role == Role::CheckBox {
            (
                format!("{}/check/{}", node.element, self.field_epoch).into(),
                node.id.clone(),
            )
        } else {
            (node.element.clone(), node.id.clone())
        };
        let mut button = self
            .place(bounds, parent)
            .id(element)
            .accessibility_id(public)
            .role(role)
            .aria_label(node.name.clone())
            .opacity(theme.control_opacity(enabled))
            .text_color(ink(colors.primary_text));
        match target {
            Target::Group(id) => {
                let open = self.open_group_id() == Some(id);
                button = button
                    .aria_toggled(if open { Toggled::True } else { Toggled::False })
                    .aria_expanded(open);
            }
            Target::Tab(id) => {
                let selected = Some(id) == self.session.selected_tab();
                button = button
                    .aria_selected(selected)
                    .when(selected, |b| b.text_color(ink(colors.selected_tab_text)));
            }
            Target::Placement(id) => {
                if self.dropdown(target) {
                    button = button.aria_expanded(self.open_menu_id() == Some(id));
                }
                if let Some(state) = self.session.check_state(id) {
                    button = button.aria_toggled(crate::options::toggled(state));
                } else if let Some(checked) = self.session.placement_state(id).unwrap().checked {
                    button = button.aria_toggled(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    });
                }
            }
            _ => unreachable!(),
        }
        if let Some(handle) = handle {
            button = self.bind(
                button.group(node.id.clone()).track_focus(handle),
                target.clone(),
                bounds,
                cx,
            );
        } else {
            // Absorb an in-flight Click after disable. GPUI would otherwise
            // synthesize a pointer click at the center of the unclipped box.
            // Control clears advertised actions on disabled nodes.
            button = button.on_a11y_action(gpui::accesskit::Action::Click, |_, _, _| {});
        }
        Control::new(button, enabled).clipped(self.viewport_for(target))
    }

    // An overlay follows the visible chrome, never changing layout or hit bounds.
    pub(super) fn outline(
        &self,
        mut leaf: Control,
        key: &Target,
        chrome: Rect,
        target: Rect,
        radius: f32,
    ) -> Control {
        if self.keyboard_focus.as_ref() == Some(key) && leaf.enabled {
            let theme = &self.options.theme;
            let m = theme.metrics();
            let colors = theme.colors();
            let surface = if matches!(key, Target::Tab(_)) {
                colors.tab_strip
            } else {
                colors
                    .button_layers(self.button_state(key))
                    .fill()
                    .unwrap_or(colors.body)
            };
            let inset = m.focus_inset;
            let ring = chrome.inset(Insets::symmetric(inset, inset));
            leaf.button = leaf.button.child(
                self.place(ring, target)
                    .rounded(px((radius - inset).max(0.)))
                    .border(px(m.focus_width))
                    .border_color(ink(colors.focus_ink(surface))),
            );
        }
        leaf
    }

    fn header(
        &self,
        index: usize,
        header: &HeaderBox,
        parent: Rect,
        cx: &Context<Self>,
    ) -> Control {
        let key = Target::Tab(header.id.clone());
        let node = &self.view.nodes[&key];
        let theme = &self.options.theme;
        let colors = theme.colors();
        let mut leaf = self.leaf(&key, header.target, parent, cx);
        leaf.button = leaf
            .button
            // AccessKit uses a zero-based child index and reads the total
            // from the parent. Its Windows adapter exposes one-based positions.
            .aria_position_in_set(index)
            .child(self.label(node, header.label, header.target, theme.metrics().font));
        if self.session.selected_tab() == Some(&header.id) {
            if self.transitions.marker().is_none() {
                let marker = self.view.layout.marker.unwrap();
                leaf.button = leaf.button.child(
                    self.place(marker, header.target)
                        .rounded(px(marker.height / 2.))
                        .bg(ink(colors.selected_tab_underline)),
                );
            }
        } else if leaf.enabled {
            let marker = header.hover_marker;
            let hover = ink(colors.hover_tab_underline);
            leaf.button = leaf.button.child(
                self.place(marker, header.target)
                    .rounded(px(marker.height / 2.))
                    .group_hover(node.id.clone(), move |s| s.bg(hover)),
            );
        }
        self.outline(
            leaf,
            &key,
            header.target,
            header.target,
            theme.metrics().control_radius,
        )
    }

    fn button_state(&self, key: &Target) -> ButtonState {
        let checked = match key {
            Target::Placement(id) => {
                self.session.placement_state(id).unwrap().checked == Some(true)
            }
            _ => false,
        };
        let pressed = matches!(key, Target::Placement(id) if self.open_menu_id()==Some(id))
            || matches!(key, Target::Group(id) if self.open_group_id() == Some(id))
            || self.keyboard_focus.as_ref() == Some(key)
                && self.press.as_ref().is_some_and(|a| {
                    a.target.as_ref() == Some(key) && a.button != crate::input::Press::Mouse
                });
        ButtonState {
            checked,
            pressed,
            hovered: false,
        }
    }

    pub(super) fn chrome(
        &self,
        key: &Target,
        rect: Rect,
        target: Rect,
        radius: f32,
    ) -> Stateful<Div> {
        let colors = self.options.theme.colors();
        let state = self.button_state(key);
        let fill = colors.button_layers(state).fill();
        // GPUI's group_active also responds to secondary buttons. Use the
        // armed primary route and the group's clipped hover area instead.
        let held = self.press.as_ref().is_some_and(|a| {
            a.target.as_ref() == Some(key) && a.button == crate::input::Press::Mouse
        });
        let hover = ink(if held { colors.pressed } else { colors.hover });
        let group = &self.view.nodes[key].id;
        self.place(rect, target)
            .id("chrome")
            .rounded(px(radius))
            .when_some(fill, |s, color| s.bg(ink(color)))
            .when(!state.pressed && self.handles.contains_key(key), |s| {
                s.group_hover(group.clone(), move |s| s.bg(hover))
            })
    }

    fn command(&self, item: &ButtonBox, parent: Rect, cx: &Context<Self>) -> Control {
        use ribbonkit_themes::layout::ItemParts;
        match item.parts {
            ItemParts::CheckBox => return self.option_check(item, parent, cx),
            ItemParts::RadioSet => return self.option_set(item, parent, cx),
            _ => {}
        }
        if matches!(
            item.parts,
            ribbonkit_themes::layout::ItemParts::Split { .. }
        ) {
            return self.split_button(item, parent, cx);
        }
        #[cfg(feature = "popup-proof")]
        if let Some(split) = self.proof_split(item, parent, cx) {
            return split;
        }
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let m = self.options.theme.metrics();
        let mut leaf = self.leaf(&key, item.target, parent, cx);
        leaf.button = leaf
            .button
            .child(self.chrome(&key, item.chrome, item.target, m.control_radius))
            .when_some(item.icon.zip(node.face.icon.as_ref()), |b, (rect, path)| {
                b.child(
                    self.place(rect, item.target).child(
                        svg().path(path.clone()).size_full().text_color(ink(self
                            .options
                            .theme
                            .colors()
                            .primary_text)),
                    ),
                )
            })
            .when_some(item.label, |b, rect| {
                b.child(self.label(node, rect, item.target, m.font))
            });
        if let ribbonkit_themes::layout::ItemParts::DropDown { chevron } = item.parts {
            leaf.button = leaf.button.child(
                self.place(chevron, item.target).child(
                    svg().data(DOWN).size_full().text_color(ink(self
                        .options
                        .theme
                        .classic_colors()
                        .chevron)),
                ),
            );
            if leaf.enabled && self.open_menu_id() == Some(&item.id) {
                leaf.button = leaf.button.child(self.menu_anchor(cx));
            }
        }
        self.outline(leaf, &key, item.chrome, item.target, m.control_radius)
    }

    fn launcher(&self, item: &LauncherBox, parent: Rect, cx: &Context<Self>) -> Control {
        let key = Target::Placement(item.id.clone());
        let theme = &self.options.theme;
        let glyph = if self.options.direction == Direction::Ltr {
            LAUNCH
        } else {
            LAUNCH_RTL
        };
        let mut leaf = self.leaf(&key, item.target, parent, cx);
        leaf.button = leaf
            .button
            .flex()
            .items_center()
            .justify_center()
            .child(self.chrome(
                &key,
                item.target,
                item.target,
                theme.metrics().launcher_radius,
            ))
            .child(
                svg()
                    .data(glyph)
                    .size(px(theme.metrics().launcher_glyph_size))
                    .relative()
                    .top(px(theme.metrics().launcher_glyph_offset_y))
                    .text_color(ink(theme.colors().secondary_text)),
            );
        self.outline(
            leaf,
            &key,
            item.target,
            item.target,
            theme.metrics().launcher_radius,
        )
    }

    fn contents<E: ParentElement + FluentBuilder>(
        &self,
        container: E,
        group: &GroupBox,
        enabled: bool,
        cx: &Context<Self>,
    ) -> E {
        let node = &self.view.nodes[&Target::Group(group.id.clone())];
        let theme = &self.options.theme;
        container
            .children(group.items.iter().filter_map(|b| b.divider).map(|line| {
                self.place(line, group.bounds)
                    .bg(ink(theme.colors().group_separator))
            }))
            .children(
                group
                    .items
                    .iter()
                    .map(|b| self.command(b, group.bounds, cx)),
            )
            .child(
                self.label(
                    node,
                    group.caption,
                    group.bounds,
                    theme.metrics().caption_font,
                )
                .text_color(ink(theme.colors().secondary_text))
                .opacity(theme.control_opacity(enabled)),
            )
            .when_some(group.launcher.as_ref(), |g, l| {
                g.child(self.launcher(l, group.bounds, cx))
            })
    }

    fn collapsed_button(
        &self,
        group: &GroupBox,
        b: &ribbonkit_themes::layout::OpenerBox,
        cx: &Context<Self>,
    ) -> Control {
        let key = Target::Group(group.id.clone());
        let node = self.view.nodes[&key].opener.as_ref().unwrap();
        let theme = &self.options.theme;
        let m = theme.metrics();
        let colors = theme.classic_colors();
        let mut leaf = self.leaf(&key, b.target, group.bounds, cx);
        let arrow = b.chevron;
        let ink_box = Rect::new(
            arrow.start - 1.,
            arrow.top - 1.,
            arrow.width + 2.,
            arrow.height + 2.,
        );
        leaf.button = leaf
            .button
            .text_color(ink(colors.opener_text))
            .child(self.chrome(&key, b.chrome, b.target, m.control_radius))
            .when_some(b.icon.zip(node.icon.as_ref()), |d, (rect, path)| {
                d.child(
                    self.place(rect, b.target).child(
                        svg()
                            .path(path.clone())
                            .size_full()
                            .text_color(ink(colors.opener_text)),
                    ),
                )
            })
            .child(self.face_label(node, b.label, b.target, m.font))
            .child(
                self.place(ink_box, b.target)
                    .child(svg().data(DOWN).size_full().text_color(ink(colors.chevron))),
            );
        self.outline(leaf, &key, b.chrome, b.target, m.control_radius)
    }

    fn group(&self, group: &GroupBox, panel: Rect, enabled: bool, cx: &Context<Self>) -> Control {
        let key = Target::Group(group.id.clone());
        let node = &self.view.nodes[&key];
        let enabled = enabled && self.session.state(&key).unwrap().enabled;
        let button = self.place(group.bounds, panel).id(node.id.clone()).when(
            !self.transitions.closing(),
            |b| {
                b.accessibility_id(node.id.clone())
                    .role(Role::Group)
                    .aria_label(node.name.clone())
            },
        );
        let button = if let Some(b) = self.opener(&group.id) {
            button.child(self.collapsed_button(group, b, cx))
        } else {
            self.contents(button, group, enabled, cx)
        };
        Control::new(button, enabled).clipped(&self.body)
    }

    pub(super) fn flyout_surface(&self) -> Div {
        let m = self.options.theme.metrics().flyout;
        let shadow = m.shadow;
        div()
            .relative()
            .size_full()
            .occlude()
            .bg(ink(self.options.theme.classic_colors().flyout))
            .rounded(px(m.radius))
            .shadow(vec![BoxShadow {
                color: gpui::black().opacity(shadow.opacity),
                offset: gpui::point(px(0.), px(shadow.offset_y)),
                blur_radius: px(shadow.blur_radius / 3.),
                spread_radius: px(0.),
                inset: false,
            }])
    }

    pub(super) fn flyout_panel(&self, focused: Option<&Target>, cx: &Context<Self>) -> Control {
        let f = self.groups.open.as_ref().unwrap();
        let group = &f.content;
        let key = Target::Group(f.id.clone());
        let name = &self.view.nodes[&key].name;
        let public = self.options.ids.node("flyout", f.id.as_str());
        let colors = self.options.theme.classic_colors();
        let m = self.options.theme.metrics().flyout;
        let epoch = f.epoch;
        let reveal = focused_rect(self, group, focused);
        let content = f.scroll.viewport(
            self.contents(div(), group, true, cx),
            group.bounds,
            group.bounds,
            reveal,
            self,
            cx,
        );
        let panel = self
            .flyout_surface()
            .id(format!("{public}/{epoch}"))
            .accessibility_id(public)
            .role(Role::Group)
            .aria_label(name.clone())
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(m.radius))
                    .border(px(m.border))
                    .border_color(ink(colors.flyout_border)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(m.padding.start + m.border))
                    .right(px(m.padding.end + m.border))
                    .top(px(m.padding.top + m.border))
                    .bottom(px(m.padding.bottom + m.border))
                    .child(content),
            );
        let mut result = Control::new(panel, true);
        result.language = self.options.resources.language();
        result
    }

    // Paint underneath both viewports. The shadow can cross the seam at
    // the strip without dimming its text and active marker.
    fn body_card(&self, card: Rect) -> Div {
        let theme = &self.options.theme;
        let colors = theme.colors();
        let m = theme.metrics();
        let shadow = m.body_shadow;
        div()
            .absolute()
            .top(px(card.top))
            .left(px(m.body_margin.start))
            .right(px(m.body_margin.end))
            .h(px(card.height))
            .bg(ink(colors.body))
            .rounded(px(m.body_radius))
            .shadow(vec![BoxShadow {
                color: gpui::black().opacity(shadow.opacity),
                offset: gpui::point(px(0.), px(shadow.offset_y)),
                // GPUI's shader takes sigma. Approximate the theme's visible
                // blur radius with three standard deviations.
                blur_radius: px(shadow.blur_radius / 3.),
                spread_radius: px(0.),
                inset: false,
            }])
            .border(px(m.body_border))
            .border_color(ink(colors.body_border))
    }

    fn panel(
        &self,
        id: &gpui::SharedString,
        focused: Option<&Target>,
        height: f32,
        cx: &Context<Self>,
    ) -> Control {
        let theme = &self.options.theme;
        let layout = &self.view.layout;
        let colors = theme.colors();
        let m = theme.metrics();
        let tab = Target::Tab(self.session.selected_tab().unwrap().clone());
        let enabled = self.session.state(&tab).unwrap().enabled;
        let parent = Rect::new(
            0.,
            layout.strip.height - self.transitions.popup_y(),
            layout.body.width,
            height,
        );
        let frame = m.frame(layout, layout.body.width);
        let button = div()
            .id(id.clone())
            .when(!self.transitions.closing(), |b| {
                b.accessibility_id(id.clone())
                    .role(Role::TabPanel)
                    .aria_label(self.view.nodes[&tab].name.clone())
            })
            .relative()
            .flex_none()
            .w_full()
            .h(px(height))
            .overflow_hidden();
        let mut content = div();
        let mut reveal = None;
        for group in &layout.groups {
            if let Some(opener) = self.opener(&group.id) {
                let key = Target::Group(group.id.clone());
                if focused == Some(&key) || self.open_group_id() == Some(&group.id) {
                    reveal = Some((key, opener.target));
                }
            }
            if let Some(item) = focused_rect(self, group, focused) {
                reveal = Some(item);
            }
            content = content
                .child(self.group(group, frame.row, enabled, cx))
                .child(
                    self.place(group.separator, frame.row)
                        .bg(ink(colors.group_separator)),
                );
        }
        Control::new(
            button.child(
                self.body
                    .viewport(content, frame.row, parent, reveal, self, cx)
                    .h(px((frame.row.height + height - layout.body.height).max(0.))),
            ),
            enabled,
        )
    }

    pub(super) fn temporary_panel(
        &self,
        bounds: gpui::Bounds<gpui::Pixels>,
        focused: Option<&Target>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let epoch = self.temporary_epoch();
        let layout = &self.view.layout;
        let m = self.options.theme.metrics();
        let height = f32::from(bounds.size.height);
        let mut card = m.frame(layout, layout.body.width).card;
        card.top += self.transitions.popup_y() - layout.strip.height;
        card.height = (card.height + height - layout.body.height).max(0.);
        let id = self.view.panel.as_ref().unwrap();
        let mut panel = self.panel(id, focused, height, cx);
        panel.language = self.options.resources.language();
        let owner = cx.weak_entity();
        let focus = focused.cloned();
        let surface = div()
            .id(format!("{id}/temporary/{}", epoch.unwrap_or_default()))
            .relative()
            .size_full()
            .when(self.transitions.popup_y() != 0., |d| d.overflow_hidden())
            .child(self.body_card(card))
            .child(panel);
        if epoch.is_none() {
            return surface;
        };
        surface.occlude().when(self.groups.open.is_some(), |d| {
            d.child(
                gpui::canvas(
                    move |_, w, a| crate::fitting::defer_flyout(&owner, focus.as_ref(), w, a),
                    |_, _, _, _| {},
                )
                .absolute(),
            )
        })
    }

    fn minimize_button(&self, handle: &gpui::FocusHandle, cx: &Context<Self>) -> Control {
        const UP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 5.5"><path d="M1 4.5 4.5 1 8 4.5" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
        let mini = self.is_minimized();
        let options = &self.options;
        let c = options.theme.colors();
        let m = options.theme.metrics();
        let size = m.minimize_button();
        let margin = m.minimize_margin();
        let top = (self.view.layout.strip.height - size.height + margin.top - margin.bottom) / 2.;
        let button = div()
            .id(options.ids.minimize.clone())
            .accessibility_id(options.ids.minimize.clone())
            .role(Role::Button)
            .aria_label(options.resources.minimize_label(mini))
            .aria_toggled(if mini { Toggled::True } else { Toggled::False })
            .track_focus(handle)
            .absolute()
            .top(px(top.max(0.)))
            .when(options.direction == Direction::Rtl, |d| {
                d.left(px(margin.end))
            })
            .when(options.direction == Direction::Ltr, |d| {
                d.right(px(margin.end))
            })
            .w(px(size.width))
            .h(px(size.height))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(m.control_radius))
            .hover(move |s| s.bg(ink(c.hover)))
            .when(
                self.press.as_ref().is_some_and(|a| a.target.is_none()),
                |d| d.bg(ink(c.pressed)),
            )
            .focus_visible(move |s| {
                s.border(px(m.focus_width))
                    .border_color(ink(c.focus_ink(c.tab_strip)))
            })
            .child(
                svg()
                    .data(if mini { DOWN } else { UP })
                    .w(px(9.))
                    .h(px(5.5))
                    .text_color(ink(c.primary_text)),
            );
        Control::new(self.bind_minimize(button, cx), true)
    }
}

impl Render for Ribbon {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_scale(window, cx);
        if let Some(stats) = &mut self.cache.stats {
            stats.renders += 1;
            stats.last_render = Some(std::time::Instant::now());
        }
        if self.open_menu_id().is_some() && !self.surfaces.focused(window) {
            self.dismiss_menu(false, window, cx);
            if self.focused_target(window).is_none() {
                self.close_flyout(false, window, cx);
            }
        }
        let focused = self.focused_target(window);
        if self.is_temporary_body_open()
            && !self.surfaces.focused(window)
            && focused.is_none()
            && !self
                .groups
                .open
                .as_ref()
                .is_some_and(|f| f.owns_extra_focus(window))
            && !self
                .minimize
                .toggle
                .as_ref()
                .is_some_and(|h| h.is_focused(window))
        {
            self.dismiss_temporary(false, window, cx);
        }
        self.prepare_motion(window, cx);
        self.set_keyboard_focus(focused.as_ref(), window);
        if self.view.inline.is_some() || self.is_minimized() {
            return crate::fitting::FittedRibbon {
                ribbon: cx.weak_entity(),
                height: px(self.dock_height()),
                focused,
            }
            .into_any_element();
        }
        self.tree(focused.as_ref(), cx).into_any_element()
    }
}

impl Ribbon {
    pub(super) fn tree(&mut self, focused: Option<&Target>, cx: &Context<Self>) -> Control {
        let options = &self.options;
        let layout = &self.view.layout;
        let colors = options.theme.colors();
        let parent = Rect::new(0., 0., layout.strip.width, layout.strip.height);
        let frame = options.theme.metrics().frame(layout, layout.strip.width);
        let toggle = self
            .minimize
            .toggle
            .as_ref()
            .filter(|_| !layout.headers.is_empty());
        let reserve = toggle.map_or(0., |_| {
            let m = options.theme.metrics();
            m.minimize_button().width + m.minimize_margin().end
        });
        let header = self
            .header_anchor
            .update(focused, self.session.selected_tab(), &self.strip);
        let reveal = layout
            .headers
            .iter()
            .find(|h| Some(&h.id) == header)
            .map(|h| (Target::Tab(h.id.clone()), h.target));
        let mut content = div().children(
            layout
                .headers
                .iter()
                .enumerate()
                .map(|(i, h)| self.header(i, h, frame.strip, cx)),
        );
        if self.transitions.marker().is_some() {
            // Paint above the hover bars in the moving subtree. The strip has
            // already applied the scroll offset, direction and stationary mask.
            let owner = cx.weak_entity();
            let rtl = options.direction == Direction::Rtl;
            let color = ink(colors.selected_tab_underline);
            content = content.child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        let entity = owner.upgrade()?;
                        let r = entity.read(cx);
                        let marker = r.transitions.marker().or(r.view.layout.marker)?;
                        let start = px(marker.start - frame.strip.start);
                        let x = if rtl {
                            bounds.right() - start - px(marker.width)
                        } else {
                            bounds.left() + start
                        };
                        Some(gpui::Bounds::new(
                            gpui::point(x, bounds.top() + px(marker.top - frame.strip.top)),
                            gpui::size(px(marker.width), px(marker.height)),
                        ))
                    },
                    move |_, rect, w, _| {
                        if let Some(rect) = rect {
                            w.paint_quad(
                                gpui::fill(rect, color).corner_radii(rect.size.height / 2.),
                            );
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
        }
        let strip: Stateful<Div> = div()
            .id(options.ids.strip.clone())
            .accessibility_id(options.ids.strip.clone())
            .role(Role::TabList)
            .aria_orientation(gpui::accesskit::Orientation::Horizontal)
            .aria_size_of_set(layout.headers.len())
            .when_some(options.resources.tab_list_name.clone(), |list, name| {
                list.aria_label(name)
            })
            .relative()
            .flex_none()
            .when(reserve == 0., |d| d.w_full())
            .when(reserve > 0., |d| {
                if options.direction == Direction::Rtl {
                    d.ml(px(reserve))
                } else {
                    d.mr(px(reserve))
                }
            })
            .h(px(layout.strip.height))
            .overflow_hidden()
            .child(
                self.strip
                    .viewport(content, frame.strip, parent, reveal, self, cx),
            );
        let mut strip = Control::new(strip, true);
        strip.required = layout.marker.is_some();
        let root = div()
            .id(options.ids.root.clone())
            .accessibility_id(options.ids.root.clone())
            .role(Role::Pane)
            .on_modifiers_changed(
                cx.listener(|r, event: &gpui::ModifiersChangedEvent, _, cx| {
                    if event.modifiers.modified()
                        && r.press
                            .as_ref()
                            .is_some_and(|a| a.button != crate::input::Press::Mouse)
                    {
                        r.cancel_press(cx);
                    }
                }),
            )
            // Leaf click pairing runs first. A remaining arm means GPUI
            // rejected the release (different key, modifiers or lost focus).
            .on_key_up(cx.listener(|r, event: &gpui::KeyUpEvent, _, cx| {
                if r.press
                    .as_ref()
                    .is_some_and(|a| a.button != crate::input::Press::Mouse)
                {
                    r.cancel_press(cx);
                }
                if !event.keystroke.modifiers.modified()
                    && matches!(event.keystroke.key.as_str(), "enter" | "space")
                {
                    cx.stop_propagation();
                }
            }))
            .aria_label(options.name.clone())
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h(px(self.dock_height()))
            .bg(ink(colors.surround))
            .when(colors.tab_strip != colors.surround, |root| {
                root.child(
                    div()
                        .absolute()
                        .top_0()
                        .w_full()
                        .h(px(layout.strip.height))
                        .bg(ink(colors.tab_strip)),
                )
            })
            .when(!self.is_minimized() && self.view.panel.is_some(), |root| {
                root.child(self.body_card(frame.card))
            })
            .child(strip)
            .when_some(toggle, |root, handle| {
                root.child(self.minimize_button(handle, cx))
            })
            .when_some(
                self.view.panel.as_ref().filter(|_| !self.is_minimized()),
                |root, id| root.child(self.panel(id, focused, layout.body.height, cx)),
            );
        let mut root = Control::new(root, true);
        root.language = options.resources.language();
        root
    }
}
