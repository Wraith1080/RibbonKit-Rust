//! Field catalogs are authored once. Sessions store only values and overrides.
use crate::{Control, FieldId, ItemId, Label, SectionId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub id: FieldId,
    pub label: Label,
    pub kind: FieldKind,
    pub default: FieldValue,
}

impl Field {
    pub fn new(
        id: impl Into<FieldId>,
        label: impl Into<String>,
        kind: FieldKind,
        default: FieldValue,
    ) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            kind,
            default,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldKind {
    Text,
    ThreeState,
    Choice(ChoiceCatalog),
}

/// Empty selection and custom text (including the empty string) are distinct.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldValue {
    Text(String),
    ThreeState(CheckState),
    Empty,
    Selected(ItemId),
    CustomText(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Off,
    On,
    Mixed,
}

/// Categories and choices retain their authored order. Item IDs are local to
/// the field. A category contains no independent selection or command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChoiceCatalog {
    pub categories: Vec<ChoiceCategory>,
    pub items: Vec<ChoiceItem>,
    pub allow_empty: bool,
    pub allow_custom_text: bool,
}

impl ChoiceCatalog {
    pub fn new(items: impl IntoIterator<Item = ChoiceItem>) -> Self {
        Self {
            items: items.into_iter().collect(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceCategory {
    pub id: SectionId,
    pub label: Label,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceItem {
    pub id: ItemId,
    pub label: Label,
    pub secondary: Option<Label>,
    pub category: Option<SectionId>,
    pub icon: Option<String>,
    pub visual_key: Option<String>,
}

impl ChoiceItem {
    pub fn new(id: impl Into<ItemId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            secondary: None,
            category: None,
            icon: None,
            visual_key: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueProblem {
    WrongKind,
    UnknownItem,
    EmptyNotAllowed,
    CustomTextNotAllowed,
    Multiline,
}

impl FieldKind {
    pub(crate) fn compatible(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    pub(crate) fn supports(&self, control: &Control) -> bool {
        match (self, control) {
            (Self::Text, Control::TextBox { .. }) | (Self::ThreeState, Control::ThreeState(_)) => {
                true
            }
            (Self::Choice(catalog), Control::RadioSet(_) | Control::Gallery(_)) => {
                !catalog.allow_custom_text
            }
            (Self::Choice(catalog), Control::ComboBox { editable, .. }) => {
                *editable || !catalog.allow_custom_text
            }
            _ => false,
        }
    }

    // Shared by authoring, programmatic writes, replacement and user input.
    // Index lookup is supplied by the draft validator or the built definition.
    pub(crate) fn validate(
        &self,
        value: &FieldValue,
        contains: impl FnOnce(&ItemId) -> bool,
    ) -> Result<(), ValueProblem> {
        match (self, value) {
            (Self::Text, FieldValue::Text(text)) => single_line(text),
            (Self::ThreeState, FieldValue::ThreeState(_)) => Ok(()),
            (Self::Choice(c), FieldValue::Empty) => c
                .allow_empty
                .then_some(())
                .ok_or(ValueProblem::EmptyNotAllowed),
            (Self::Choice(_), FieldValue::Selected(id)) => {
                contains(id).then_some(()).ok_or(ValueProblem::UnknownItem)
            }
            (Self::Choice(c), FieldValue::CustomText(text)) if c.allow_custom_text => {
                single_line(text)
            }
            (Self::Choice(_), FieldValue::CustomText(_)) => Err(ValueProblem::CustomTextNotAllowed),
            _ => Err(ValueProblem::WrongKind),
        }
    }
}

fn single_line(text: &str) -> Result<(), ValueProblem> {
    if text.contains(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}']) {
        Err(ValueProblem::Multiline)
    } else {
        Ok(())
    }
}
