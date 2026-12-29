//! Synchronous value transactions. The caller owns policy and notifications.
use crate::{
    Control, Field, FieldId, FieldValue, Label, PlacementId, PlacementRef, RibbonDefinition,
    RibbonSession, SessionError, Target, ValueProblem, session::check_input,
};
use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Weak},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueReason {
    Enter,
    Pick,
    Accessibility,
    Tab,
    Blur,
}

/// A snapshot for host validation. The candidate is not yet committed.
#[derive(Debug)]
#[non_exhaustive]
pub struct ValueRequest {
    pub placement: PlacementId,
    pub field: FieldId,
    pub previous: FieldValue,
    pub candidate: FieldValue,
    pub revision: u64,
    pub reason: ValueReason,
}

/// One use only. Dropping this token abandons the proposal.
#[must_use]
#[derive(Debug)]
pub struct ValueProposal(Arc<ValueRequest>);

impl ValueProposal {
    pub fn request(&self) -> &ValueRequest {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueDecision {
    Accept,
    Replace(FieldValue),
    Reject(Label),
    Cancel,
}

/// One committed user change. The revision is the new revision.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValueChanged {
    pub placement: PlacementId,
    pub field: FieldId,
    pub previous: FieldValue,
    pub value: FieldValue,
    pub revision: u64,
    pub reason: ValueReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueOutcome {
    Accepted(ValueChanged),
    Unchanged,
    Rejected(Label),
    Canceled,
    /// Ownership, eligibility or the authoritative value changed during validation.
    Stale,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueError {
    Session(SessionError),
    NotField(PlacementId),
    ReadOnly(PlacementId),
    Invalid {
        field: FieldId,
        problem: ValueProblem,
    },
}

impl From<SessionError> for ValueError {
    fn from(error: SessionError) -> Self {
        Self::Session(error)
    }
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => error.fmt(f),
            Self::NotField(id) => write!(f, "placement {id} has no field"),
            Self::ReadOnly(id) => write!(f, "placement {id} is read-only"),
            Self::Invalid { field, problem } => {
                write!(f, "invalid value for field {field}: {problem:?}")
            }
        }
    }
}
impl std::error::Error for ValueError {}

#[derive(Debug)]
struct Committed {
    value: FieldValue,
    revision: u64,
}

impl Committed {
    fn new(field: &Field) -> Self {
        Self {
            value: field.default.clone(),
            revision: 0,
        }
    }

    fn set(&mut self, value: FieldValue) -> bool {
        if self.value == value {
            return false;
        }
        self.value = value;
        self.revision += 1;
        true
    }
}

#[derive(Debug)]
pub(crate) struct Values {
    committed: HashMap<FieldId, Committed>,
    // Identity also distinguishes different mounts and same-revision proposals.
    pending: Weak<ValueRequest>,
}

impl Values {
    pub(crate) fn new(definition: &RibbonDefinition) -> Self {
        Self {
            committed: definition
                .fields()
                .iter()
                .map(|field| (field.id.clone(), Committed::new(field)))
                .collect(),
            pending: Weak::new(),
        }
    }

    pub(crate) fn replace(&mut self, old: &RibbonDefinition, next: &RibbonDefinition) {
        self.pending = Weak::new();
        self.committed.retain(|id, _| {
            old.field(id)
                .zip(next.field(id))
                .is_some_and(|(a, b)| a.kind.compatible(&b.kind))
        });
        for field in next.fields() {
            let current = self
                .committed
                .entry(field.id.clone())
                .or_insert_with(|| Committed::new(field));
            if validate(next, field, &current.value).is_err() {
                current.set(field.default.clone());
            }
        }
    }
}

fn validate(
    definition: &RibbonDefinition,
    field: &Field,
    value: &FieldValue,
) -> Result<(), ValueError> {
    field
        .kind
        .validate(value, |item| definition.choice(&field.id, item).is_some())
        .map_err(|problem| ValueError::Invalid {
            field: field.id.clone(),
            problem,
        })
}

impl RibbonSession {
    pub fn value(&self, id: &FieldId) -> Option<&FieldValue> {
        self.values.committed.get(id).map(|current| &current.value)
    }

    pub fn revision(&self, id: &FieldId) -> Option<u64> {
        self.values
            .committed
            .get(id)
            .map(|current| current.revision)
    }

    pub fn placement_value(&self, id: &PlacementId) -> Option<&FieldValue> {
        self.value(&self.definition().resolve(id)?.field?.id)
    }

    /// Validate every host write before publishing any. The last write to a
    /// source wins, even on a disabled control. No user events are produced.
    pub fn apply_values(
        &mut self,
        writes: impl IntoIterator<Item = (FieldId, FieldValue)>,
    ) -> Result<bool, ValueError> {
        let mut staged = HashMap::new();
        for (id, value) in writes {
            let field = self
                .definition()
                .field(&id)
                .ok_or_else(|| SessionError::Unknown(Target::Field(id.clone())))?;
            validate(self.definition(), field, &value)?;
            staged.insert(id, value);
        }
        // Even a same-value host write supersedes in-flight user input.
        if self
            .values
            .pending
            .upgrade()
            .is_some_and(|p| staged.contains_key(&p.field))
        {
            self.cancel_value();
        }
        let mut changed = false;
        for (id, value) in staged {
            changed |= self
                .values
                .committed
                .get_mut(&id)
                .expect("validated field")
                .set(value);
        }
        Ok(changed)
    }

    /// Start one proposal per session, superseding any older token. Resolve
    /// synchronously after the host has examined the immutable request.
    pub fn propose_value(
        &mut self,
        placement: PlacementId,
        candidate: FieldValue,
        reason: ValueReason,
    ) -> Result<ValueProposal, ValueError> {
        let field = self.check_candidate(&placement, &candidate)?;
        let current = &self.values.committed[&field.id];
        let request = Arc::new(ValueRequest {
            placement,
            field: field.id.clone(),
            previous: current.value.clone(),
            candidate,
            revision: current.revision,
            reason,
        });
        self.values.pending = Arc::downgrade(&request);
        Ok(ValueProposal(request))
    }

    /// Force cancellation on loss of ownership, including suspension.
    pub fn cancel_value(&mut self) {
        self.values.pending = Weak::new();
    }

    pub(crate) fn cancel_ineligible_proposal(&mut self) {
        if let Some(p) = self.values.pending.upgrade()
            && self.check_candidate(&p.placement, &p.candidate).is_err()
        {
            self.cancel_value();
        }
    }

    fn check_candidate(
        &self,
        placement: &PlacementId,
        candidate: &FieldValue,
    ) -> Result<&Field, ValueError> {
        let route = self.route(placement)?;
        let field = route
            .field
            .ok_or_else(|| ValueError::NotField(placement.clone()))?;
        if self.selected_tab() != Some(&route.tab.id) {
            return Err(SessionError::InactiveTab(route.tab.id.clone()).into());
        }
        check_input(
            Target::Placement(placement.clone()),
            self.effective_state(placement, &route),
        )?;
        if let PlacementRef::Item(item) = route.placement
            && matches!(
                item.control,
                Control::TextBox {
                    read_only: true,
                    ..
                }
            )
        {
            return Err(ValueError::ReadOnly(placement.clone()));
        }
        validate(self.definition(), field, candidate)?;
        if let FieldValue::Selected(id) = candidate {
            let target = Target::Choice(field.id.clone(), id.clone());
            let state = self.state(&target)?;
            check_input(target, state)?;
        }
        Ok(field)
    }

    /// A stale reply cannot consume a newer proposal or publish its own error.
    pub fn resolve_value(
        &mut self,
        proposal: ValueProposal,
        decision: ValueDecision,
    ) -> Result<ValueOutcome, ValueError> {
        if !Weak::ptr_eq(&self.values.pending, &Arc::downgrade(&proposal.0)) {
            return Ok(ValueOutcome::Stale);
        }
        self.cancel_value();
        let request =
            Arc::into_inner(proposal.0).expect("the proposal owns the only strong reference");
        if self.revision(&request.field) != Some(request.revision)
            || self
                .check_candidate(&request.placement, &request.candidate)
                .is_err()
        {
            return Ok(ValueOutcome::Stale);
        }
        let value = match decision {
            ValueDecision::Accept => request.candidate,
            ValueDecision::Replace(value) => {
                self.check_candidate(&request.placement, &value)?;
                value
            }
            ValueDecision::Reject(reason) => return Ok(ValueOutcome::Rejected(reason)),
            ValueDecision::Cancel => return Ok(ValueOutcome::Canceled),
        };
        let current = self
            .values
            .committed
            .get_mut(&request.field)
            .expect("validated field");
        if current.value == value {
            return Ok(ValueOutcome::Unchanged);
        }
        current.set(value.clone());
        Ok(ValueOutcome::Accepted(ValueChanged {
            placement: request.placement,
            field: request.field,
            previous: request.previous,
            value,
            revision: current.revision,
            reason: request.reason,
        }))
    }
}
