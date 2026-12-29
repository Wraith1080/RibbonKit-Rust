//! Framework-independent authoring for RibbonKit.
//!
//! Edit a [`RibbonDraft`] using ordinary Rust values. [`RibbonDraft::build`] checks
//! the whole tree before publishing a shareable, indexed [`RibbonDefinition`].
//! IDs retain their exact spelling, including in invalid drafts.
//!
//! ```
//! use ribbonkit_core::{Command, CommandKind, Group, Placement, RibbonDraft, Tab};
//!
//! let bold = Command::new("format.bold", "Bold", CommandKind::Toggle);
//! let mut font = Group::new("group.font", "Font");
//! font.items.push(Placement::new("bold.primary", bold.id.clone()));
//! let mut home = Tab::new("tab.home", "Home");
//! home.groups.push(font);
//! let ribbon = RibbonDraft { commands: vec![bold], tabs: vec![home], ..Default::default() }.build()?;
//! let item = ribbon.resolve(&"bold.primary".into()).unwrap();
//! assert_eq!(item.command.unwrap().label.fallback, "Bold");
//! # Ok::<(), ribbonkit_core::DefinitionErrors>(())
//! ```

#![forbid(unsafe_code)]

mod definition;
mod field;
pub mod layout;
mod menu;
mod options;
pub mod reduction;
mod session;
mod value;

pub use field::{
    CheckState, ChoiceCatalog, ChoiceCategory, ChoiceItem, Field, FieldKind, FieldValue,
    ValueProblem,
};
pub use value::{
    ValueChanged, ValueDecision, ValueError, ValueOutcome, ValueProposal, ValueReason, ValueRequest,
};

pub use definition::{
    DefinitionError, DefinitionErrorKind, DefinitionErrors, Location, MenuPath, PlacementRef,
    ResolvedPlacement, RibbonDefinition,
};
pub use menu::{
    Control, LogicalLength, MAX_MENU_DEPTH, Menu, MenuAction, MenuEntry, MenuRow, MenuSlot,
    SplitLayout,
};
pub use session::{
    Activation, CommandHost, Dismissal, DispatchOutcome, Input, NodeState, RibbonSession,
    SessionError, Target, Update,
};

use std::{fmt, sync::Arc};

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, Hash, PartialEq)]
        pub struct $name(Arc<str>);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.into())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value.into())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

id_type!(CommandId);
id_type!(TabId);
id_type!(GroupId);
id_type!(PlacementId);
id_type!(SectionId);
id_type!(FieldId);
id_type!(ItemId);

/// The host supplies localized text. IDs and asset keys never depend on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub fallback: String,
    pub localization_key: Option<String>,
    pub accessible_name: Option<String>,
}

impl Label {
    pub fn new(fallback: impl Into<String>) -> Self {
        Self {
            fallback: fallback.into(),
            localization_key: None,
            accessible_name: None,
        }
    }

    /// Use the same localized header as the visual presentation unless overridden.
    pub fn accessible_text<'a>(&'a self, localized: Option<&'a str>) -> &'a str {
        self.accessible_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .or(localized.filter(|text| !text.trim().is_empty()))
            .unwrap_or(&self.fallback)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Action,
    Toggle,
}

/// One source shared by any number of placements. The host owns its binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: CommandId,
    pub label: Label,
    pub kind: CommandKind,
}

impl Command {
    pub fn new(id: impl Into<CommandId>, label: impl Into<String>, kind: CommandKind) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            kind,
        }
    }
}

/// Logical sizing preference, independent of display scale and input device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Compact,
    Touch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlSize {
    Large,
    Medium,
    Small,
}

/// Sizes after [`Placement::size`]. A short sequence repeats its last size.
/// Repeated and non-monotonic sizes are valid. Only measured group widths
/// determine whether changing tier saves space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReducedSizes {
    #[default]
    Keep,
    One(ControlSize),
    Two(ControlSize, ControlSize),
}

/// An ordered occurrence owns its presentation, including any menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub id: PlacementId,
    pub control: Control,
    /// Structural divider before this occurrence, suppressed at the leading edge.
    pub separator_before: bool,
    /// Full presentation, also used inside the group's flyout.
    pub size: ControlSize,
    pub reduced_sizes: ReducedSizes,
    pub icon: Option<String>,
    pub large_icon: Option<String>,
}

impl Placement {
    pub fn new(id: impl Into<PlacementId>, command: impl Into<CommandId>) -> Self {
        Self::with_control(id, Control::Button(command.into()))
    }

    pub fn drop_down(id: impl Into<PlacementId>, label: impl Into<String>, menu: Menu) -> Self {
        Self::with_control(
            id,
            Control::DropDown {
                label: Label::new(label),
                menu,
            },
        )
    }

    /// Horizontal split. The primary command determines action or toggle behavior.
    pub fn split(id: impl Into<PlacementId>, primary: impl Into<CommandId>, menu: Menu) -> Self {
        Self::split_with_layout(id, primary, menu, SplitLayout::Horizontal)
    }

    /// A vertical split uses its horizontal face when reduced or missing an icon.
    pub fn split_with_layout(
        id: impl Into<PlacementId>,
        primary: impl Into<CommandId>,
        menu: Menu,
        layout: SplitLayout,
    ) -> Self {
        Self::with_control(
            id,
            Control::Split {
                primary: primary.into(),
                layout,
                menu,
            },
        )
    }

    pub fn with_control(id: impl Into<PlacementId>, control: Control) -> Self {
        Self {
            id: id.into(),
            control,
            separator_before: false,
            size: ControlSize::Large,
            reduced_sizes: ReducedSizes::Keep,
            icon: None,
            large_icon: None,
        }
    }

    /// The primary source. Opening a menu never invokes this command.
    pub fn command_id(&self) -> Option<&CommandId> {
        match &self.control {
            Control::Button(id) | Control::CheckBox(id) | Control::Split { primary: id, .. } => {
                Some(id)
            }
            _ => None,
        }
    }

    pub fn menu(&self) -> Option<&Menu> {
        match &self.control {
            Control::DropDown { menu, .. } | Control::Split { menu, .. } => Some(menu),
            _ => None,
        }
    }

    /// Field bindings are independent of command bindings.
    pub fn field_id(&self) -> Option<&FieldId> {
        match &self.control {
            Control::ThreeState(id)
            | Control::RadioSet(id)
            | Control::Gallery(id)
            | Control::TextBox { field: id, .. }
            | Control::ComboBox { field: id, .. } => Some(id),
            _ => None,
        }
    }

    /// Resolve a command's presentation. At [`GroupTier::Collapsed`] this is
    /// the flyout content. The opener has its own [`Group::collapsed_icon`].
    pub fn size_for(&self, tier: GroupTier) -> ControlSize {
        match (tier, self.reduced_sizes) {
            (GroupTier::Full | GroupTier::Collapsed, _) | (_, ReducedSizes::Keep) => self.size,
            (_, ReducedSizes::One(size)) => size,
            (GroupTier::Intermediate, ReducedSizes::Two(first, _)) => first,
            (GroupTier::Smallest, ReducedSizes::Two(_, last)) => last,
        }
    }

    /// WPF uses the regular icon for Large when no large asset is specified.
    pub fn icon_for(&self, size: ControlSize) -> Option<&str> {
        match size {
            ControlSize::Large => self.large_icon.as_deref().or(self.icon.as_deref()),
            ControlSize::Medium | ControlSize::Small => self.icon.as_deref(),
        }
    }
}

/// The separate group-caption slot can raise an event without a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launcher {
    pub id: PlacementId,
    pub label: Label,
    pub command: Option<CommandId>,
    pub visible: bool,
}

impl Launcher {
    pub fn new(id: impl Into<PlacementId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            command: None,
            visible: false,
        }
    }
}

/// Fixed composition, independent of any later reduction of the ribbon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupLayout {
    /// Each occurrence has its own column.
    #[default]
    Row,
    /// Stack consecutive Medium and Small occurrences. Each Large stands alone.
    Columns,
}

/// A group presentation. Each command resolves its own [`ControlSize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupTier {
    Full,
    Intermediate,
    Smallest,
    Collapsed,
}

/// How a group may give up space, independent of [`GroupLayout`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupReduction {
    #[default]
    Fixed,
    Collapse,
    Resize,
    ResizeThenCollapse,
}

impl GroupReduction {
    /// Allowed presentations in the order in which to try them.
    pub const fn tiers(self) -> &'static [GroupTier] {
        use GroupTier::*;
        match self {
            Self::Fixed => &[Full],
            Self::Collapse => &[Full, Collapsed],
            Self::Resize => &[Full, Intermediate, Smallest],
            Self::ResizeThenCollapse => &[Full, Intermediate, Smallest, Collapsed],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub label: Label,
    pub layout: GroupLayout,
    pub reduction: GroupReduction,
    /// Higher values reduce first. Any explicit value precedes unprioritized groups.
    pub reduction_priority: Option<i32>,
    /// Optional host asset key for the collapsed button.
    pub collapsed_icon: Option<String>,
    pub items: Vec<Placement>,
    pub launcher: Option<Launcher>,
}

impl Group {
    pub fn new(id: impl Into<GroupId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            layout: GroupLayout::Row,
            reduction: GroupReduction::Fixed,
            reduction_priority: None,
            collapsed_icon: None,
            items: Vec::new(),
            launcher: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub label: Label,
    pub groups: Vec<Group>,
}

impl Tab {
    pub fn new(id: impl Into<TabId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: Label::new(label),
            groups: Vec::new(),
        }
    }
}

/// Authored order is independent of indexes, layout direction and localization.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RibbonDraft {
    pub commands: Vec<Command>,
    pub fields: Vec<Field>,
    pub tabs: Vec<Tab>,
}
