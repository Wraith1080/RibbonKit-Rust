use crate::{
    ChoiceItem, Command, CommandId, CommandKind, Control, Field, FieldId, FieldKind, Group,
    GroupId, ItemId, Label, Launcher, MAX_MENU_DEPTH, Menu, MenuEntry, MenuRow, Placement,
    PlacementId, RibbonDraft, Tab, TabId, ValueProblem,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    fmt,
    sync::Arc,
};

/// Authored entry indices within one placement, counting headings and separators.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct MenuPath {
    indices: [usize; MAX_MENU_DEPTH],
    depth: usize,
}

impl MenuPath {
    pub fn as_slice(&self) -> &[usize] {
        &self.indices[..self.depth]
    }

    fn child(mut self, index: usize) -> Self {
        self.indices[self.depth] = index;
        self.depth += 1;
        self
    }
}

impl fmt::Debug for MenuPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

/// Zero-based coordinates in the original draft. Only IDs survive reordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Command(usize),
    Field(usize),
    Category {
        field: usize,
        category: usize,
    },
    Choice {
        field: usize,
        item: usize,
    },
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
    MenuEntry {
        tab: usize,
        group: usize,
        item: usize,
        path: MenuPath,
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
    BlankMenuHeading,
    BlankMenuHelp,
    MenuExtentOverflow,
    InvalidCommandReference,
    InvalidFieldReference,
    UnknownField,
    IncompatibleField,
    InvalidDefault(ValueProblem),
    UnknownCategory,
    BlankChoiceDescription,
    UnknownCommand,
    ToggleLauncher,
    CheckBoxRequiresToggle,
    MenuTooDeep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionError {
    pub location: Location,
    /// For reference errors this is the offending source or category ID.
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
    MenuRow(&'a MenuRow),
    Launcher(&'a Launcher),
}

impl<'a> PlacementRef<'a> {
    pub fn menu(self) -> Option<&'a Menu> {
        match self {
            Self::Item(item) => item.menu(),
            Self::MenuRow(row) => row.menu(),
            Self::Launcher(_) => None,
        }
    }

    fn label(self) -> Option<&'a Label> {
        match self {
            Self::Item(item) => match &item.control {
                Control::DropDown { label, .. } => Some(label),
                _ => None,
            },
            Self::MenuRow(row) => row.label(),
            Self::Launcher(launcher) => Some(&launcher.label),
        }
    }
}

/// The complete route to an occurrence, including its current parent group.
#[derive(Clone, Copy, Debug)]
pub struct ResolvedPlacement<'a> {
    pub tab: &'a Tab,
    pub group: &'a Group,
    pub placement: PlacementRef<'a>,
    /// Absent for fields, pure openers, branches and event-only launchers.
    pub command: Option<&'a Command>,
    pub field: Option<&'a Field>,
    /// The authored label, falling back to the source for command presentations.
    pub label: &'a Label,
    /// The dropdown or split owning this menu row. Absent for top-level items.
    pub menu_root: Option<&'a Placement>,
    branches: [Option<&'a PlacementId>; MAX_MENU_DEPTH - 1],
}

impl<'a> ResolvedPlacement<'a> {
    /// Root opener followed by enclosing branches, excluding this occurrence.
    pub fn menu_ancestors(&self) -> impl Iterator<Item = &'a PlacementId> + '_ {
        self.menu_root
            .map(|root| &root.id)
            .into_iter()
            .chain(self.branches.iter().map_while(|id| *id))
    }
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
    // One item namespace per choice source, independent of the source index.
    choices: HashMap<FieldId, HashMap<Arc<str>, Location>>,
}

impl RibbonDefinition {
    pub fn commands(&self) -> &[Command] {
        &self.draft.commands
    }

    pub fn fields(&self) -> &[Field] {
        &self.draft.fields
    }

    pub fn field(&self, id: &FieldId) -> Option<&Field> {
        match *self.index.sources.get(id.as_str())? {
            Location::Field(index) => Some(&self.draft.fields[index]),
            _ => None,
        }
    }

    pub fn choice(&self, field: &FieldId, id: &ItemId) -> Option<&ChoiceItem> {
        let &Location::Choice { field, item } = self.index.choices.get(field)?.get(id.as_str())?
        else {
            return None;
        };
        let FieldKind::Choice(catalog) = &self.draft.fields[field].kind else {
            return None;
        };
        Some(&catalog.items[item])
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

    /// One index lookup followed by at most four direct menu entry lookups.
    pub fn resolve(&self, id: &PlacementId) -> Option<ResolvedPlacement<'_>> {
        let (tab, group, item, path) = match *self.index.placements.get(id.as_str())? {
            Location::Item { tab, group, item } => (tab, group, Some(item), None),
            Location::MenuEntry {
                tab,
                group,
                item,
                path,
            } => (tab, group, Some(item), Some(path)),
            Location::Launcher { tab, group } => (tab, group, None, None),
            _ => return None,
        };
        let tab = &self.draft.tabs[tab];
        let group = &tab.groups[group];
        let mut menu_root = None;
        let mut branches = [None; MAX_MENU_DEPTH - 1];
        let mut placement = match item {
            Some(index) => PlacementRef::Item(&group.items[index]),
            None => PlacementRef::Launcher(group.launcher.as_ref()?),
        };
        if let Some(path) = path {
            for (depth, &index) in path.as_slice().iter().enumerate() {
                match placement {
                    PlacementRef::Item(item) => menu_root = Some(item),
                    PlacementRef::MenuRow(row) => branches[depth - 1] = Some(&row.id),
                    PlacementRef::Launcher(_) => return None,
                }
                placement = PlacementRef::MenuRow(placement.menu()?.entries.get(index)?.row()?);
            }
        }
        let command = match placement {
            PlacementRef::Item(item) => item.command_id(),
            PlacementRef::MenuRow(row) => row.command_id(),
            PlacementRef::Launcher(launcher) => launcher.command.as_ref(),
        }
        .and_then(|key| self.command(key));
        let field = match placement {
            PlacementRef::Item(item) => item.field_id().and_then(|id| self.field(id)),
            _ => None,
        };
        let label = placement
            .label()
            .or_else(|| command.map(|c| &c.label))
            .or_else(|| field.map(|f| &f.label))?;
        Some(ResolvedPlacement {
            tab,
            group,
            placement,
            command,
            field,
            label,
            menu_root,
            branches,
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
        for (i, field) in self.fields.iter().enumerate() {
            validator.field(i, field);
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
                    validator.register(&entry.id.0, at, PlacementRef::Item(entry).label());
                    if let Some(id) = entry.command_id() {
                        validator.check_reference(&self.commands, id, at);
                        if matches!(entry.control, Control::CheckBox(_))
                            && let Some(&Location::Command(i)) =
                                validator.index.sources.get(id.as_str())
                            && self.commands[i].kind != CommandKind::Toggle
                        {
                            validator.report(
                                at,
                                id.as_str(),
                                DefinitionErrorKind::CheckBoxRequiresToggle,
                            );
                        }
                    }
                    if let Some(id) = entry.field_id() {
                        validator.field_reference(&self.fields, id, &entry.control, at);
                    }
                    if let Some(menu) = entry.menu() {
                        validator.menu(&self.commands, menu, &entry.id, at);
                    }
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

    fn declare(
        map: &mut HashMap<Arc<str>, Location>,
        id: &Arc<str>,
        at: Location,
    ) -> Result<(), DefinitionErrorKind> {
        if !valid_id(id) {
            return Err(DefinitionErrorKind::InvalidId);
        }
        // Keep the first declaration even when a third duplicate appears.
        match map.entry(id.clone()) {
            Entry::Vacant(slot) => {
                slot.insert(at);
                Ok(())
            }
            Entry::Occupied(slot) => Err(DefinitionErrorKind::DuplicateId { first: *slot.get() }),
        }
    }

    fn register(&mut self, id: &Arc<str>, at: Location, label: Option<&Label>) {
        let map = match at {
            Location::Item { .. } | Location::MenuEntry { .. } | Location::Launcher { .. } => {
                &mut self.index.placements
            }
            _ => &mut self.index.sources,
        };
        if let Err(kind) = Self::declare(map, id, at) {
            self.report(at, id, kind);
        }
        self.check_label(label, id, at, DefinitionErrorKind::BlankLabel);
    }

    fn check_label(
        &mut self,
        label: Option<&Label>,
        id: &str,
        at: Location,
        kind: DefinitionErrorKind,
    ) {
        if label.is_some_and(|label| label.fallback.trim().is_empty()) {
            self.report(at, id, kind);
        }
    }

    fn field(&mut self, index: usize, field: &Field) {
        let at = Location::Field(index);
        self.register(&field.id.0, at, Some(&field.label));
        let mut items = HashMap::new();
        if let FieldKind::Choice(catalog) = &field.kind {
            let mut categories = HashMap::new();
            for (category, section) in catalog.categories.iter().enumerate() {
                let at = Location::Category {
                    field: index,
                    category,
                };
                if let Err(kind) = Self::declare(&mut categories, &section.id.0, at) {
                    self.report(at, section.id.as_str(), kind);
                }
                self.check_label(
                    Some(&section.label),
                    section.id.as_str(),
                    at,
                    DefinitionErrorKind::BlankLabel,
                );
            }
            for (item, choice) in catalog.items.iter().enumerate() {
                let at = Location::Choice { field: index, item };
                let id = choice.id.as_str();
                if let Err(kind) = Self::declare(&mut items, &choice.id.0, at) {
                    self.report(at, id, kind);
                }
                self.check_label(Some(&choice.label), id, at, DefinitionErrorKind::BlankLabel);
                self.check_label(
                    choice.secondary.as_ref(),
                    id,
                    at,
                    DefinitionErrorKind::BlankChoiceDescription,
                );
                if let Some(category) = &choice.category
                    && !categories.contains_key(category.as_str())
                {
                    self.report(at, category.as_str(), DefinitionErrorKind::UnknownCategory);
                }
                for key in [&choice.icon, &choice.visual_key].into_iter().flatten() {
                    if !valid_id(key) {
                        self.report(at, key, DefinitionErrorKind::InvalidId);
                    }
                }
            }
        }
        if let Err(problem) = field
            .kind
            .validate(&field.default, |id| items.contains_key(id.as_str()))
        {
            self.report(
                at,
                field.id.as_str(),
                DefinitionErrorKind::InvalidDefault(problem),
            );
        }
        if !items.is_empty() {
            self.index.choices.insert(field.id.clone(), items);
        }
    }

    fn field_reference(&mut self, fields: &[Field], id: &FieldId, control: &Control, at: Location) {
        let id = id.as_str();
        let problem = if !valid_id(id) {
            DefinitionErrorKind::InvalidFieldReference
        } else if let Some(&Location::Field(index)) = self.index.sources.get(id) {
            if fields[index].kind.supports(control) {
                return;
            }
            DefinitionErrorKind::IncompatibleField
        } else {
            DefinitionErrorKind::UnknownField
        };
        self.report(at, id, problem);
    }

    fn menu(&mut self, commands: &[Command], menu: &Menu, owner: &PlacementId, at: Location) {
        let (tab, group, item, path) = match at {
            Location::Item { tab, group, item } => (tab, group, item, MenuPath::default()),
            Location::MenuEntry {
                tab,
                group,
                item,
                path,
            } => (tab, group, item, path),
            _ => unreachable!("only items and menu rows own menus"),
        };
        self.check_label(
            menu.heading.as_ref(),
            owner.as_str(),
            at,
            DefinitionErrorKind::BlankMenuHeading,
        );
        let mut sections = HashMap::new();
        let mut slot_height = 0_f64;
        for (index, entry) in menu.entries.iter().enumerate() {
            let path = path.child(index);
            let at = Location::MenuEntry {
                tab,
                group,
                item,
                path,
            };
            match entry {
                MenuEntry::Separator => {}
                MenuEntry::Section { id, label } => {
                    if let Err(kind) = Self::declare(&mut sections, &id.0, at) {
                        self.report(at, id.as_str(), kind);
                    }
                    self.check_label(
                        Some(label),
                        id.as_str(),
                        at,
                        DefinitionErrorKind::BlankLabel,
                    );
                }
                MenuEntry::Row(row) => {
                    self.register(&row.id.0, at, row.label());
                    self.check_label(
                        row.help.as_ref(),
                        row.id.as_str(),
                        at,
                        DefinitionErrorKind::BlankMenuHelp,
                    );
                    if let Some(slot) = &row.slot {
                        if !valid_id(&slot.key) {
                            self.report(at, &slot.key, DefinitionErrorKind::InvalidId);
                        }
                        // A panel must fit the sum of its own authored row minima.
                        // Text, gaps and chrome are checked by the measuring host.
                        let height = f64::from(slot.height.get());
                        if height > f64::from(f32::MAX) - slot_height {
                            self.report(
                                at,
                                row.id.as_str(),
                                DefinitionErrorKind::MenuExtentOverflow,
                            );
                        }
                        slot_height += height;
                    }
                    if let Some(id) = row.command_id() {
                        self.check_reference(commands, id, at);
                    }
                    if let Some(child) = row.menu() {
                        if path.depth == MAX_MENU_DEPTH {
                            self.report(at, row.id.as_str(), DefinitionErrorKind::MenuTooDeep);
                        } else {
                            self.menu(commands, child, &row.id, at);
                        }
                    }
                }
            }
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
