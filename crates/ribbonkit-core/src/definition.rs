use crate::{
    Command, CommandId, CommandKind, Group, GroupId, Label, Launcher, Placement, PlacementId,
    RibbonDraft, Tab, TabId,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    fmt,
    sync::Arc,
};

/// Zero-based coordinates in the original draft. Only IDs survive reordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Command(usize),
    Tab(usize),
    Group {
        tab: usize,
        group: usize,
    },
    Item {
        tab: usize,
        group: usize,
        item: usize,
    },
    Launcher {
        tab: usize,
        group: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinitionErrorKind {
    InvalidId,
    DuplicateId { first: Location },
    BlankLabel,
    InvalidCommandReference,
    UnknownCommand,
    ToggleLauncher,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionError {
    pub location: Location,
    /// For reference errors this is the offending command ID.
    pub id: String,
    pub kind: DefinitionErrorKind,
}

/// Catalog errors first, followed by each tab, group, its items and its launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionErrors(pub Vec<DefinitionError>);

impl fmt::Display for DefinitionErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.0.iter().enumerate() {
            if index != 0 {
                writeln!(f)?;
            }
            write!(f, "{:?} ({:?}): {:?}", error.location, error.id, error.kind)?;
        }
        Ok(())
    }
}

impl std::error::Error for DefinitionErrors {}

#[derive(Clone, Copy, Debug)]
pub enum PlacementRef<'a> {
    Item(&'a Placement),
    Launcher(&'a Launcher),
}

/// The complete route to an occurrence, including its current parent group.
#[derive(Clone, Copy, Debug)]
pub struct ResolvedPlacement<'a> {
    pub tab: &'a Tab,
    pub group: &'a Group,
    pub placement: PlacementRef<'a>,
    /// Absent only for an event-only launcher.
    pub command: Option<&'a Command>,
}

/// Immutable data and indexes. Share this between sessions with `Arc`.
#[derive(Debug)]
pub struct RibbonDefinition {
    draft: RibbonDraft,
    index: Index,
}

#[derive(Default, Debug)]
struct Index {
    sources: HashMap<Arc<str>, Location>,
    placements: HashMap<Arc<str>, Location>,
}

impl RibbonDefinition {
    pub fn commands(&self) -> &[Command] {
        &self.draft.commands
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.draft.tabs
    }

    pub fn command(&self, id: &CommandId) -> Option<&Command> {
        match *self.index.sources.get(id.as_str())? {
            Location::Command(index) => Some(&self.draft.commands[index]),
            _ => None,
        }
    }

    pub fn tab(&self, id: &TabId) -> Option<&Tab> {
        self.tab_index(id).map(|index| &self.draft.tabs[index])
    }

    /// Position in authored order, including any tabs hidden by a session.
    pub fn tab_index(&self, id: &TabId) -> Option<usize> {
        match *self.index.sources.get(id.as_str())? {
            Location::Tab(index) => Some(index),
            _ => None,
        }
    }

    pub fn group(&self, id: &GroupId) -> Option<&Group> {
        match *self.index.sources.get(id.as_str())? {
            Location::Group { tab, group } => Some(&self.draft.tabs[tab].groups[group]),
            _ => None,
        }
    }

    /// Resolve an item or group launcher by occurrence, independent of its caption.
    pub fn resolve(&self, id: &PlacementId) -> Option<ResolvedPlacement<'_>> {
        let (tab, group, item) = match *self.index.placements.get(id.as_str())? {
            Location::Item { tab, group, item } => (tab, group, Some(item)),
            Location::Launcher { tab, group } => (tab, group, None),
            _ => return None,
        };
        let tab = &self.draft.tabs[tab];
        let group = &tab.groups[group];
        let (placement, source) = match item {
            Some(index) => {
                let item = &group.items[index];
                (PlacementRef::Item(item), Some(&item.command))
            }
            None => {
                let launcher = group.launcher.as_ref()?;
                (PlacementRef::Launcher(launcher), launcher.command.as_ref())
            }
        };
        Some(ResolvedPlacement {
            tab,
            group,
            placement,
            command: source.and_then(|key| self.command(key)),
        })
    }

    /// Recover the authored values for editing, discarding the old indexes.
    pub fn into_draft(self) -> RibbonDraft {
        self.draft
    }
}

impl RibbonDraft {
    /// Check an in-progress edit without consuming the draft or cloning its tree.
    pub fn validate(&self) -> Result<(), DefinitionErrors> {
        self.build_index().map(|_| ())
    }

    /// Consume the draft, validating it and retaining the indexes in one pass.
    pub fn build(self) -> Result<RibbonDefinition, DefinitionErrors> {
        let index = self.build_index()?;
        Ok(RibbonDefinition { draft: self, index })
    }

    fn build_index(&self) -> Result<Index, DefinitionErrors> {
        let mut validator = Validator::default();
        for (i, command) in self.commands.iter().enumerate() {
            validator.register(&command.id.0, Location::Command(i), Some(&command.label));
        }
        for (tab, page) in self.tabs.iter().enumerate() {
            validator.register(&page.id.0, Location::Tab(tab), Some(&page.label));
            for (group, section) in page.groups.iter().enumerate() {
                validator.register(
                    &section.id.0,
                    Location::Group { tab, group },
                    Some(&section.label),
                );
                for (item, entry) in section.items.iter().enumerate() {
                    let at = Location::Item { tab, group, item };
                    validator.register(&entry.id.0, at, None);
                    validator.check_reference(&self.commands, &entry.command, at);
                }
                if let Some(launcher) = &section.launcher {
                    let at = Location::Launcher { tab, group };
                    validator.register(&launcher.id.0, at, Some(&launcher.label));
                    if let Some(id) = &launcher.command {
                        validator.check_reference(&self.commands, id, at);
                    }
                }
            }
        }
        if !validator.errors.is_empty() {
            return Err(DefinitionErrors(validator.errors));
        }
        Ok(validator.index)
    }
}

#[derive(Default)]
struct Validator {
    index: Index,
    errors: Vec<DefinitionError>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && !id.contains(char::is_control)
}

impl Validator {
    fn report(&mut self, location: Location, id: &str, kind: DefinitionErrorKind) {
        self.errors.push(DefinitionError {
            location,
            id: id.to_owned(),
            kind,
        });
    }

    fn register(&mut self, id: &Arc<str>, at: Location, label: Option<&Label>) {
        if !valid_id(id) {
            self.report(at, id, DefinitionErrorKind::InvalidId);
        } else {
            let map = match at {
                Location::Item { .. } | Location::Launcher { .. } => &mut self.index.placements,
                _ => &mut self.index.sources,
            };
            // Keep the first declaration even when a third duplicate appears.
            match map.entry(id.clone()) {
                Entry::Vacant(slot) => {
                    slot.insert(at);
                }
                Entry::Occupied(slot) => {
                    let first = *slot.get();
                    self.report(at, id, DefinitionErrorKind::DuplicateId { first });
                }
            }
        }
        if label.is_some_and(|label| label.fallback.trim().is_empty()) {
            self.report(at, id, DefinitionErrorKind::BlankLabel);
        }
    }

    fn check_reference(&mut self, commands: &[Command], id: &CommandId, at: Location) {
        let id = id.as_str();
        if !valid_id(id) {
            self.report(at, id, DefinitionErrorKind::InvalidCommandReference);
            return;
        }
        let Some(&Location::Command(index)) = self.index.sources.get(id) else {
            self.report(at, id, DefinitionErrorKind::UnknownCommand);
            return;
        };
        if matches!(at, Location::Launcher { .. }) && commands[index].kind == CommandKind::Toggle {
            self.report(at, id, DefinitionErrorKind::ToggleLauncher);
        }
    }
}
