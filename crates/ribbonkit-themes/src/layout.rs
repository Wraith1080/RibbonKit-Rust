//! Fixed and adaptive classic ribbon layout in logical pixels.
//! Use [Metrics::layout] for Full only, or [Metrics::measure_classic] to cache
//! variants and [MeasuredClassic::arrange] to fit them without a shaper.

mod classic;
mod menu;
mod popup;
pub use classic::{
    ClassicLayout, FlyoutBox, GroupFace, GroupVariant, GroupVariants, MeasuredClassic, OpenerBox,
    PlacedGroup,
};
pub use menu::{MenuLayout, MenuLine, MenuLineKind};
pub use popup::{PopupAnchor, PopupKind, PopupPlacement};

use crate::{ControlSize, Font, Insets, Metrics, Rect, Size};
use ribbonkit_core::{
    Control, Group, GroupId, GroupLayout, GroupTier, Label, Placement, PlacementId, RibbonSession,
    SplitLayout, TabId, Target, layout::columns_with_breaks,
};
use std::fmt;

/// Measure localized text with the same shaper and font used for drawing.
/// For a wrapped label return the extent of the final, ellipsized lines.
/// Keep the full localized name separately for accessibility.
pub trait Measure {
    /// Menu assets are independent of the owning ribbon button.
    fn has_menu_icon(&mut self, _key: &str) -> bool {
        false
    }

    /// Unresolved host slots can fall back to a normal text row.
    fn has_menu_slot(&mut self, _key: &str) -> bool {
        true
    }

    /// Section IDs are local to the measured owner, never command placements.
    fn section_text(&mut self, _id: &ribbonkit_core::SectionId, request: TextRequest<'_>) -> Size {
        self.text_for(request, TextRole::Section)
    }

    fn text(&mut self, request: TextRequest<'_>) -> Size;

    /// True if the host resolved a usable icon, including Large's normal fallback.
    /// False selects a text-only layout even for an authored Small placement.
    fn has_icon(&mut self, item: &Placement) -> bool;

    /// Hosts with size-specific assets can override this to avoid a temporary
    /// placement. Resolve Large with regular fallback, other sizes with regular only.
    fn has_icon_for(&mut self, item: &Placement, size: ControlSize) -> bool {
        if size == item.size {
            self.has_icon(item)
        } else {
            self.has_icon(&Placement {
                size,
                ..item.clone()
            })
        }
    }

    /// Called only for a declared opener key. Unresolved assets take no space.
    fn has_group_icon(&mut self, _group: &Group) -> bool {
        false
    }

    /// Separate cache entries for command sizes and for caption versus opener.
    /// The default preserves existing single-presentation measurers.
    fn text_for(&mut self, request: TextRequest<'_>, _role: TextRole) -> Size {
        self.text(request)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    Header,
    Caption,
    Command(ControlSize),
    Opener,
    MenuHeading,
    Section,
    MenuTitle,
    RichTitle,
    Help,
    FieldLabel,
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

    fn measure(self, host: &mut impl Measure, role: TextRole) -> Result<Size, LayoutError> {
        self.checked_size(host.text_for(self, role))
    }

    fn checked_size(self, size: Size) -> Result<Size, LayoutError> {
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
    /// The selected tab contains a visible presentation without geometry yet.
    UnsupportedPlacement(PlacementId),
    Overflow,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTextSize(target) => write!(f, "invalid text measurement for {target:?}"),
            Self::UnsupportedPlacement(id) => write!(f, "unsupported ribbon presentation for {id}"),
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

/// Expanded content, excluding the outer margins and inter-group separator.
/// Adaptive variants use the top and logical start of the group as their origin.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpandedBox {
    pub caption: Rect,
    pub launcher: Option<LauncherBox>,
    pub items: Vec<ButtonBox>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LauncherBox {
    pub id: PlacementId,
    pub target: Rect,
}

/// Existing readers can keep using the ButtonBox name.
pub type ButtonBox = ItemBox;

#[derive(Clone, Debug, PartialEq)]
pub struct ItemBox {
    pub id: PlacementId,
    pub column: usize,
    pub outer: Rect,
    pub target: Rect,
    pub chrome: Rect,
    pub icon: Option<Rect>,
    /// Allocated label box. Small with an icon has no visible text.
    pub label: Option<Rect>,
    pub parts: ItemParts,
    /// Ordered radio hit regions, including disabled choices.
    pub radios: Vec<RadioBox>,
    /// Non-interactive line before the first item in a new column.
    pub divider: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadioBox {
    pub id: ribbonkit_core::ItemId,
    pub target: Rect,
    pub indicator: Rect,
    pub label: Rect,
}

/// A dropdown has one hit target (the entire button).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum ItemParts {
    #[default]
    Button,
    CheckBox,
    RadioSet,
    DropDown {
        chevron: Rect,
    },
    Split {
        layout: SplitLayout,
        primary: Rect,
        arrow: Rect,
        chevron: Rect,
    },
}

impl ItemBox {
    pub fn new(id: PlacementId, column: usize, outer: Rect, target: Rect, chrome: Rect) -> Self {
        Self {
            id,
            column,
            outer,
            target,
            chrome,
            icon: None,
            label: None,
            parts: ItemParts::Button,
            radios: Vec::new(),
            divider: None,
        }
    }

    /// Apply the same group translation or mirror to all regions.
    pub fn map_rects(&self, map: impl Fn(Rect) -> Rect) -> Self {
        let parts = match self.parts {
            ItemParts::Button | ItemParts::CheckBox | ItemParts::RadioSet => self.parts,
            ItemParts::DropDown { chevron } => ItemParts::DropDown {
                chevron: map(chevron),
            },
            ItemParts::Split {
                layout,
                primary,
                arrow,
                chevron,
            } => ItemParts::Split {
                layout,
                primary: map(primary),
                arrow: map(arrow),
                chevron: map(chevron),
            },
        };
        Self {
            id: self.id.clone(),
            column: self.column,
            outer: map(self.outer),
            target: map(self.target),
            chrome: map(self.chrome),
            icon: self.icon.map(&map),
            label: self.label.map(&map),
            divider: self.divider.map(&map),
            radios: self
                .radios
                .iter()
                .map(|r| RadioBox {
                    id: r.id.clone(),
                    target: map(r.target),
                    indicator: map(r.indicator),
                    label: map(r.label),
                })
                .collect(),
            parts,
        }
    }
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
        let mut plan = self.layout_headers(session, host)?;
        if plan.headers.is_empty() {
            return Ok(plan);
        }
        let mut groups = Vec::new();
        let mut content = Size::default();
        for group in visible_groups(session) {
            let measured = self.measure_group(group, session, host)?;
            content.width += measured.advance;
            content.height = content.height.max(measured.height);
            groups.push(measured);
        }
        self.size_body(&mut plan, content)?;
        let row = self.frame(&plan, plan.body.width).row;
        let mut start = row.start;
        for group in groups {
            let bounds = group.bounds(self, start, row);
            let content = group.arrange_content(self, bounds);
            plan.groups.push(GroupBox {
                id: group.group.id.clone(),
                bounds,
                caption: content.caption,
                launcher: content.launcher,
                separator: self.separator(start, group.advance, row),
                items: content.items,
            });
            start += group.advance;
        }
        Ok(plan)
    }

    /// Measure just the tab strip, including when the body cannot be laid out.
    pub fn layout_headers(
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
            .measure(host, TextRole::Header)?;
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

        Ok(plan)
    }

    fn size_body(&self, plan: &mut RibbonLayout, mut content: Size) -> Result<(), LayoutError> {
        content.height = self.groups_row_height(content.height);
        plan.body = self.body_size(content);
        if !plan.height().is_finite()
            || !plan.strip.width.is_finite()
            || !plan.body.width.is_finite()
        {
            return Err(LayoutError::Overflow);
        }
        Ok(())
    }

    fn body_size(&self, content: Size) -> Size {
        content
            .padded(self.row_margin)
            .padded(Insets::symmetric(self.body_border, self.body_border))
            .padded(self.body_margin)
    }

    fn separator(&self, start: f32, advance: f32, row: Rect) -> Rect {
        Rect::new(
            start + advance - self.separator_margin.horizontal() - self.separator_width,
            row.top,
            self.separator_margin.horizontal() + self.separator_width,
            row.height,
        )
        .inset(self.separator_margin)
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
        .measure(host, TextRole::Caption)?;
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
                buttons.push(self.measure_button(
                    item,
                    item.face_size(GroupTier::Full),
                    session,
                    limit,
                    host,
                )?);
            }
        }
        self.compose(group, launcher, band, limit, buttons, GroupTier::Full)
    }

    fn compose<'a>(
        &self,
        group: &'a Group,
        launcher: Option<&'a PlacementId>,
        band: Size,
        limit: Option<f32>,
        buttons: Vec<MeasuredButton<'a>>,
        tier: GroupTier,
    ) -> Result<MeasuredGroup<'a>, LayoutError> {
        let mut block = Size::default();
        let mut stack_height: f32 = 0.;
        let divider = self.divider(tier);
        for column in button_columns(group.layout, limit, &buttons) {
            if column.items.start > 0 && buttons[column.items.start].item.separator_before {
                block.width += divider.width;
            }
            block.width += column.size.width;
            block.height = block.height.max(column.size.height);
            if buttons[column.items.start].size != ControlSize::Large {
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
        if !advance.is_finite() || !height.is_finite() {
            return Err(LayoutError::Overflow);
        }
        Ok(MeasuredGroup {
            divider,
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
        size: ControlSize,
        session: &RibbonSession,
        limit: Option<f32>,
        host: &mut impl Measure,
    ) -> Result<MeasuredButton<'a>, LayoutError> {
        let label = session
            .definition()
            .resolve(&item.id)
            .expect("validated placement")
            .label;
        let b = self.button;
        let large = size == ControlSize::Large;
        let has_icon = host.has_icon_for(item, size);
        let split = self.split(size);
        if matches!(
            item.control,
            Control::CheckBox(_) | Control::ThreeState(_) | Control::RadioSet(_)
        ) {
            let input = self.input();
            let mut labels = Vec::new();
            let mut extent = Size::default();
            let mut measure = |target: Target, label: &Label| -> Result<Size, LayoutError> {
                let size = TextRequest {
                    target: &target,
                    label,
                    font: self.font,
                    wrap: None,
                }
                .measure(host, TextRole::FieldLabel)?;
                extent.width = extent.width.max(size.width);
                extent.height = extent.height.max(size.height);
                Ok(size)
            };
            if let Control::RadioSet(field) = &item.control {
                for (choice, _) in session.radio_items(field) {
                    let size = measure(
                        Target::Choice(field.clone(), choice.id.clone()),
                        &choice.label,
                    )?;
                    labels.push((choice.id.clone(), size));
                }
            } else {
                measure(Target::Placement(item.id.clone()), label)?;
            }
            let cell = Size::new(
                (extent.width + input.indicator + 3. * b.medium_gap).max(self.minimum_target()),
                (extent.height + 2.)
                    .max(input.min_height)
                    .min(limit.unwrap_or(f32::INFINITY)),
            );
            let count = labels.len().max(1);
            let rows =
                count.min(limit.map_or(3, |h| ((h / cell.height).floor() as usize).clamp(1, 3)));
            let outer = Size::new(
                cell.width * count.div_ceil(rows) as f32,
                cell.height * rows as f32,
            );
            return Ok(MeasuredButton {
                face: Face::Option,
                item,
                size,
                outer,
                padding: Insets::default(),
                icon: input.indicator,
                gap: b.medium_gap,
                text: Some(extent),
                radios: labels,
                rows,
            });
        }
        let face = match &item.control {
            Control::Button(_) => Face::Button,
            Control::DropDown { .. } => Face::DropDown,
            Control::Split {
                layout: SplitLayout::Vertical,
                ..
            } if large && has_icon => Face::Vertical,
            Control::Split { .. } => Face::Horizontal,
            _ => return Err(LayoutError::UnsupportedPlacement(item.id.clone())),
        };
        let icon_size = self.icon_size(size);
        let icon = if has_icon { icon_size } else { 0. };
        let icon_only = has_icon && size == ControlSize::Small;
        let padding = match size {
            // Keep the vertical chevron clear of the lower border even when
            // Compact consumes the full available height.
            ControlSize::Large if face == Face::Vertical => Insets {
                bottom: b.large_padding.bottom.max(split.vertical_gap),
                ..b.large_padding
            },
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
        let below = face == Face::Vertical || (face == Face::DropDown && large);
        let reserve = if below {
            split.vertical_gap + split.chevron.height
        } else {
            0.
        };
        let wrap = large.then(|| {
            let budget =
                (max_height - chrome.vertical() - padding.vertical() - icon - gap - reserve)
                    .max(0.);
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
            .measure(host, TextRole::Command(size))?;
            if let Some(limit) = wrap
                && face != Face::Vertical
            {
                text.height = text.height.max(b.large_label_min_height).min(limit.height);
            }
            Some(text)
        };
        let label = text.unwrap_or_default();
        let content = if large {
            // The minimum reserves alignment space, not extra lines of ink.
            Size::new(
                icon.max(label.width),
                icon + gap + label.height.max(b.large_label_min_height),
            )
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
        let mut measured = content.padded(padding).padded(chrome);
        measured.height += reserve;
        match face {
            Face::Horizontal => {
                measured.width = measured.width.max(split.primary_min_width) + split.arrow_width
            }
            Face::DropDown => {
                if !large {
                    measured.width += split.arrow_width;
                }
                measured.width = measured
                    .width
                    .max(split.primary_min_width)
                    .max(split.chevron.width + padding.horizontal());
            }
            Face::Vertical | Face::Button | Face::Option => {}
        }
        let mut target = self.button_size(size, measured);
        target.height = target.height.min(max_height);
        Ok(MeasuredButton {
            face,
            item,
            size,
            outer: target.padded(b.outer_margin),
            radios: Vec::new(),
            rows: 1,
            padding,
            icon,
            gap,
            text,
        })
    }
}

fn visible_groups(session: &RibbonSession) -> impl Iterator<Item = &Group> {
    session
        .selected_tab()
        .and_then(|id| session.definition().tab(id))
        .into_iter()
        .flat_map(|tab| &tab.groups)
        .filter(|group| {
            session
                .state(&Target::Group(group.id.clone()))
                .expect("group in current definition")
                .visible
        })
}

struct MeasuredGroup<'a> {
    divider: Size,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Option,
    Button,
    DropDown,
    Horizontal,
    Vertical,
}

#[derive(Clone)]
struct MeasuredButton<'a> {
    radios: Vec<(ribbonkit_core::ItemId, Size)>,
    rows: usize,
    face: Face,
    item: &'a Placement,
    size: ControlSize,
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
    columns_with_breaks(
        layout,
        limit,
        buttons
            .iter()
            .map(|button| (button.size, button.outer, button.item.separator_before)),
    )
}

impl MeasuredGroup<'_> {
    fn bounds(&self, m: &Metrics, start: f32, row: Rect) -> Rect {
        Rect::new(
            start,
            row.top,
            self.width + m.group_margin.horizontal(),
            row.height,
        )
        .inset(m.group_margin)
    }

    fn arrange_content(&self, m: &Metrics, bounds: Rect) -> ExpandedBox {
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

        let mut items = Vec::with_capacity(self.buttons.len());
        let mut x = bounds.start + (bounds.width - self.block_width) / 2.;
        let available = bounds.height - band_height;
        for (index, column) in
            button_columns(self.group.layout, self.limit, &self.buttons).enumerate()
        {
            // Center stacks independently of neighboring Large controls.
            // Short trailing stacks still start at the first stacked row.
            let first = &self.buttons[column.items.start];
            let mut divider = (index > 0 && first.item.separator_before).then(|| {
                let slot = Rect::new(x, bounds.top, self.divider.width, available);
                x += self.divider.width;
                let height = if m.minimum_target() > 0. {
                    available
                } else {
                    self.divider.height.min(available)
                };
                slot.centered(Size::new(m.separator_width, (height - 8.).max(0.)))
            });
            let height =
                if self.group.layout == GroupLayout::Row || first.size == ControlSize::Large {
                    column.size.height
                } else {
                    self.stack_height
                };
            let mut y = bounds.top + (available - height).max(0.) / 2.;
            for button in &self.buttons[column.items] {
                let outer = Rect::new(x, y, column.size.width, button.outer.height);
                let mut item = button.arrange(m, index, outer);
                item.divider = divider.take();
                items.push(item);
                y += outer.height;
            }
            x += column.size.width;
        }
        ExpandedBox {
            caption,
            launcher,
            items,
        }
    }
}

impl MeasuredButton<'_> {
    fn arrange(&self, m: &Metrics, column: usize, outer: Rect) -> ButtonBox {
        if self.face == Face::Option {
            let mut button = ButtonBox::new(self.item.id.clone(), column, outer, outer, outer);
            let regions = |cell: Rect, text: Size| {
                let mut indicator = cell.centered(Size::new(self.icon, self.icon));
                indicator.start = cell.start + self.gap;
                let mut label = cell.centered(text);
                label.start = indicator.start + self.icon + self.gap;
                (indicator, label)
            };
            if self.radios.is_empty() {
                button.parts = ItemParts::CheckBox;
                let (indicator, label) = regions(outer, self.text.unwrap());
                button.icon = Some(indicator);
                button.label = Some(label);
            } else {
                button.parts = ItemParts::RadioSet;
                let width = outer.width / self.radios.len().div_ceil(self.rows) as f32;
                let height = outer.height / self.rows as f32;
                for (i, (id, text)) in self.radios.iter().enumerate() {
                    let target = Rect::new(
                        outer.start + (i / self.rows) as f32 * width,
                        outer.top + (i % self.rows) as f32 * height,
                        width,
                        height,
                    );
                    let (indicator, label) = regions(target, *text);
                    button.radios.push(RadioBox {
                        id: id.clone(),
                        target,
                        indicator,
                        label,
                    });
                }
            }
            return button;
        }
        let target = outer.inset(m.button.outer_margin);
        let chrome = target.inset(Insets::symmetric(m.chrome_margin, m.chrome_margin));
        let mut content = chrome.inset(self.padding);
        let split = m.split(self.size);
        let mut button = ButtonBox::new(self.item.id.clone(), column, outer, target, chrome);
        if self.face == Face::Vertical
            || (self.face == Face::DropDown && self.size == ControlSize::Large)
        {
            let label = self.text.unwrap_or_default();
            let tail = split.vertical_gap + split.chevron.height;
            let height =
                label.height.max(m.button.large_label_min_height) + tail + self.icon + self.gap;
            let stack = content.centered(Size::new(content.width, height));
            if self.icon > 0. {
                let mut icon = stack.centered(Size::new(self.icon, self.icon));
                icon.top = stack.top;
                button.icon = Some(icon);
            }
            let lower = stack.inset(Insets::new(0., self.icon + self.gap, 0., 0.));
            let halves = (self.face == Face::Vertical).then(|| {
                let seam = (lower.top - self.gap / 2. - target.top)
                    .max(m.minimum_target())
                    .min(target.height - m.minimum_target());
                let primary = Rect {
                    height: seam,
                    ..target
                };
                let arrow = target.inset(Insets::new(0., seam, 0., 0.));
                (primary, arrow)
            });
            // The WPF vertical caption and chevron are centered together in
            // the bottom half. Extra Touch height belongs to that half too.
            let area = halves.map_or(lower, |(_, arrow)| {
                arrow.inset(Insets::new(
                    0.,
                    0.,
                    0.,
                    self.padding.bottom + m.chrome_margin,
                ))
            });
            let caption = area.centered(Size::new(area.width, label.height + tail));
            let chevron = caption
                .inset(Insets::new(0., label.height + split.vertical_gap, 0., 0.))
                .centered(split.chevron);
            button.label = Some(caption.inset(Insets::new(0., 0., 0., tail)).centered(label));
            button.parts = if let Some((primary, arrow)) = halves {
                ItemParts::Split {
                    layout: SplitLayout::Vertical,
                    primary,
                    arrow,
                    chevron,
                }
            } else {
                ItemParts::DropDown { chevron }
            };
            return button;
        }
        if self.face != Face::Button {
            let width = (target.width - split.arrow_width).max(0.);
            let primary = Rect { width, ..target };
            let arrow = target.inset(Insets::new(width, 0., 0., 0.));
            let chevron = arrow.centered(split.chevron);
            content = content.inset(Insets::new(0., 0., arrow.width, 0.));
            button.parts = if self.face == Face::Horizontal {
                ItemParts::Split {
                    layout: SplitLayout::Horizontal,
                    primary,
                    arrow,
                    chevron,
                }
            } else {
                ItemParts::DropDown { chevron }
            };
        }
        let has_icon = self.icon > 0.;
        let large = self.size == ControlSize::Large;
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
        button.icon = has_icon.then_some(icon);
        button.label = label;
        button
    }
}
