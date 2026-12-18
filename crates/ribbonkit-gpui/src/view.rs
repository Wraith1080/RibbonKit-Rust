use crate::{Ribbon, accessibility::Control, presentation::Node};
use gpui::{Context, Div, Rgba, Role, Stateful, Toggled, Window, div, prelude::*, px, rgb, svg};
use ribbonkit_core::{Input, Target};
use ribbonkit_themes::{
    ButtonState, Direction, Font, Rect, Rgb,
    layout::{ButtonBox, GroupBox, HeaderBox, LauncherBox},
};

const LAUNCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" stroke="black" stroke-width="1.4" fill="none"><path d="M2 10V2h8M5 5l7 7m-5 0h5V7"/></svg>"#;
const LAUNCH_RTL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" stroke="black" stroke-width="1.4" fill="none"><path d="M12 10V2H4M9 5l-7 7m5 0H2V7"/></svg>"#;

fn ink(Rgb(r, g, b): Rgb) -> Rgba {
    rgb(u32::from_be_bytes([0, r, g, b]))
}

// Follow authored traversal order even when anchoring children to the right.
// Only the outer viewport width is determined by the parent during layout.
impl Ribbon {
    fn place(&self, rect: Rect, parent: Rect) -> Div {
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

    fn leaf(&self, target: &Target, bounds: Rect, parent: Rect, cx: &Context<Self>) -> Control {
        let node = &self.view.nodes[target];
        let (role, input) = match target {
            Target::Tab(id) => (Role::Tab, Input::SelectTab(id.clone())),
            Target::Placement(id) => (Role::Button, Input::Activate(id.clone())),
            _ => unreachable!("only headers and placements accept input"),
        };
        let handle = self.handles.get(target);
        let theme = &self.options.theme;
        let colors = theme.colors();
        let enabled = handle.is_some();
        let mut button = self
            .place(bounds, parent)
            .id(node.id.clone())
            .accessibility_id(node.id.clone())
            .role(role)
            .aria_label(node.name.clone())
            .opacity(theme.control_opacity(enabled))
            .text_color(ink(colors.primary_text));
        let mut surface = colors.body;
        match target {
            Target::Tab(id) => {
                surface = colors.tab_strip;
                let selected = Some(id) == self.session.selected_tab();
                button = button
                    .aria_selected(selected)
                    .when(selected, |b| b.text_color(ink(colors.selected_tab_text)));
            }
            Target::Placement(id) => {
                if let Some(checked) = self.session.placement_state(id).unwrap().checked {
                    button = button.aria_toggled(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    });
                    if checked {
                        surface = colors.checked;
                    }
                }
            }
            _ => unreachable!(),
        }
        if let Some(handle) = handle {
            let focus = ink(colors.focus_ink(surface));
            button = self.bind(
                button
                    .group(node.id.clone())
                    .track_focus(handle)
                    .focus_visible(move |s| s.border_1().border_color(focus)),
                input,
                cx,
            );
        }
        Control {
            button,
            enabled,
            required: false,
        }
    }

    fn header(&self, header: &HeaderBox, cx: &Context<Self>) -> Control {
        let key = Target::Tab(header.id.clone());
        let node = &self.view.nodes[&key];
        let theme = &self.options.theme;
        let colors = theme.colors();
        let mut leaf = self.leaf(&key, header.target, Rect::default(), cx);
        leaf.button =
            leaf.button
                .child(self.label(node, header.label, header.target, theme.metrics().font));
        if self.session.selected_tab() == Some(&header.id) {
            let marker = self.view.layout.marker.unwrap();
            leaf.button = leaf.button.child(
                self.place(marker, header.target)
                    .rounded(px(marker.height / 2.))
                    .bg(ink(colors.selected_tab_underline)),
            );
        } else if leaf.enabled {
            let marker = header.hover_marker;
            let hover = ink(colors.hover_tab_underline);
            leaf.button = leaf.button.child(
                self.place(marker, header.target)
                    .rounded(px(marker.height / 2.))
                    .group_hover(node.id.clone(), move |s| s.bg(hover)),
            );
        }
        leaf
    }

    fn chrome(&self, key: &Target, rect: Rect, target: Rect, radius: f32) -> Stateful<Div> {
        let colors = self.options.theme.colors();
        let checked = match key {
            Target::Placement(id) => {
                self.session.placement_state(id).unwrap().checked == Some(true)
            }
            _ => false,
        };
        let layers = colors.button_layers(ButtonState {
            checked,
            hovered: true,
            pressed: true,
        });
        let group = &self.view.nodes[key].id;
        self.place(rect, target)
            .id("chrome")
            .rounded(px(radius))
            .when_some(layers.check, |s, color| s.bg(ink(color)))
            .when(self.handles.contains_key(key), |s| {
                s.group_hover(group.clone(), move |s| s.bg(ink(layers.hover.unwrap())))
                    .group_active(group.clone(), move |s| s.bg(ink(layers.press.unwrap())))
            })
    }

    fn command(&self, item: &ButtonBox, parent: Rect, cx: &Context<Self>) -> Control {
        let key = Target::Placement(item.id.clone());
        let node = &self.view.nodes[&key];
        let m = self.options.theme.metrics();
        let mut leaf = self.leaf(&key, item.target, parent, cx);
        leaf.button = leaf
            .button
            .child(self.chrome(&key, item.chrome, item.target, m.control_radius))
            .when_some(item.icon.zip(node.icon.as_ref()), |b, (rect, path)| {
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
        leaf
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
                    .size(px(item.target.height))
                    .text_color(ink(theme.colors().secondary_text)),
            );
        leaf
    }

    fn group(&self, group: &GroupBox, panel: Rect, enabled: bool, cx: &Context<Self>) -> Control {
        let key = Target::Group(group.id.clone());
        let node = &self.view.nodes[&key];
        let theme = &self.options.theme;
        let enabled = enabled && self.session.state(&key).unwrap().enabled;
        let button = self
            .place(group.bounds, panel)
            .id(node.id.clone())
            .accessibility_id(node.id.clone())
            .role(Role::Group)
            .aria_label(node.name.clone())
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
            });
        Control {
            button,
            enabled,
            required: false,
        }
    }

    fn panel(&self, id: &gpui::SharedString, cx: &Context<Self>) -> Control {
        let theme = &self.options.theme;
        let layout = &self.view.layout;
        let colors = theme.colors();
        let m = theme.metrics();
        let tab = Target::Tab(self.session.selected_tab().unwrap().clone());
        let enabled = self.session.state(&tab).unwrap().enabled;
        let parent = Rect::new(
            0.,
            layout.strip.height,
            layout.body.width,
            layout.body.height,
        );
        let card = m.frame(layout, layout.body.width).card;
        let mut button = div()
            .id(id.clone())
            .accessibility_id(id.clone())
            .role(Role::TabPanel)
            .aria_label(self.view.nodes[&tab].name.clone())
            .relative()
            .flex_none()
            .w_full()
            .h(px(layout.body.height))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top(px(card.top - parent.top))
                    .left(px(m.body_margin.start))
                    .right(px(m.body_margin.end))
                    .h(px(card.height))
                    .bg(ink(colors.body))
                    .rounded(px(m.body_radius))
                    .border(px(m.body_border))
                    .border_color(ink(colors.body_border)),
            );
        for group in &layout.groups {
            button = button.child(self.group(group, parent, enabled, cx)).child(
                self.place(group.separator, parent)
                    .bg(ink(colors.group_separator)),
            );
        }
        Control {
            button,
            enabled,
            required: false,
        }
    }
}

impl Render for Ribbon {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_scale(window);
        let options = &self.options;
        let layout = &self.view.layout;
        let colors = options.theme.colors();
        let strip: Stateful<Div> = div()
            .id(options.ids.strip.clone())
            .accessibility_id(options.ids.strip.clone())
            .role(Role::TabList)
            .relative()
            .flex_none()
            .w_full()
            .h(px(layout.strip.height))
            .bg(ink(colors.tab_strip))
            .overflow_hidden()
            .children(layout.headers.iter().map(|header| self.header(header, cx)));
        div()
            .id(options.ids.root.clone())
            .accessibility_id(options.ids.root.clone())
            .role(Role::Pane)
            .aria_label(options.name.clone())
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h(px(layout.height()))
            .bg(ink(colors.surround))
            .child(Control {
                button: strip,
                enabled: true,
                required: layout.marker.is_some(),
            })
            .when_some(self.view.panel.as_ref(), |root, id| {
                root.child(self.panel(id, cx))
            })
    }
}
