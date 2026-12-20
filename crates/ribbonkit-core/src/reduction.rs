//! Fit a row of measured groups without retaining widgets, IDs or session state.
//!
//! Build one [`ReductionPlan`] per set of measurements. Keep the same visible
//! group order when interpreting [`Fit::tiers`].
//!
//! ```
//! use ribbonkit_core::{GroupReduction, GroupTier::{Full, Collapsed}};
//! use ribbonkit_core::reduction::{GroupCandidates, ReductionPlan};
//!
//! let plan = ReductionPlan::new(&[GroupCandidates {
//!     reduction: GroupReduction::Collapse,
//!     priority: None,
//!     advances: &[(Full, 120.), (Collapsed, 60.)],
//! }])?;
//! let mut tiers = Vec::new();
//! let fit = plan.fit(50.)?;
//! assert_eq!(fit.tiers(&mut tiers), [Collapsed]);
//! assert_eq!((fit.extent, fit.overflow), (60., 10.));
//! assert_eq!(plan.fit(120.)?.tiers(&mut tiers), [Full]);
//! # Ok::<(), ribbonkit_core::reduction::ReductionError>(())
//! ```

use crate::{GroupReduction, GroupTier};
use std::fmt;

/// One visible group. Include margins and separators in each logical advance.
/// Start with Full and follow [`GroupReduction::tiers`] in order. A caller
/// may omit redundant variants or an unavailable collapsed representation.
#[derive(Clone, Copy, Debug)]
pub struct GroupCandidates<'a> {
    pub reduction: GroupReduction,
    pub priority: Option<i32>,
    pub advances: &'a [(GroupTier, f32)],
}

impl GroupCandidates<'_> {
    fn validate(&self, group: usize) -> Result<f64, ReductionError> {
        let Some(&(GroupTier::Full, width)) = self.advances.first() else {
            return Err(ReductionError::MissingFull { group });
        };
        let mut allowed = self.reduction.tiers().iter();
        for (candidate, &(tier, advance)) in self.advances.iter().enumerate() {
            if !allowed.any(|&next| next == tier) {
                return Err(ReductionError::InvalidTier { group, candidate });
            }
            if !advance.is_finite() || advance < 0. {
                return Err(ReductionError::InvalidAdvance { group, candidate });
            }
        }
        Ok(f64::from(width))
    }
}

/// Group and candidate indices refer to the supplied slices and start at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReductionError {
    MissingFull { group: usize },
    InvalidTier { group: usize, candidate: usize },
    InvalidAdvance { group: usize, candidate: usize },
    ExtentOverflow,
    InvalidBudget,
}

impl fmt::Display for ReductionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFull { group } => write!(f, "group {group} must start at Full"),
            Self::InvalidTier { group, candidate } => {
                write!(
                    f,
                    "group {group} has an unexpected tier at candidate {candidate}"
                )
            }
            Self::InvalidAdvance { group, candidate } => {
                write!(
                    f,
                    "group {group} has an invalid advance at candidate {candidate}"
                )
            }
            Self::ExtentOverflow => f.write_str("row extent exceeds the logical pixel range"),
            Self::InvalidBudget => f.write_str("width must be nonnegative or positive infinity"),
        }
    }
}

impl std::error::Error for ReductionError {}

#[derive(Debug)]
struct Breakpoint {
    extent: f64,
    prefix: usize,
}

/// Immutable width thresholds and the changes needed to reach them.
/// Storage is linear, with at most three changes per group.
#[derive(Debug)]
pub struct ReductionPlan {
    groups: usize,
    changes: Vec<(usize, GroupTier)>,
    breakpoints: Vec<Breakpoint>,
}

/// A choice for one budget. Extent is the unclipped advance in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Fit<'a> {
    pub extent: f32,
    pub overflow: f32,
    groups: usize,
    changes: &'a [(usize, GroupTier)],
}

impl Fit<'_> {
    /// Within one plan, equal prefix lengths mean identical presentations.
    pub fn prefix_len(&self) -> usize {
        self.changes.len()
    }

    /// Materialize the chosen tiers in input order, reusing caller storage.
    /// A previous fit, even from another plan, cannot influence the result.
    pub fn tiers<'a>(&self, scratch: &'a mut Vec<GroupTier>) -> &'a [GroupTier] {
        scratch.clear();
        scratch.resize(self.groups, GroupTier::Full);
        for &(index, tier) in self.changes {
            scratch[index] = tier;
        }
        scratch
    }
}

// One relative f32 epsilon at the larger advance absorbs input rounding.
// Only the right operand may be infinite (an unconstrained budget).
fn exceeds(advance: f64, limit: f64) -> bool {
    advance - limit > advance * f64::from(f32::EPSILON)
}

impl ReductionPlan {
    /// Validate every supplied tier, then compile the reduction order once.
    /// Supply only visible groups, in authored order, including disabled ones.
    pub fn new(groups: &[GroupCandidates<'_>]) -> Result<Self, ReductionError> {
        let mut order = Vec::new();
        let mut full = 0.;
        let mut roundoff = 0.;
        let mut minimum = 0.;
        for (index, group) in groups.iter().enumerate() {
            let width = group.validate(index)?;
            // Neumaier summation preserves small contributions when checking
            // the logical limit, e.g. MAX / 2 + 1 + MAX / 2.
            let sum = full + width;
            roundoff += width.min(full) - (sum - width.max(full));
            full = sum;
            if group.advances.len() == 1 {
                minimum += width;
            } else {
                order.push(index);
            }
        }
        if roundoff > f64::from(f32::MAX) - full {
            return Err(ReductionError::ExtentOverflow);
        }

        // Descending Option puts every Some (including i32::MIN) before None.
        // Width breaks ties only in the unprioritized part of the order.
        order.sort_unstable_by(|&a, &b| {
            let left = groups[a];
            let right = groups[b];
            match (left.priority, right.priority) {
                (None, None) => right.advances[0].1.total_cmp(&left.advances[0].1),
                (l, r) => r.cmp(&l),
            }
            .then_with(|| b.cmp(&a))
        });

        let mut changes = Vec::new();
        let mut savings = Vec::new();
        for index in order {
            let advances = groups[index].advances;
            let mut current = f64::from(advances[0].1);
            for &(tier, width) in &advances[1..] {
                let width = f64::from(width);
                if exceeds(current, width) {
                    changes.push((index, tier));
                    savings.push(current - width);
                    current = width;
                }
            }
            minimum += current;
        }

        // Sum backwards from the actual minimum. Subtracting a very large
        // saving from Full can erase the contribution of small fixed groups.
        let mut extent = minimum;
        let mut breakpoints = Vec::with_capacity(changes.len() + 1);
        for (prefix, saving) in savings.into_iter().enumerate().rev() {
            let wider = extent + saving;
            // If a saving disappears at this magnitude, keep the shorter
            // prefix for that extent. Later prefixes still include the change.
            if wider > extent {
                breakpoints.push(Breakpoint {
                    extent,
                    prefix: prefix + 1,
                });
            }
            extent = wider;
        }
        breakpoints.push(Breakpoint { extent, prefix: 0 });
        breakpoints.reverse();
        Ok(Self {
            groups: groups.len(),
            changes,
            breakpoints,
        })
    }

    /// Unclipped row extents in reduction order, starting at Full.
    /// Rounding to logical pixels can coalesce adjacent breakpoints.
    pub fn extents(&self) -> impl DoubleEndedIterator<Item = f32> + '_ {
        self.breakpoints.iter().map(|point| point.extent as f32)
    }

    /// Find the first fitting prefix in logarithmic time without allocating.
    /// Zero is legal. Positive infinity always selects Full.
    pub fn fit(&self, available: f32) -> Result<Fit<'_>, ReductionError> {
        if available.is_nan() || available < 0. {
            return Err(ReductionError::InvalidBudget);
        }
        let budget = f64::from(available);
        let first_fit = self
            .breakpoints
            .partition_point(|point| exceeds(point.extent, budget));
        let (extent, prefix, overflow) = if let Some(point) = self.breakpoints.get(first_fit) {
            (point.extent, point.prefix, 0.)
        } else {
            // Exhaust even the changes too small to produce a distinct
            // breakpoint next to a very large fixed group.
            let minimum = self.breakpoints.last().unwrap().extent;
            (minimum, self.changes.len(), minimum - budget)
        };
        Ok(Fit {
            extent: extent as f32,
            overflow: overflow as f32,
            groups: self.groups,
            changes: &self.changes[..prefix],
        })
    }
}
