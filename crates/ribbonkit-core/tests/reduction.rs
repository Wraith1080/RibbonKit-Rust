use ribbonkit_core::{
    GroupReduction::{self, Collapse, Fixed, Resize, ResizeThenCollapse},
    GroupTier::{self, Collapsed, Full, Intermediate, Smallest},
    reduction::{GroupCandidates, ReductionError as Error, ReductionPlan},
};

fn group(
    reduction: GroupReduction,
    priority: Option<i32>,
    advances: &[(GroupTier, f32)],
) -> GroupCandidates<'_> {
    GroupCandidates {
        reduction,
        priority,
        advances,
    }
}

#[test]
fn modes_allow_only_their_own_tiers_in_order() {
    assert_eq!(Fixed.tiers(), [Full]);
    assert_eq!(Collapse.tiers(), [Full, Collapsed]);
    assert_eq!(Resize.tiers(), [Full, Intermediate, Smallest]);
    assert_eq!(
        ResizeThenCollapse.tiers(),
        [Full, Intermediate, Smallest, Collapsed]
    );

    // Measurement can omit an identical intermediate or a disabled opener.
    let plan = ReductionPlan::new(&[
        group(ResizeThenCollapse, None, &[(Full, 100.), (Smallest, 50.)]),
        group(Collapse, Some(1), &[(Full, 80.)]),
    ])
    .unwrap();
    let fit = plan.fit(0.).unwrap();
    assert_eq!(fit.tiers(&mut vec![]), [Smallest, Full]);
    assert_eq!((fit.extent, fit.overflow), (130., 130.));
}

#[test]
fn numerical_fixture_keeps_the_largest_fit_at_every_boundary_in_both_directions() {
    let groups = [
        group(
            Resize,
            None,
            &[(Full, 160.), (Intermediate, 120.), (Smallest, 80.)],
        ),
        group(
            ResizeThenCollapse,
            Some(0),
            &[
                (Full, 120.),
                (Intermediate, 130.),
                (Smallest, 90.),
                (Collapsed, 60.),
            ],
        ),
        group(Fixed, Some(i32::MAX), &[(Full, 50.)]),
    ];
    let plan = ReductionPlan::new(&groups).unwrap();
    let points = [
        (330., [Full, Full, Full]),
        (300., [Full, Smallest, Full]),
        (270., [Full, Collapsed, Full]),
        (230., [Intermediate, Collapsed, Full]),
        (190., [Smallest, Collapsed, Full]),
    ];
    let mut tiers = Vec::with_capacity(groups.len());
    let storage = tiers.as_ptr();
    let mut budgets = vec![f32::INFINITY, 330., 329., 300., 299., 269., 190., 180., 0.];
    for (width, _) in points {
        budgets.extend([width + 0.25, width, width - 0.25]);
    }
    budgets.sort_by(|a, b| b.total_cmp(a));
    for &budget in budgets.iter().chain(budgets.iter().rev()) {
        let prefix = points
            .iter()
            .position(|&(width, _)| width <= budget)
            .unwrap_or(4);
        let (extent, expected) = points[prefix];
        let fit = plan.fit(budget).unwrap();
        assert_eq!(fit.prefix_len(), prefix, "budget {budget}");
        assert_eq!(fit.tiers(&mut tiers), expected, "budget {budget}");
        assert_eq!(fit.extent, extent);
        assert_eq!(fit.overflow, (extent - budget).max(0.));
        assert_eq!(tiers.as_ptr(), storage);
    }
}

#[test]
fn explicit_priorities_ignore_width_then_unset_groups_use_full_width() {
    let plan = ReductionPlan::new(&[
        group(Collapse, None, &[(Full, 120.), (Collapsed, 110.)]),
        group(Collapse, Some(0), &[(Full, 80.), (Collapsed, 70.)]),
        group(Collapse, Some(i32::MIN), &[(Full, 70.), (Collapsed, 60.)]),
        group(Collapse, Some(0), &[(Full, 30.), (Collapsed, 20.)]),
        group(Collapse, Some(i32::MAX), &[(Full, 20.), (Collapsed, 10.)]),
        group(Collapse, None, &[(Full, 120.), (Collapsed, 110.)]),
        group(Collapse, None, &[(Full, 90.), (Collapsed, 80.)]),
    ])
    .unwrap();
    let mut expected = [Full; 7];
    let mut width = 530.;
    for index in [4, 3, 1, 2, 5, 0, 6] {
        width -= 10.;
        expected[index] = Collapsed;
        assert_eq!(plan.fit(width).unwrap().tiers(&mut vec![]), expected);
    }
}

#[test]
fn compare_each_step_to_the_last_accepted_width_and_exhaust_one_group() {
    let plan = ReductionPlan::new(&[
        group(
            ResizeThenCollapse,
            None,
            &[
                (Full, 120.),
                (Intermediate, 90.),
                (Smallest, 100.),
                (Collapsed, 60.),
            ],
        ),
        group(
            ResizeThenCollapse,
            None,
            &[
                (Full, 110.),
                (Intermediate, 110.),
                (Smallest, 80.),
                (Collapsed, 80.),
            ],
        ),
        group(
            ResizeThenCollapse,
            Some(4),
            &[
                (Full, 100.),
                (Intermediate, 100.),
                (Smallest, 125.),
                (Collapsed, 101.),
            ],
        ),
    ])
    .unwrap();
    let mut tiers = vec![];
    assert_eq!(
        plan.fit(300.).unwrap().tiers(&mut tiers),
        [Intermediate, Full, Full]
    );
    assert_eq!(
        plan.fit(299.).unwrap().tiers(&mut tiers),
        [Collapsed, Full, Full]
    );
    let last = plan.fit(239.).unwrap();
    assert_eq!(last.tiers(&mut tiers), [Collapsed, Smallest, Full]);
    assert_eq!(
        (last.extent, last.overflow, last.prefix_len()),
        (240., 1., 3)
    );
}

#[test]
fn empty_fixed_zero_and_unconstrained_rows_report_true_extents() {
    let mut tiers = vec![Collapsed; 5];
    let empty = ReductionPlan::new(&[]).unwrap();
    let fit = empty.fit(0.).unwrap();
    assert_eq!((fit.extent, fit.overflow), (0., 0.));
    assert!(fit.tiers(&mut tiers).is_empty());
    let fixed = ReductionPlan::new(&[
        group(Fixed, None, &[(Full, 700.)]),
        group(Fixed, Some(1), &[(Full, 0.)]),
    ])
    .unwrap();
    for budget in [400., 400., 0., 700., f32::INFINITY, 400.] {
        let fit = fixed.fit(budget).unwrap();
        assert_eq!(fit.tiers(&mut tiers), [Full, Full]);
        assert_eq!(fit.extent, 700.);
        assert_eq!(fit.overflow, (700. - budget).max(0.));
    }
    let zero =
        ReductionPlan::new(&[group(Collapse, None, &[(Full, 20.), (Collapsed, 0.)])]).unwrap();
    assert_eq!(zero.fit(0.).unwrap().tiers(&mut tiers), [Collapsed]);
    assert_eq!(zero.fit(f32::INFINITY).unwrap().tiers(&mut tiers), [Full]);
}

#[test]
fn fractional_roundoff_does_not_cause_reduction_or_phantom_overflow() {
    let plan = ReductionPlan::new(&[
        group(Fixed, None, &[(Full, 0.1)]),
        group(
            Resize,
            None,
            &[
                (Full, 0.6),
                (Intermediate, 0.6_f32.next_down()),
                (Smallest, 0.4),
            ],
        ),
    ])
    .unwrap();
    let mut tiers = vec![];
    // Both sums, accumulated in f64, exceed their respective f32 budgets.
    assert_eq!(plan.fit(0.7).unwrap().tiers(&mut tiers), [Full, Full]);
    let reduced = plan.fit(0.6999).unwrap();
    assert_eq!(reduced.tiers(&mut tiers), [Full, Smallest]);
    assert_eq!(reduced.prefix_len(), 1);
    assert_eq!(plan.fit(0.5).unwrap().overflow, 0.);
    assert!((plan.fit(0.4999).unwrap().overflow - 0.0001).abs() < 1e-7);
}

#[test]
fn very_large_savings_do_not_cancel_small_groups_or_lose_prefix_changes() {
    let plan = ReductionPlan::new(&[
        group(Collapse, Some(1), &[(Full, 30.), (Collapsed, 10.)]),
        group(Collapse, None, &[(Full, 1e30), (Collapsed, 60.)]),
        group(Fixed, None, &[(Full, 0.25)]),
        group(Resize, None, &[(Full, 10.), (Intermediate, 5.)]),
    ])
    .unwrap();
    let mut tiers = vec![];
    assert_eq!(plan.fit(1e30).unwrap().tiers(&mut tiers), [Full; 4]);
    assert_eq!(
        plan.fit(80.25).unwrap().tiers(&mut tiers),
        [Collapsed, Collapsed, Full, Full]
    );
    let fit = plan.fit(75.).unwrap();
    assert_eq!(
        fit.tiers(&mut tiers),
        [Collapsed, Collapsed, Full, Intermediate]
    );
    assert_eq!((fit.extent, fit.overflow), (75.25, 0.25));
}

#[test]
fn residual_overflow_exhausts_steps_even_below_the_precision_of_the_total() {
    let plan = ReductionPlan::new(&[
        group(Fixed, None, &[(Full, 1e30)]),
        group(Collapse, None, &[(Full, 50.), (Collapsed, 10.)]),
    ])
    .unwrap();
    let mut tiers = vec![];
    assert_eq!(plan.fit(1e30).unwrap().tiers(&mut tiers), [Full, Full]);
    let fit = plan.fit(0.).unwrap();
    assert_eq!(fit.tiers(&mut tiers), [Full, Collapsed]);
    assert_eq!((fit.extent, fit.overflow), (1e30, 1e30));
}

#[test]
fn reject_missing_repeated_reversed_and_disallowed_tiers_with_indices() {
    let invalid = |mode, candidates: &[(GroupTier, f32)]| {
        ReductionPlan::new(&[
            group(Fixed, None, &[(Full, 0.)]),
            group(mode, Some(1), candidates),
        ])
        .unwrap_err()
    };
    assert_eq!(invalid(Resize, &[]), Error::MissingFull { group: 1 });
    assert_eq!(
        invalid(Collapse, &[(Collapsed, 1.)]),
        Error::MissingFull { group: 1 }
    );
    for (mode, tier) in [
        (Fixed, Collapsed),
        (Resize, Collapsed),
        (Collapse, Intermediate),
        (ResizeThenCollapse, Full),
    ] {
        assert_eq!(
            invalid(mode, &[(Full, 1.), (tier, 0.)]),
            Error::InvalidTier {
                group: 1,
                candidate: 1
            }
        );
    }
    for tier in [Intermediate, Smallest] {
        assert_eq!(
            invalid(Resize, &[(Full, 1.), (Smallest, 1.), (tier, 1.)]),
            Error::InvalidTier {
                group: 1,
                candidate: 2
            }
        );
    }
}

#[test]
fn validate_unused_candidates_totals_and_budgets_even_on_empty_rows() {
    for bad in [-0.01, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
        let invalid = ReductionPlan::new(&[
            group(Fixed, None, &[(Full, 10.)]),
            group(Collapse, None, &[(Full, 0.), (Collapsed, bad)]),
        ]);
        assert_eq!(
            invalid.unwrap_err(),
            Error::InvalidAdvance {
                group: 1,
                candidate: 1
            }
        );
        let invalid = ReductionPlan::new(&[group(Fixed, None, &[(Full, bad)])]);
        assert_eq!(
            invalid.unwrap_err(),
            Error::InvalidAdvance {
                group: 0,
                candidate: 0
            }
        );
    }
    let empty = ReductionPlan::new(&[]).unwrap();
    for bad in [-0.01, f32::NEG_INFINITY, f32::NAN] {
        assert_eq!(empty.fit(bad).unwrap_err(), Error::InvalidBudget);
    }
    let huge = group(Collapse, None, &[(Full, f32::MAX), (Collapsed, 0.)]);
    let half = group(Fixed, None, &[(Full, f32::MAX / 2.)]);
    let unit = group(Fixed, None, &[(Full, 1.)]);
    assert_eq!(
        ReductionPlan::new(&[half, unit, half]).unwrap_err(),
        Error::ExtentOverflow
    );
    assert_eq!(
        ReductionPlan::new(&[half, half])
            .unwrap()
            .fit(0.)
            .unwrap()
            .extent,
        f32::MAX
    );
    for groups in [[huge, huge], [huge, unit], [unit, huge]] {
        assert_eq!(
            ReductionPlan::new(&groups).unwrap_err(),
            Error::ExtentOverflow
        );
    }
    let plan = ReductionPlan::new(&[huge]).unwrap();
    assert_eq!(plan.fit(f32::MAX).unwrap().extent, f32::MAX);
    assert_eq!(plan.fit(0.).unwrap().extent, 0.);
}

// Deliberately recompute the whole row after each step. Inputs in this sweep
// are small multiples of a quarter pixel, so comparisons can be exact.
fn reference(groups: &[GroupCandidates<'_>], budget: f32) -> (Vec<GroupTier>, f32) {
    let mut chosen: Vec<_> = groups.iter().map(|g| g.advances[0]).collect();
    let mut remaining: Vec<_> = (0..groups.len()).collect();
    let extent = |row: &[(GroupTier, f32)]| row.iter().map(|item| item.1).sum::<f32>();
    while extent(&chosen) > budget && !remaining.is_empty() {
        // Pick the last group with the highest explicit priority, or scan
        // from the end for the widest group when no priorities remain.
        let index =
            if let Some(priority) = remaining.iter().filter_map(|&i| groups[i].priority).max() {
                remaining
                    .iter()
                    .rposition(|&i| groups[i].priority == Some(priority))
                    .unwrap()
            } else {
                let widest = remaining.iter().map(|&i| chosen[i].1).fold(0., f32::max);
                remaining
                    .iter()
                    .rposition(|&i| chosen[i].1 == widest)
                    .unwrap()
            };
        let i = remaining.remove(index);
        for &candidate in groups[i].advances {
            if candidate.1 < chosen[i].1 {
                chosen[i] = candidate;
                if extent(&chosen) <= budget {
                    break;
                }
            }
        }
    }
    (chosen.iter().map(|item| item.0).collect(), extent(&chosen))
}

#[test]
fn compiled_plan_matches_fresh_greedy_sweeps_after_reordering() {
    let mut groups = [
        group(
            ResizeThenCollapse,
            None,
            &[
                (Full, 64.),
                (Intermediate, 48.25),
                (Smallest, 32.),
                (Collapsed, 16.),
            ],
        ),
        group(
            Resize,
            Some(-2),
            &[(Full, 45.), (Intermediate, 45.), (Smallest, 30.)],
        ),
        group(Collapse, None, &[(Full, 64.), (Collapsed, 33.)]),
        group(Fixed, Some(100), &[(Full, 30.25)]),
        group(
            ResizeThenCollapse,
            Some(-2),
            &[
                (Full, 54.),
                (Intermediate, 77.),
                (Smallest, 42.),
                (Collapsed, 44.),
            ],
        ),
        group(Collapse, Some(0), &[(Full, 20.5), (Collapsed, 10.)]),
        group(
            Resize,
            None,
            &[(Full, 57.5), (Intermediate, 20.), (Smallest, 10.)],
        ),
    ];
    let mut tiers = Vec::new();
    for _ in 0..groups.len() {
        let plan = ReductionPlan::new(&groups).unwrap();
        for quarter in (0..=1400).chain((0..1400).rev()) {
            let budget = quarter as f32 / 4.;
            let (expected, extent) = reference(&groups, budget);
            let fit = plan.fit(budget).unwrap();
            assert_eq!(fit.tiers(&mut tiers), expected, "budget {budget}");
            assert_eq!(fit.extent, extent);
            assert_eq!(fit.overflow, (extent - budget).max(0.));
        }
        groups.rotate_left(1);
    }
}
