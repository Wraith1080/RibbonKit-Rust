use super::{LayoutError, Measure, PopupAnchor, PopupPlacement, TextRequest, TextRole};
use crate::{Insets, MenuMetrics, Metrics, Rect, Size};
use ribbonkit_core::{
    Label, Menu, MenuEntry, MenuRow, PlacementId, RibbonSession, SectionId, Target,
};

/// Card in physical window coordinates. Heading, viewport and bar are logical
/// card-local boxes. Lines use the scroll content origin, before the offset.
#[derive(Debug, PartialEq)]
pub struct MenuLayout {
    pub placement: PopupPlacement,
    pub heading: Option<Rect>,
    pub viewport: Rect,
    pub scrollbar: Option<Rect>,
    pub extent: f32,
    pub lines: Vec<MenuLine>,
}

impl MenuLayout {
    /// Visible part of a row in physical window coordinates (logical pixels).
    /// Use the scrolled viewport, excluding the fixed heading and scrollbar.
    pub fn row_anchor(
        &self,
        id: &PlacementId,
        offset: f32,
        direction: crate::Direction,
    ) -> Option<Rect> {
        let line = self
            .lines
            .iter()
            .find(|l| matches!(&l.kind,MenuLineKind::Row(row) if row==id))?;
        let card = self.placement.card;
        let vp = self.viewport;
        let row = line.bounds;
        let top = (row.top - offset).max(0.);
        let bottom = (row.top + row.height - offset).min(vp.height);
        (bottom > top).then(|| {
            Rect::new(
                card.start + vp.left(direction, card.width) + row.left(direction, vp.width),
                card.top + vp.top + top,
                row.width,
                bottom - top,
            )
        })
    }
}

#[derive(Debug, PartialEq)]
pub enum MenuLineKind {
    Row(PlacementId),
    Section(SectionId),
    Separator,
}

#[derive(Debug, PartialEq)]
pub struct MenuLine {
    pub kind: MenuLineKind,
    pub bounds: Rect,
    pub title: Option<Rect>,
    pub help: Option<Rect>,
    pub icon: Option<Rect>,
    pub slot: Option<Rect>,
    pub arrow: Option<Rect>,
}

struct Row<'a> {
    entry: &'a MenuEntry,
    title: Size,
    help: Option<Size>,
    icon: f32,
    slot: Option<Size>,
    arrow: f32,
    padding: Insets,
    size: Size,
}

impl Metrics {
    /// Measure only the requested menu level. Empty menus and clients without
    /// usable content space return None. Disabled visible rows retain their space.
    pub fn measure_menu(
        &self,
        session: &RibbonSession,
        owner: &PlacementId,
        anchor: PopupAnchor,
        scale: f32,
        host: &mut impl Measure,
    ) -> Result<Option<MenuLayout>, LayoutError> {
        let Some(route) = session.definition().resolve(owner) else {
            return Err(LayoutError::UnsupportedPlacement(owner.clone()));
        };
        let Some(menu) = route.placement.menu() else {
            return Err(LayoutError::UnsupportedPlacement(owner.clone()));
        };
        let entries = visible_entries(menu, session);
        if entries.is_empty() || !scale.is_finite() || scale <= 0. {
            return Ok(None);
        }
        let m = self.menu();
        let edge = m.card.border + m.card.padding.start;
        let gap = (m.row_gap * scale).round_ties_even() / scale;
        let target = Target::Placement(owner.clone());
        let mut margin = m.card.shadow_margin;
        // Keep the shadow when possible, sacrifice it before losing the only row.
        if anchor.client.width - margin.horizontal() < m.row_min.width + 2. * edge {
            margin.start = 0.;
            margin.end = 0.;
        }
        let available = anchor.client.width - margin.horizontal() - edge * 2.;
        if !available.is_finite() {
            return Ok(None);
        }
        if available <= m.row_padding.horizontal() {
            return Ok(None);
        }
        let text = |host: &mut _, target: &Target, label: &Label, role, width: f32| {
            TextRequest {
                target,
                label,
                font: self.font,
                wrap: Some(Size::new(width.max(0.), f32::MAX)),
            }
            .measure(host, role)
        };
        let heading = menu
            .heading
            .as_ref()
            .map(|label| {
                text(
                    host,
                    &target,
                    label,
                    TextRole::MenuHeading,
                    available - m.heading_padding.horizontal(),
                )
                .map(|s| s.padded(m.heading_padding))
            })
            .transpose()?;
        let header = heading.map_or(0., |s| s.height + m.heading_gap);
        let mut height = 0.;
        let mut width = available;
        let mut bar = 0.;
        loop {
            let mut rows = Vec::with_capacity(entries.len());
            let mut desired = m.row_min.width.max(heading.unwrap_or_default().width);
            let mut extent = 0.;
            for &entry in &entries {
                let mut row = Row {
                    entry,
                    title: Size::default(),
                    help: None,
                    icon: 0.,
                    slot: None,
                    arrow: 0.,
                    padding: m.row_padding,
                    size: Size::default(),
                };
                match entry {
                    MenuEntry::Section { id, label } => {
                        row.padding = m.heading_padding;
                        let request = TextRequest {
                            target: &target,
                            label,
                            font: self.font,
                            wrap: Some(Size::new(
                                (width - row.padding.horizontal()).max(0.),
                                f32::MAX,
                            )),
                        };
                        row.title = request.checked_size(host.section_text(id, request))?;
                        row.size = row.title.padded(row.padding);
                    }
                    MenuEntry::Separator => row.size.height = self.separator_width,
                    MenuEntry::Row(item) => {
                        let route = session
                            .definition()
                            .resolve(&item.id)
                            .expect("validated row");
                        let target = Target::Placement(item.id.clone());
                        let rich = item.help.is_some() || item.large_icon.is_some();
                        row.icon = menu_icon(item, host, m);
                        row.slot = item
                            .slot
                            .as_ref()
                            .filter(|slot| host.has_menu_slot(&slot.key))
                            .map(|slot| {
                                Size::new(
                                    slot.width.get().min(m.help_width),
                                    slot.height.get().min(m.rich_icon),
                                )
                            });
                        if item.menu().is_some() {
                            row.arrow = self.opener.chevron.height + m.icon_gap;
                        }
                        // A decorative face must not crowd the command out of a narrow client.
                        if row.slot.is_some()
                            && width - row.leading(m) - row.arrow - row.padding.horizontal()
                                < self.font.size * 2.
                        {
                            row.slot = None;
                        }
                        let fixed = row.leading(m) + row.arrow + row.padding.horizontal();
                        let budget = width - fixed;
                        if budget <= 0. {
                            return Ok(None);
                        }
                        let role = if rich {
                            TextRole::RichTitle
                        } else {
                            TextRole::MenuTitle
                        };
                        let title_width = if rich {
                            budget.min(m.help_width)
                        } else {
                            budget
                        };
                        row.title = text(host, &target, route.label, role, title_width)?;
                        row.help = item
                            .help
                            .as_ref()
                            .map(|help| {
                                text(
                                    host,
                                    &target,
                                    help,
                                    TextRole::Help,
                                    budget.min(m.help_width),
                                )
                            })
                            .transpose()?;
                        let label = row.text_size(m);
                        row.size = Size::new(
                            fixed + label.width,
                            m.row_min.height.max(
                                label
                                    .height
                                    .max(row.icon)
                                    .max(row.slot.unwrap_or_default().height)
                                    + row.padding.vertical(),
                            ),
                        );
                    }
                    _ => return Err(LayoutError::UnsupportedPlacement(owner.clone())),
                }
                if !row.size.width.is_finite() {
                    return Err(LayoutError::Overflow);
                }
                desired = desired.max(row.size.width);
                if !rows.is_empty() {
                    extent += gap;
                }
                extent += row.size.height;
                rows.push(row);
            }
            if !extent.is_finite() || !header.is_finite() {
                return Err(LayoutError::Overflow);
            }
            // Freeze the painted width before a single narrower rewrap. Never
            // feed that second pass back into width or scrollbar selection.
            if bar == 0. {
                width = desired.min(available);
                // Only the final card width tells us if a submenu fits beside
                // its owner, and therefore how much vertical room it has.
                let capacity = |margin| {
                    anchor
                        .place(Size::new(width + 2. * edge, anchor.client.height), margin)
                        .map_or(0., |p| {
                            p.card.height.min(m.height_cap.unwrap_or(f32::MAX)) - 2. * edge - header
                        })
                };
                height = capacity(margin);
                if height < m.row_min.height {
                    margin.top = 0.;
                    margin.bottom = 0.;
                    height = capacity(margin);
                }
                if height <= 0. {
                    return Ok(None);
                }
                if extent > height {
                    bar = m.scrollbar;
                    width -= bar;
                    if width <= m.row_padding.horizontal() {
                        return Ok(None);
                    }
                    continue;
                }
            }
            let natural = Size::new(
                width + bar + 2. * edge,
                extent.min(height) + header + 2. * edge,
            );
            let Some(placement) = anchor.place(natural, margin) else {
                return Ok(None);
            };
            let viewport = Rect::new(edge, edge + header, width, extent.min(height));
            let mut y = 0.;
            let lines = rows
                .into_iter()
                .map(|row| {
                    let bounds = Rect::new(0., y, width, row.size.height);
                    y += row.size.height;
                    y += gap;
                    row.arrange(bounds, m)
                })
                .collect();
            return Ok(Some(MenuLayout {
                placement,
                viewport,
                extent,
                lines,
                heading: heading
                    .map(|s| Rect::new(edge, edge, width + bar, s.height).inset(m.heading_padding)),
                scrollbar: (bar > 0.)
                    .then(|| Rect::new(edge + width, viewport.top, bar, viewport.height)),
            }));
        }
    }
}

fn menu_icon(item: &MenuRow, host: &mut impl Measure, m: MenuMetrics) -> f32 {
    if item
        .large_icon
        .as_deref()
        .is_some_and(|key| host.has_menu_icon(key))
    {
        m.rich_icon
    } else if item
        .icon
        .as_deref()
        .is_some_and(|key| host.has_menu_icon(key))
    {
        m.icon
    } else {
        0.
    }
}

// Defer structural entries until a visible row needs them. Empty sections,
// repeated separators and trailing dividers consume no height or spacing.
fn visible_entries<'a>(menu: &'a Menu, session: &RibbonSession) -> Vec<&'a MenuEntry> {
    let mut result = Vec::new();
    let mut pending = None;
    for entry in &menu.entries {
        match entry {
            MenuEntry::Section { .. } => pending = Some(entry),
            MenuEntry::Separator if !result.is_empty() && pending.is_none() => {
                pending = Some(entry)
            }
            MenuEntry::Row(row) if session.placement_state(&row.id).is_ok_and(|s| s.visible) => {
                result.extend(pending.take());
                result.push(entry);
            }
            _ => {}
        }
    }
    result
}

impl Row<'_> {
    fn leading(&self, m: MenuMetrics) -> f32 {
        let icon = if self.icon > 0. {
            self.icon + m.icon_gap
        } else {
            0.
        };
        icon + self.slot.map_or(0., |s| s.width + m.icon_gap)
    }

    fn text_size(&self, m: MenuMetrics) -> Size {
        let mut size = self.title;
        if let Some(help) = self.help {
            size.width = size.width.max(help.width);
            size.height += help.height + m.help_gap;
        }
        size
    }

    fn arrange(&self, bounds: Rect, m: MenuMetrics) -> MenuLine {
        let kind = match self.entry {
            MenuEntry::Row(item) => MenuLineKind::Row(item.id.clone()),
            MenuEntry::Section { id, .. } => MenuLineKind::Section(id.clone()),
            _ => MenuLineKind::Separator,
        };
        let content = bounds.inset(self.padding);
        let leading = |size: Size, offset| {
            Rect::new(
                content.start + offset,
                content.top,
                size.width,
                content.height,
            )
            .centered(size)
        };
        let icon = (self.icon > 0.).then(|| leading(Size::new(self.icon, self.icon), 0.));
        let slot = self
            .slot
            .map(|s| leading(s, self.leading(m) - s.width - m.icon_gap));
        let text = content.inset(Insets::new(self.leading(m), 0., self.arrow, 0.));
        let top = text.centered(self.text_size(m)).top;
        let title_width = if matches!(self.entry,MenuEntry::Row(item) if item.help.is_some() || item.large_icon.is_some())
        {
            text.width.min(m.help_width)
        } else {
            text.width
        };
        let title = (kind != MenuLineKind::Separator)
            .then(|| Rect::new(text.start, top, title_width, self.title.height));
        let help = self.help.map(|s| {
            Rect::new(
                text.start,
                top + self.title.height + m.help_gap,
                text.width.min(m.help_width),
                s.height,
            )
        });
        let arrow = (self.arrow > 0.).then(|| {
            Rect::new(
                content.start + content.width - self.arrow,
                content.top,
                self.arrow,
                content.height,
            )
        });
        MenuLine {
            kind,
            bounds,
            title,
            help,
            icon,
            slot,
            arrow,
        }
    }
}
