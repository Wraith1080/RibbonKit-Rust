//! Option controls share their source but keep occurrence-specific input routes.
use crate::{
    CheckState, ChoiceItem, CommandId, Control, ControlSize, FieldId, FieldKind, FieldValue,
    ItemId, Placement, PlacementId, PlacementRef, RibbonSession, Target,
};

impl Placement {
    pub fn check_box(id: impl Into<PlacementId>, toggle: impl Into<CommandId>) -> Self {
        Self::with_control(id, Control::CheckBox(toggle.into()))
    }
    pub fn three_state(id: impl Into<PlacementId>, field: impl Into<FieldId>) -> Self {
        Self::with_control(id, Control::ThreeState(field.into()))
    }
    pub fn radio_set(id: impl Into<PlacementId>, field: impl Into<FieldId>) -> Self {
        Self::with_control(id, Control::RadioSet(field.into()))
    }
    /// Option labels are always present. A radio set packs its own columns.
    pub fn face_size(&self, tier: crate::GroupTier) -> ControlSize {
        match self.control {
            Control::CheckBox(_) | Control::ThreeState(_) => ControlSize::Medium,
            Control::RadioSet(_) => ControlSize::Large,
            _ => self.size_for(tier),
        }
    }
}

impl CheckState {
    pub fn next_state(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Mixed,
            Self::Mixed => Self::Off,
        }
    }
}

impl RibbonSession {
    /// Read a checkbox without changing the binary command state contract.
    pub fn check_state(&self, id: &PlacementId) -> Option<CheckState> {
        let PlacementRef::Item(item) = self.definition().resolve(id)?.placement else {
            return None;
        };
        match &item.control {
            Control::CheckBox(_) => Some(if self.placement_state(id).ok()?.checked? {
                CheckState::On
            } else {
                CheckState::Off
            }),
            Control::ThreeState(field) => match self.value(field)? {
                FieldValue::ThreeState(state) => Some(*state),
                _ => None,
            },
            _ => None,
        }
    }
    pub fn selected_item(&self, field: &FieldId) -> Option<&ItemId> {
        match self.value(field)? {
            FieldValue::Selected(id) => Some(id),
            _ => None,
        }
    }
    /// Visible choices in authored order, paired with their local availability.
    pub fn radio_items<'a>(
        &'a self,
        field: &'a FieldId,
    ) -> impl DoubleEndedIterator<Item = (&'a ChoiceItem, bool)> + Clone {
        let items = match self.definition().field(field).map(|f| &f.kind) {
            Some(FieldKind::Choice(c)) => c.items.as_slice(),
            _ => &[],
        };
        items.iter().filter_map(move |item| {
            let state = self
                .state(&Target::Choice(field.clone(), item.id.clone()))
                .ok()?;
            state.visible.then_some((item, state.enabled))
        })
    }
    /// The selected eligible member, otherwise the first eligible member.
    pub fn radio_entry(&self, field: &FieldId) -> Option<ItemId> {
        let selected = self.selected_item(field);
        let mut first = None;
        for (item, enabled) in self.radio_items(field) {
            if enabled {
                if Some(&item.id) == selected {
                    return Some(item.id.clone());
                }
                first.get_or_insert_with(|| item.id.clone());
            }
        }
        first
    }
    /// Logical arrow navigation wraps, ignoring unavailable members.
    pub fn radio_neighbor(
        &self,
        field: &FieldId,
        current: &ItemId,
        reverse: bool,
    ) -> Option<ItemId> {
        let items = self
            .radio_items(field)
            .filter_map(|(item, enabled)| enabled.then_some(&item.id));
        fn step<'a>(
            mut items: impl Iterator<Item = &'a ItemId> + Clone,
            current: &ItemId,
        ) -> Option<ItemId> {
            let first = items.clone().next()?;
            items.find(|id| *id == current)?;
            Some(items.next().unwrap_or(first).clone())
        }
        if reverse {
            step(items.rev(), current)
        } else {
            step(items, current)
        }
    }
}
