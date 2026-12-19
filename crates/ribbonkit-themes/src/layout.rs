//! Fixed classic ribbon layout. The renderer supplies text and icon availability.
//! The result contains only typed identities and logical rectangles. Cache it
//! across paint changes, window resizes and direction changes.

use crate::{ControlSize, Font, Insets, Metrics, Rect, Size};
use ribbonkit_core::{
    Group, GroupId, GroupLayout, Label, Placement, PlacementId, RibbonSession, TabId, Target,
    layout::columns,
};
use std::fmt;

/// Measure localized text with the same shaper and font used for drawing.
/// For a wrapped label return the extent of the final, ellipsized lines.
/// Keep the full localized name separately for accessibility.
pub trait Measure {
    fn text(&mut self, request: TextRequest<'_>) -> Size;

    /// True if the host resolved a usable icon, including Large's normal fallback.
    /// False selects a text-only layout even for an authored Small placement.
    fn has_icon(&mut self, item: &Placement) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub struct TextRequest<'a> {
    pub target: &'a Target,
    pub label: &'a Label,
    pub font: Font,
    /// Maximum width and height for wrapped Large text. None means a single line.
    pub wrap: Option<Size>,
}

impl TextRequest<'_> {
    /// Number of whole lines that fit, using the host's measured line height.
    pub fn line_limit(&self, line_height: f32) -> usize {
        if !line_height.is_finite() || line_height <= 0. {
            return 0;
        }
        self.wrap
            .map_or(1, |limit| (limit.height / line_height).floor() as usize)
    }

    fn measure(self, host: &mut impl Measure) -> Result<Size, LayoutError> {
        let size = host.text(self);
        if !size.width.is_finite()
            || !size.height.is_finite()
            || size.width < 0.
            || size.height < 0.
        {
            return Err(LayoutError::InvalidTextSize(self.target.clone()));
        }
        Ok(match self.wrap {
            Some(limit) => Size::new(size.width.min(limit.width), size.height.min(limit.height)),
            None => size,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    InvalidTextSize(Target),
    Overflow,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTextSize(target) => write!(f, "invalid text measurement for {target:?}"),
            Self::Overflow => write!(f, "ribbon exceeds the logical coordinate range"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// All boxes use the same ribbon origin. Map each start coordinate with
/// [Rect::left] at the actual host width. Apply viewport offsets separately.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RibbonLayout {
    /// Natural extents including the surrounding margins.
    pub strip: Size,
    pub body: Size,
    pub headers: Vec<HeaderBox>,
    pub marker: Option<Rect>,
    pub groups: Vec<GroupBox>,
}

impl RibbonLayout {
    pub fn height(&self) -> f32 {
        self.strip.height + self.body.height
    }
}

/// Recompute just these clip and paint surfaces when the host width changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub strip: Rect,
    pub card: Rect,
    pub row: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeaderBox {
    pub id: TabId,
    pub target: Rect,
    pub label: Rect,
    pub hover_marker: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupBox {
    pub id: GroupId,
    /// Group box excluding outer margins and trailing separator.
    pub bounds: Rect,
    pub caption: Rect,
    pub launcher: Option<LauncherBox>,
    pub separator: Rect,
    pub items: Vec<ButtonBox>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LauncherBox {
    pub id: PlacementId,
    pub target: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ButtonBox {
    pub id: PlacementId,
    pub column: usize,
    pub outer: Rect,
    pub target: Rect,
    pub chrome: Rect,
    pub icon: Option<Rect>,
    /// Allocated label box. Small with an icon has no visible text.
    pub label: Option<Rect>,
}

impl Metrics {
    /// Lay out visible headers and only the selected tab's visible groups.
    /// Disabled occurrences retain their space. An empty selected tab keeps
    /// its body, while hiding every tab yields an empty layout.
    pub fn layout(
        &self,
        session: &RibbonSession,
        host: &mut impl Measure,
    ) -> Result<RibbonLayout, LayoutError> {
        let mut plan = RibbonLayout::default();
        let Some(selected) = session.selected_tab() else {
            return Ok(plan);
        };
        let definition = session.definition();
        let mut start = self.strip_margin.start;
        let mut header_height: f32 = 0.;
        for tab in definition.tabs() {
            let target = Target::Tab(tab.id.clone());
            if !session
                .state(&target)
                .expect("tab in current definition")
                .visible
            {
                continue;
            }
            let text = TextRequest {
                target: &target,
                label: &tab.label,
                font: self.font,
                wrap: None,
            }
            .measure(host)?;
            let size = self.tab_size(text);
            let bounds = Rect::new(start, self.strip_margin.top, size.width, size.height);
            let label = bounds.inset(self.tab_padding).centered(text);
            if tab.id == *selected {
                plan.marker = Some(self.marker(bounds, self.selected_marker_height));
            }
            plan.headers.push(HeaderBox {
                id: tab.id.clone(),
                target: bounds,
                label,
                hover_marker: self.marker(bounds, self.hover_marker_height),
            });
            header_height = header_height.max(size.height);
            start += size.width;
        }
        plan.strip = Size::new(
            start + self.strip_margin.end,
            header_height + self.strip_margin.vertical(),
        );

        let tab = definition
            .tab(selected)
            .expect("selection belongs to the definition");
        let mut groups = Vec::with_capacity(tab.groups.len());
        let mut content = Size::default();
        for group in &tab.groups {
            let target = Target::Group(group.id.clone());
            if !session
                .state(&target)
                .expect("group in current definition")
                .visible
            {
                continue;
            }
            let measured = self.measure_group(group, session, host)?;
            content.width += measured.advance;
            content.height = content.height.max(measured.height);
            groups.push(measured);
        }
        content.height = self.groups_row_height(content.height);
        plan.body = content
            .padded(self.row_margin)
            .padded(Insets::symmetric(self.body_border, self.body_border))
            .padded(self.body_margin);
        if !plan.height().is_finite()
            || !plan.strip.width.is_finite()
            || !plan.body.width.is_finite()
        {
            return Err(LayoutError::Overflow);
        }

        let row = self.frame(&plan, plan.body.width).row;
        let mut start = row.start;
        for group in groups {
            let advance = group.advance;
            plan.groups.push(group.arrange(self, start, row));
            start += advance;
        }
        Ok(plan)
    }

    /// Use the same metrics that produced the layout. The natural widths
    /// survive narrow hosts, including a temporarily zero-width viewport.
    pub fn frame(&self, plan: &RibbonLayout, width: f32) -> Frame {
        if plan.headers.is_empty() {
            return Frame::default();
        }
        let width = if width.is_finite() { width.max(0.) } else { 0. };
        let strip = Rect::new(0., 0., width, plan.strip.height).inset(self.strip_margin);
        let card =
            Rect::new(0., plan.strip.height, width, plan.body.height).inset(self.body_margin);
        let row = card
            .inset(Insets::symmetric(self.body_border, self.body_border))
            .inset(self.row_margin);
        Frame { strip, card, row }
    }

    fn marker(&self, header: Rect, height: f32) -> Rect {
        let mut marker = header.inset(Insets::symmetric(self.marker_inset, 0.));
        marker.height = height.min(header.height);
        marker.top += header.height - marker.height;
        marker
    }

    fn measure_group<'a>(
        &self,
        group: &'a Group,
        session: &RibbonSession,
        host: &mut impl Measure,
    ) -> Result<MeasuredGroup<'a>, LayoutError> {
        let visible = |id| {
            session
                .placement_state(id)
                .expect("placement in current definition")
                .visible
        };
        let launcher = group
            .launcher
            .as_ref()
            .filter(|l| visible(&l.id))
            .map(|l| &l.id);
        let caption = TextRequest {
            target: &Target::Group(group.id.clone()),
            label: &group.label,
            font: self.caption_font,
            wrap: None,
        }
        .measure(host)?;
        let slots = self.group_label_insets(launcher.is_some());
        let band = Size::new(
            caption.width + slots.horizontal(),
            caption.height.max(if launcher.is_some() {
                self.launcher.height
            } else {
                0.
            }),
        )
        .padded(self.caption_padding);
        let limit = self
            .fixed_row_height()
            .map(|h| (h - self.group_margin.vertical() - band.height).max(0.));

        let mut buttons = Vec::with_capacity(group.items.len());
        for item in &group.items {
            if visible(&item.id) {
                let command = session
                    .definition()
                    .command(&item.command)
                    .expect("validated command");
                buttons.push(self.measure_button(item, &command.label, limit, host)?);
            }
        }
        let mut block = Size::default();
        let mut stack_height: f32 = 0.;
        for column in button_columns(group.layout, limit, &buttons) {
            block.width += column.size.width;
            block.height = block.height.max(column.size.height);
            if buttons[column.items.start].item.size != ControlSize::Large {
                stack_height = stack_height.max(column.size.height);
            }
        }
        // Apply the same floor across column counts so hiding one of two
        // Small commands cannot make the group wider. Leave the block centered.
        let minimum = if buttons.is_empty() {
            0.
        } else {
            self.group_min_width
        };
        let width = block.width.max(band.width).max(minimum);
        let advance = width
            + self.group_margin.horizontal()
            + self.separator_margin.horizontal()
            + self.separator_width;
        let height = block.height + band.height + self.group_margin.vertical();
        Ok(MeasuredGroup {
            group,
            launcher,
            buttons,
            limit,
            block_width: block.width,
            stack_height,
            band,
            width,
            advance,
            height,
        })
    }

    fn measure_button<'a>(
        &self,
        item: &'a Placement,
        label: &Label,
        limit: Option<f32>,
        host: &mut impl Measure,
    ) -> Result<MeasuredButton<'a>, LayoutError> {
        let b = self.button;
        let large = item.size == ControlSize::Large;
        let has_icon = host.has_icon(item);
        let icon_size = self.icon_size(item.size);
        let icon = if has_icon { icon_size } else { 0. };
        let icon_only = has_icon && item.size == ControlSize::Small;
        let padding = match item.size {
            ControlSize::Large => b.large_padding,
            ControlSize::Small if icon_only => b.small_padding,
            _ => b.medium_padding,
        };
        let gap = if !has_icon || icon_only {
            0.
        } else if large {
            b.large_gap
        } else {
            b.medium_gap
        };
        let chrome = Insets::symmetric(self.chrome_margin, self.chrome_margin);
        let max_height = limit.map_or(f32::INFINITY, |h| (h - b.outer_margin.vertical()).max(0.));
        let wrap = large.then(|| {
            let budget = (max_height - chrome.vertical() - padding.vertical() - icon - gap).max(0.);
            Size::new(
                b.large_label_max.width,
                budget.min(b.large_label_max.height),
            )
        });
        let text = if icon_only {
            None
        } else {
            let mut text = TextRequest {
                target: &Target::Placement(item.id.clone()),
                label,
                font: self.font,
                wrap,
            }
            .measure(host)?;
            if let Some(limit) = wrap {
                text.height = text.height.max(b.large_label_min_height).min(limit.height);
            }
            Some(text)
        };
        let label = text.unwrap_or_default();
        let content = if large {
            Size::new(icon.max(label.width), icon + gap + label.height)
        } else {
            let end = if has_icon && !icon_only {
                b.medium_label_end
            } else {
                0.
            };
            // A text-only Medium shares the same row pitch as one with an icon.
            // Reserve only the height, never an empty horizontal icon slot.
            Size::new(icon + gap + label.width + end, icon_size.max(label.height))
        };
        let mut target = self.button_size(item.size, content.padded(padding).padded(chrome));
        target.height = target.height.min(max_height);
        Ok(MeasuredButton {
            item,
            outer: target.padded(b.outer_margin),
            padding,
            icon,
            gap,
            text,
        })
    }
}

struct MeasuredGroup<'a> {
    group: &'a Group,
    launcher: Option<&'a PlacementId>,
    buttons: Vec<MeasuredButton<'a>>,
    limit: Option<f32>,
    block_width: f32,
    stack_height: f32,
    band: Size,
    width: f32,
    advance: f32,
    height: f32,
}

struct MeasuredButton<'a> {
    item: &'a Placement,
    outer: Size,
    padding: Insets,
    icon: f32,
    gap: f32,
    text: Option<Size>,
}

// Replaying the cheap packing pass after the row height is known avoids
// retaining a separate vector of columns or measuring text a second time.
fn button_columns(
    layout: GroupLayout,
    limit: Option<f32>,
    buttons: &[MeasuredButton<'_>],
) -> impl Iterator<Item = ribbonkit_core::layout::Column> {
    columns(
        layout,
        limit,
        buttons
            .iter()
            .map(|button| (button.item.size, button.outer)),
    )
}

impl MeasuredGroup<'_> {
    fn arrange(&self, m: &Metrics, start: f32, row: Rect) -> GroupBox {
        let bounds = Rect::new(
            start,
            row.top,
            self.width + m.group_margin.horizontal(),
            row.height,
        )
        .inset(m.group_margin);
        let band_height = self.band.height.min(bounds.height);
        let band = Rect::new(
            bounds.start,
            bounds.top + bounds.height - band_height,
            bounds.width,
            band_height,
        )
        .inset(m.caption_padding);
        let caption = band.inset(m.group_label_insets(self.launcher.is_some()));
        let launcher = self.launcher.map(|id| LauncherBox {
            id: id.clone(),
            target: Rect::new(
                band.start + band.width - m.launcher.width,
                band.top,
                m.launcher.width,
                band.height,
            )
            .centered(m.launcher),
        });
        let separator = Rect::new(
            start + self.advance - m.separator_margin.horizontal() - m.separator_width,
            row.top,
            m.separator_margin.horizontal() + m.separator_width,
            row.height,
        )
        .inset(m.separator_margin);

        let mut items = Vec::with_capacity(self.buttons.len());
        let mut x = bounds.start + (bounds.width - self.block_width) / 2.;
        let available = bounds.height - band_height;
        for (index, column) in
            button_columns(self.group.layout, self.limit, &self.buttons).enumerate()
        {
            // Center stacks independently of neighboring Large controls.
            // Short trailing stacks still start at the first stacked row.
            let first = &self.buttons[column.items.start];
            let height =
                if self.group.layout == GroupLayout::Row || first.item.size == ControlSize::Large {
                    column.size.height
                } else {
                    self.stack_height
                };
            let mut y = bounds.top + (available - height).max(0.) / 2.;
            for button in &self.buttons[column.items] {
                let outer = Rect::new(x, y, column.size.width, button.outer.height);
                items.push(button.arrange(m, index, outer));
                y += outer.height;
            }
            x += column.size.width;
        }
        GroupBox {
            id: self.group.id.clone(),
            bounds,
            caption,
            launcher,
            separator,
            items,
        }
    }
}

impl MeasuredButton<'_> {
    fn arrange(&self, m: &Metrics, column: usize, outer: Rect) -> ButtonBox {
        let target = outer.inset(m.button.outer_margin);
        let chrome = target.inset(Insets::symmetric(m.chrome_margin, m.chrome_margin));
        let content = chrome.inset(self.padding);
        let has_icon = self.icon > 0.;
        let large = self.item.size == ControlSize::Large;
        let mut icon = content.centered(Size::new(self.icon, self.icon));
        let label = self.text.map(|text| {
            if !has_icon {
                return content.centered(text);
            }
            if large {
                let stack =
                    content.centered(Size::new(content.width, self.icon + self.gap + text.height));
                icon.top = stack.top;
                stack
                    .inset(Insets::new(0., self.icon + self.gap, 0., 0.))
                    .centered(text)
            } else {
                icon.start = content.start;
                let mut label = content.centered(text);
                label.start = content.start + self.icon + self.gap;
                label
            }
        });
        ButtonBox {
            id: self.item.id.clone(),
            column,
            outer,
            target,
            chrome,
            icon: has_icon.then_some(icon),
            label,
        }
    }
}
