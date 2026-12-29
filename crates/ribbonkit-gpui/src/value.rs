//! Bridge synchronous core transactions across a GPUI entity borrow.
use crate::Ribbon;
use gpui::{App, Context, EventEmitter, WeakEntity, Window};
use ribbonkit_core::{
    FieldId, FieldValue, PlacementId, ValueChanged, ValueDecision, ValueError, ValueOutcome,
    ValueReason, ValueRequest,
};
use std::rc::Rc;

pub(super) type Policy = Rc<dyn Fn(&ValueRequest, &mut Window, &mut App) -> ValueDecision>;

impl EventEmitter<ValueChanged> for Ribbon {}

impl Ribbon {
    /// Validate a proposed change synchronously, outside the ribbon's update.
    /// Capture weak handles to the host and ribbon to avoid ownership cycles.
    pub fn set_value_policy(
        &mut self,
        policy: impl Fn(&ValueRequest, &mut Window, &mut App) -> ValueDecision + 'static,
    ) {
        self.session.cancel_value();
        self.value_policy = Some(Rc::new(policy));
    }

    /// Restore managed acceptance of valid proposals.
    pub fn clear_value_policy(&mut self) {
        self.session.cancel_value();
        self.value_policy = None;
    }

    /// Publish authoritative host values without clicks or user change events.
    pub fn apply_values(
        &mut self,
        writes: impl IntoIterator<Item = (FieldId, FieldValue)>,
        cx: &mut Context<Self>,
    ) -> Result<bool, ValueError> {
        let changed = self.session.apply_values(writes)?;
        if changed {
            self.radio_focus = None;
            cx.notify();
        }
        Ok(changed)
    }

    /// Offer one input using a weak mount handle. Call from outside its update.
    /// Subscribe to [`ValueChanged`] for committed user changes only.
    pub fn propose_value(
        ribbon: &WeakEntity<Self>,
        placement: PlacementId,
        candidate: FieldValue,
        reason: ValueReason,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<ValueOutcome, ValueError> {
        let prepared = ribbon.update(cx, |this, _| {
            if this.suspended {
                return None;
            }
            let target = ribbonkit_core::Target::Placement(placement.clone());
            let mount = this
                .handles
                .contains_key(&target)
                .then(|| this.value_mount(&target));
            Some(
                this.session
                    .propose_value(placement, candidate, reason)
                    .map(|p| (p, this.value_policy.clone(), target, mount)),
            )
        });
        let Ok(Some(prepared)) = prepared else {
            return Ok(ValueOutcome::Stale);
        };
        let (proposal, policy, target, mount) = prepared?;
        let decision = policy.map_or(ValueDecision::Accept, |validate| {
            validate(proposal.request(), window, cx)
        });
        // The host may have replaced, suspended or destroyed the entire mount.
        ribbon
            .update(cx, |this, cx| {
                if let Some(previous) = mount
                    && (!this.handles.contains_key(&target)
                        || this.value_mount(&target) != previous)
                {
                    // Only retire this token. A reentrant policy may have started another.
                    let _ = this
                        .session
                        .resolve_value(proposal, ValueDecision::Cancel)?;
                    return Ok(ValueOutcome::Stale);
                }
                let outcome = this.session.resolve_value(proposal, decision)?;
                if let ValueOutcome::Accepted(change) = &outcome {
                    this.radio_focus = None;
                    cx.notify();
                    cx.emit(change.clone());
                }
                Ok(outcome)
            })
            .unwrap_or(Ok(ValueOutcome::Stale))
    }

    fn value_mount(&self, target: &ribbonkit_core::Target) -> (Option<u64>, Option<u64>) {
        (
            self.temporary_epoch(),
            self.surface(target).map(|f| f.epoch),
        )
    }
}
