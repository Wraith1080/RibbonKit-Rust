//! Measure each visible presentation once, then fit as many widths as needed.
use super::{
    ExpandedBox, Frame, HeaderBox, LayoutError, Measure, MeasuredGroup, RibbonLayout, TextRequest,
    TextRole, visible_groups,
};
use crate::{ControlSize, Insets, Metrics, Rect, Size};
use ribbonkit_core::{
    Group, GroupId, GroupTier, RibbonSession, Target,
    reduction::{GroupCandidates, ReductionError, ReductionPlan},
};

/// An owned snapshot for one selected tab, visibility set, density and set of
/// host measurements. Width, direction and paint changes can reuse it.
///
/// ```
/// use ribbonkit_core::RibbonSession;
/// use ribbonkit_themes::{Metrics, layout::{Measure, LayoutError}};
///
/// fn widths(m: &Metrics, session: &RibbonSession, host: &mut impl Measure)
///     -> Result<(), LayoutError>
/// {
///     let measured = m.measure_classic(session, host)?;
///     let mut scratch = Vec::new();
///     for width in [800., 240., 800.] {
///         let layout = measured.arrange(width, &mut scratch).unwrap();
///         for group in layout.groups() {
///             println!("{} {:?} at {:?}", group.id, group.tier, group.bounds);
///         }
///     }
///     Ok(())
/// }
/// ```
#[derive(Debug)]
pub struct MeasuredClassic {
    metrics: Metrics,
    base: RibbonLayout,
    row_start: f32,
    groups: Vec<GroupVariants>,
    reduction: ReductionPlan,
}

/// Presentations of one visible group in reduction order. Full is always first.
#[derive(Debug)]
pub struct GroupVariants {
    pub id: GroupId,
    variants: Vec<GroupVariant>,
}

impl GroupVariants {
    /// Equal size vectors share their earliest tier. Wider variants remain
    /// available for inspection, but the solver skips them.
    pub fn variants(&self) -> &[GroupVariant] {
        &self.variants
    }
}

/// The advance includes the trailing separator. Both rectangles are relative
/// to the beginning of this group's slot in the row.
#[derive(Debug)]
pub struct GroupVariant {
    pub tier: GroupTier,
    pub advance: f32,
    pub bounds: Rect,
    pub separator: Rect,
    pub face: GroupFace,
}

/// All interior rectangles are relative to the group's bounds.
#[derive(Debug)]
pub enum GroupFace {
    Expanded {
        content: ExpandedBox,
        /// Effective sizes in the same visible order as `content.items`.
        sizes: Vec<ControlSize>,
    },
    Collapsed(OpenerBox),
}

/// The collapsed button replaces both the commands and the launcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenerBox {
    pub target: Rect,
    pub chrome: Rect,
    pub focus: Rect,
    pub icon: Option<Rect>,
    pub label: Rect,
    pub chevron: Rect,
}

/// Intrinsic popup geometry, before anchoring or clipping. Only the outer
/// size includes shadow clearance. Content reuses Full without a separator.
#[derive(Debug)]
pub struct FlyoutBox<'a> {
    pub outer: Size,
    pub panel: Rect,
    pub content_bounds: Rect,
    pub content: &'a ExpandedBox,
}

/// One width decision. Header boxes and placed group bounds use the ribbon
/// origin. Extent and overflow apply to the inner groups row only.
#[derive(Debug)]
pub struct ClassicLayout<'a> {
    pub strip: Size,
    pub body: Size,
    pub headers: &'a [HeaderBox],
    pub marker: Option<Rect>,
    pub frame: Frame,
    pub extent: f32,
    pub overflow: f32,
    pub prefix_len: usize,
    row_start: f32,
    groups: &'a [GroupVariants],
    tiers: &'a [GroupTier],
}

#[derive(Debug)]
pub struct PlacedGroup<'a> {
    pub id: &'a GroupId,
    pub tier: GroupTier,
    pub bounds: Rect,
    pub separator: Rect,
    pub advance: f32,
    pub face: &'a GroupFace,
}

impl PlacedGroup<'_> {
    /// Translate a local face rectangle into the ribbon before mirroring or scrolling.
    pub fn place(&self, local: Rect) -> Rect {
        translate(local, self.bounds.start, self.bounds.top)
    }
}

fn translate(rect: Rect, start: f32, top: f32) -> Rect {
    Rect::new(start + rect.start, top + rect.top, rect.width, rect.height)
}

impl<'a> ClassicLayout<'a> {
    /// Visit just the selected variants. No group contents are copied.
    pub fn groups(&self) -> impl ExactSizeIterator<Item = PlacedGroup<'a>> {
        let row = self.frame.row;
        // Insets clamp to an undersized host for clipping. Keep the natural
        // origin of the contents even when that clip has no width.
        let mut start = self.row_start;
        self.groups
            .iter()
            .zip(self.tiers)
            .map(move |(group, &tier)| {
                let variant = group
                    .variants
                    .iter()
                    .find(|v| v.tier == tier)
                    .expect("the reduction plan uses this group's variants");
                let bounds = translate(variant.bounds, start, row.top);
                let separator = translate(variant.separator, start, row.top);
                start += variant.advance;
                PlacedGroup {
                    id: &group.id,
                    tier,
                    bounds,
                    separator,
                    advance: variant.advance,
                    face: &variant.face,
                }
            })
    }
}

impl MeasuredClassic {
    /// Whole host widths at the useful body thresholds, widest first.
    /// Header scrolling is independent of the body fit.
    pub fn widths(&self) -> impl DoubleEndedIterator<Item = f32> + '_ {
        self.reduction.extents().map(|width| {
            if self.base.headers.is_empty() {
                0.
            } else {
                self.metrics.body_size(Size::new(width, 0.)).width
            }
        })
    }

    pub fn groups(&self) -> &[GroupVariants] {
        &self.groups
    }

    /// Height is stable across widths, including residual overflow.
    pub fn height(&self) -> f32 {
        self.base.height()
    }

    /// The width is the whole ribbon allocation. Positive infinity requests
    /// a natural frame. Reuse the tier vector across calls, even across plans.
    pub fn arrange<'a>(
        &'a self,
        width: f32,
        scratch: &'a mut Vec<GroupTier>,
    ) -> Result<ClassicLayout<'a>, ReductionError> {
        if width.is_nan() || width < 0. {
            return Err(ReductionError::InvalidBudget);
        }
        let natural = width == f32::INFINITY;
        let host = if natural {
            self.base.strip.width.max(self.base.body.width)
        } else {
            width
        };
        let frame = self.metrics.frame(&self.base, host);
        let fit = self.reduction.fit(if natural {
            f32::INFINITY
        } else {
            frame.row.width
        })?;
        let mut body = self.base.body;
        if !self.base.headers.is_empty() {
            body.width = self
                .metrics
                .body_size(Size::new(fit.extent, frame.row.height))
                .width;
        }
        Ok(ClassicLayout {
            strip: self.base.strip,
            body,
            headers: &self.base.headers,
            marker: self.base.marker,
            frame,
            extent: fit.extent,
            overflow: fit.overflow,
            prefix_len: fit.prefix_len(),
            row_start: self.row_start,
            groups: &self.groups,
            tiers: fit.tiers(scratch),
        })
    }

    /// Return the Full content for a group with an opener candidate.
    pub fn flyout(&self, id: &GroupId) -> Option<FlyoutBox<'_>> {
        let group = self.groups.iter().find(|g| &g.id == id)?;
        if group.variants.last()?.tier != GroupTier::Collapsed {
            return None;
        }
        let full = &group.variants[0];
        let GroupFace::Expanded { content, .. } = &full.face else {
            return None;
        };
        let m = self.metrics.flyout;
        let edge = Insets::symmetric(m.border, m.border);
        let size = full.bounds.size().padded(m.padding).padded(edge);
        let panel = Rect::new(
            m.shadow_margin.start,
            m.shadow_margin.top,
            size.width,
            size.height,
        );
        Some(FlyoutBox {
            outer: size.padded(m.shadow_margin),
            panel,
            content_bounds: panel.inset(edge).inset(m.padding),
            content,
        })
    }
}

struct Probe<'a> {
    expanded: Vec<(GroupTier, MeasuredGroup<'a>)>,
    opener: Option<MeasuredOpener>,
    advances: Vec<(GroupTier, f32)>,
}

struct MeasuredOpener {
    label: Size,
    has_icon: bool,
    outer: Size,
}

impl Metrics {
    /// Measure all legal classic group variants on the selected tab.
    pub fn measure_classic(
        &self,
        session: &RibbonSession,
        host: &mut impl Measure,
    ) -> Result<MeasuredClassic, LayoutError> {
        self.measure_variants(session, host, true)
    }

    /// For hosts without flyouts. Collapse behaves as Fixed and
    /// ResizeThenCollapse as Resize. Omitted openers are never measured.
    pub fn measure_classic_inline(
        &self,
        session: &RibbonSession,
        host: &mut impl Measure,
    ) -> Result<MeasuredClassic, LayoutError> {
        self.measure_variants(session, host, false)
    }

    fn measure_variants(
        &self,
        session: &RibbonSession,
        host: &mut impl Measure,
        allow_collapse: bool,
    ) -> Result<MeasuredClassic, LayoutError> {
        let mut base = self.headers(session, host)?;
        let mut probes = Vec::new();
        let mut height: f32 = 0.;
        for group in visible_groups(session) {
            let probe = self.probe(group, session, host, allow_collapse)?;
            for (_, expanded) in &probe.expanded {
                height = height.max(expanded.height);
            }
            if let Some(opener) = &probe.opener {
                height = height.max(opener.outer.height);
            }
            probes.push(probe);
        }
        let candidates: Vec<_> = probes
            .iter()
            .map(|probe| {
                let group = probe.expanded[0].1.group;
                GroupCandidates {
                    reduction: group.reduction,
                    priority: group.reduction_priority,
                    advances: &probe.advances,
                }
            })
            .collect();
        // Tier order is generated directly from the policy. The only external
        // inputs left for the solver to reject are unrepresentable advances.
        let reduction = ReductionPlan::new(&candidates).map_err(|_| LayoutError::Overflow)?;
        let row = self.groups_row_height(height);
        if !base.headers.is_empty() {
            let width = reduction
                .fit(f32::INFINITY)
                .expect("unconstrained budget")
                .extent;
            self.size_body(&mut base, Size::new(width, row))?;
        }
        let groups = probes.into_iter().map(|p| p.finish(self, row)).collect();
        Ok(MeasuredClassic {
            metrics: *self,
            row_start: self.frame(&base, base.body.width).row.start,
            base,
            groups,
            reduction,
        })
    }

    fn probe<'a>(
        &self,
        group: &'a Group,
        session: &RibbonSession,
        host: &mut impl Measure,
        allow_collapse: bool,
    ) -> Result<Probe<'a>, LayoutError> {
        let full = self.measure_group(group, session, host)?;
        let mut advances = vec![(GroupTier::Full, full.advance)];
        let mut expanded = vec![(GroupTier::Full, full)];
        let mut opener = None;
        for &tier in &group.reduction.tiers()[1..] {
            let full = &expanded[0].1;
            if tier == GroupTier::Collapsed {
                if allow_collapse && (!full.buttons.is_empty() || full.launcher.is_some()) {
                    let measured = self.measure_opener(group, host)?;
                    let advance = measured.outer.width
                        + self.separator_margin.horizontal()
                        + self.separator_width;
                    advances.push((tier, advance));
                    opener = Some(measured);
                }
                continue;
            }

            // Compare only visible items. A hidden size change cannot create a tier.
            if expanded.iter().any(|(_, previous)| {
                previous
                    .buttons
                    .iter()
                    .all(|b| b.size == b.item.size_for(tier))
            }) {
                continue;
            }
            let mut buttons = Vec::with_capacity(full.buttons.len());
            for (i, button) in full.buttons.iter().enumerate() {
                let item = button.item;
                let size = item.size_for(tier);
                // Same occurrence, same size and same caption height budget.
                let measured = match expanded
                    .iter()
                    .map(|(_, g)| g.buttons[i])
                    .find(|b| b.size == size)
                {
                    Some(previous) => previous,
                    None => {
                        let command = session
                            .definition()
                            .command(&item.command)
                            .expect("validated command");
                        self.measure_button(item, size, &command.label, full.limit, host)?
                    }
                };
                buttons.push(measured);
            }
            let measured = self.compose(group, full.launcher, full.band, full.limit, buttons)?;
            advances.push((tier, measured.advance));
            expanded.push((tier, measured));
        }
        Ok(Probe {
            expanded,
            opener,
            advances,
        })
    }

    fn measure_opener(
        &self,
        group: &Group,
        host: &mut impl Measure,
    ) -> Result<MeasuredOpener, LayoutError> {
        let m = self.opener;
        let label = TextRequest {
            target: &Target::Group(group.id.clone()),
            label: &group.label,
            font: self.font,
            wrap: None,
        }
        .measure(host, TextRole::Opener)?;
        let has_icon = group.collapsed_icon.is_some() && host.has_group_icon(group);
        let icon = if has_icon { m.icon } else { 0. };
        let gap = if has_icon { m.label_gap } else { 0. };
        let chevron = m.chevron.padded(m.chevron_margin);
        let outer = Size::new(
            label.width.max(icon).max(chevron.width),
            icon + gap + label.height + chevron.height,
        )
        .padded(m.padding)
        .at_least(self.minimum_target())
        .padded(m.margin);
        if !outer.width.is_finite() || !outer.height.is_finite() {
            return Err(LayoutError::Overflow);
        }
        Ok(MeasuredOpener {
            label,
            has_icon,
            outer,
        })
    }
}

impl Probe<'_> {
    fn finish(self, m: &Metrics, height: f32) -> GroupVariants {
        let id = self.expanded[0].1.group.id.clone();
        let mut variants = Vec::with_capacity(self.advances.len());
        let row = Rect::new(0., 0., 0., height);
        for (tier, group) in self.expanded {
            let bounds = group.bounds(m, 0., row);
            let local = Rect::new(0., 0., bounds.width, bounds.height);
            variants.push(GroupVariant {
                tier,
                advance: group.advance,
                bounds,
                separator: m.separator(0., group.advance, row),
                face: GroupFace::Expanded {
                    content: group.arrange_content(m, local),
                    sizes: group.buttons.iter().map(|b| b.size).collect(),
                },
            });
        }
        if let Some(opener) = self.opener {
            let advance = self.advances.last().unwrap().1;
            let bounds = Rect::new(0., 0., opener.outer.width, height).inset(m.opener.margin);
            variants.push(GroupVariant {
                tier: GroupTier::Collapsed,
                advance,
                bounds,
                separator: m.separator(0., advance, row),
                face: GroupFace::Collapsed(opener.arrange(m, bounds.size())),
            });
        }
        GroupVariants { id, variants }
    }
}

impl MeasuredOpener {
    fn arrange(self, metrics: &Metrics, size: Size) -> OpenerBox {
        let m = metrics.opener;
        let target = Rect::new(0., 0., size.width, size.height);
        let content = target.inset(m.padding);
        let chevron = m.chevron.padded(m.chevron_margin);
        let above = if self.has_icon {
            m.icon + m.label_gap
        } else {
            0.
        };
        let label_height = self
            .label
            .height
            .min((content.height - above - chevron.height).max(0.));
        let stack = content.centered(Size::new(
            content.width,
            above + label_height + chevron.height,
        ));
        let icon = self.has_icon.then(|| {
            let mut rect = stack.centered(Size::new(m.icon, m.icon));
            rect.top = stack.top;
            rect
        });
        let label = stack
            .inset(Insets::new(0., above, 0., chevron.height))
            .centered(self.label);
        let mut arrow = stack.centered(m.chevron);
        arrow.top = label.top + label.height + m.chevron_margin.top;
        OpenerBox {
            target,
            chrome: target,
            focus: target.inset(Insets::symmetric(metrics.focus_inset, metrics.focus_inset)),
            icon,
            label,
            chevron: arrow,
        }
    }
}
