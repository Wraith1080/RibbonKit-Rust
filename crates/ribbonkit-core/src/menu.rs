//! Owned menu data. Only command rows, branch rows and their root placements
//! have occurrence IDs. The heading and section dividers are never actions.
use crate::{CommandId, FieldId, Label, PlacementId, SectionId};

/// Includes the root menu. Each level can contain any number of siblings.
pub const MAX_MENU_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Control {
    Button(CommandId),
    CheckBox(CommandId),
    ThreeState(FieldId),
    RadioSet(FieldId),
    TextBox {
        field: FieldId,
        read_only: bool,
    },
    ComboBox {
        field: FieldId,
        editable: bool,
    },
    Gallery(FieldId),
    DropDown {
        label: Label,
        menu: Menu,
    },
    Split {
        primary: CommandId,
        layout: SplitLayout,
        menu: Menu,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitLayout {
    #[default]
    Horizontal,
    /// Only Large uses the vertical arrangement. Smaller copies stay horizontal.
    Vertical,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menu {
    pub heading: Option<Label>,
    pub entries: Vec<MenuEntry>,
}

impl Menu {
    pub fn new(entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        Self {
            heading: None,
            entries: entries.into_iter().collect(),
        }
    }

    pub fn rows(&self) -> impl Iterator<Item = &MenuRow> {
        self.entries.iter().filter_map(MenuEntry::row)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuEntry {
    Row(Box<MenuRow>),
    /// Starts a flat section in this menu. IDs are local to this level.
    Section {
        id: SectionId,
        label: Label,
    },
    Separator,
}

impl MenuEntry {
    pub fn row(&self) -> Option<&MenuRow> {
        match self {
            Self::Row(row) => Some(row),
            Self::Section { .. } | Self::Separator => None,
        }
    }
}

impl From<MenuRow> for MenuEntry {
    fn from(row: MenuRow) -> Self {
        Self::Row(Box::new(row))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRow {
    pub id: PlacementId,
    pub action: MenuAction,
    pub help: Option<Label>,
    pub icon: Option<String>,
    pub large_icon: Option<String>,
    pub slot: Option<MenuSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuAction {
    /// Without an override, display the source command's label.
    Command {
        command: CommandId,
        label: Option<Label>,
    },
    Branch {
        label: Label,
        menu: Menu,
    },
}

impl MenuRow {
    pub fn command(id: impl Into<PlacementId>, command: impl Into<CommandId>) -> Self {
        Self::new(
            id,
            MenuAction::Command {
                command: command.into(),
                label: None,
            },
        )
    }

    pub fn branch(id: impl Into<PlacementId>, label: impl Into<String>, menu: Menu) -> Self {
        Self::new(
            id,
            MenuAction::Branch {
                label: Label::new(label),
                menu,
            },
        )
    }

    pub fn new(id: impl Into<PlacementId>, action: MenuAction) -> Self {
        Self {
            id: id.into(),
            action,
            help: None,
            icon: None,
            large_icon: None,
            slot: None,
        }
    }

    pub fn command_id(&self) -> Option<&CommandId> {
        match &self.action {
            MenuAction::Command { command, .. } => Some(command),
            MenuAction::Branch { .. } => None,
        }
    }

    pub fn menu(&self) -> Option<&Menu> {
        match &self.action {
            MenuAction::Branch { menu, .. } => Some(menu),
            MenuAction::Command { .. } => None,
        }
    }

    pub(crate) fn label(&self) -> Option<&Label> {
        match &self.action {
            MenuAction::Command { label, .. } => label.as_ref(),
            MenuAction::Branch { label, .. } => Some(label),
        }
    }
}

/// A host-supplied face inside a row. Input and routing stay with the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuSlot {
    pub key: String,
    pub width: LogicalLength,
    pub height: LogicalLength,
}

/// A positive finite extent in logical pixels. Use Option for automatic sizing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalLength(f32);

// The private constructor excludes NaN.
impl Eq for LogicalLength {}

impl LogicalLength {
    pub fn new(value: f32) -> Option<Self> {
        (value.is_finite() && value > 0.).then_some(Self(value))
    }

    pub fn get(self) -> f32 {
        self.0
    }
}
