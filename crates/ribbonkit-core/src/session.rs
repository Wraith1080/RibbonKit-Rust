//! Per-window state and synchronous input routing. No UI handles or application
//! bindings are retained by the model.
use crate::{
    CommandId, CommandKind, FieldId, GroupId, ItemId, Menu, MenuAction, PlacementId, PlacementRef,
    ResolvedPlacement, RibbonDefinition, TabId, value::Values,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    fmt,
    sync::Arc,
};

/// A source and each occurrence can be restricted independently.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Tab(TabId),
    Group(GroupId),
    Placement(PlacementId),
    Command(CommandId),
    Field(FieldId),
    Choice(FieldId, ItemId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeState {
    pub visible: bool,
    pub enabled: bool,
    /// Only toggle sources and their resolved presentations have a value.
    pub checked: Option<bool>,
}

impl NodeState {
    const ORDINARY: Self = Self {
        visible: true,
        enabled: true,
        checked: None,
    };

    fn restrict(&mut self, other: Self) {
        self.visible &= other.visible;
        self.enabled &= other.enabled;
    }
}

/// A host write, never a simulated click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    Visible(Target, bool),
    Enabled(Target, bool),
    Checked(CommandId, bool),
}

/// All user input paths, including accessibility, use the same transitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    SelectTab(TabId),
    Activate(PlacementId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    Unknown(Target),
    NotToggle(CommandId),
    /// Expanders and field presentations have no command action.
    NotActivatable(PlacementId),
    /// The placement belongs to a different tab than the current selection.
    InactiveTab(TabId),
    /// The requested target is hidden, directly or through its route.
    Hidden(Target),
    /// The requested target is disabled, directly or through its route.
    Disabled(Target),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(target) => write!(f, "unknown ribbon target {target:?}"),
            Self::NotToggle(id) => write!(f, "command {id} is not a toggle"),
            Self::NotActivatable(id) => write!(f, "placement {id} has no primary action"),
            Self::InactiveTab(id) => write!(f, "tab {id} is not selected"),
            Self::Hidden(target) => write!(f, "hidden ribbon target {target:?}"),
            Self::Disabled(target) => write!(f, "disabled ribbon target {target:?}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// A successful action can require delivery without a model repaint.
#[derive(Debug)]
#[must_use = "handle any activation even when changed is false"]
pub struct DispatchOutcome {
    pub changed: bool,
    pub activation: Option<Activation>,
}

/// Apply to the original transient surfaces after delivery if still current.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismissal {
    CloseAncestors,
    KeepOpen,
}

/// One accepted click. The new toggle value has already been committed.
/// Consuming this value for delivery prevents accidental double dispatch.
#[derive(Debug)]
#[non_exhaustive]
pub struct Activation {
    pub tab: TabId,
    pub group: GroupId,
    pub placement: PlacementId,
    pub is_launcher: bool,
    pub dismissal: Dismissal,
    pub command: Option<CommandId>,
    pub checked: Option<bool>,
}

/// Application-side bindings. A binding can carry a handler, target and parameter.
/// Resolve from current host state, including any changes made by `on_click`.
pub trait CommandHost {
    type Binding;

    fn on_click(&mut self, activation: &Activation);
    /// Look up the current handler, target and parameter. Return `None` for a
    /// missing binding or a source the click handler has made unavailable.
    fn resolve(&self, command: &CommandId) -> Option<Self::Binding>;
    fn can_execute(&self, binding: &Self::Binding) -> bool;
    fn execute(&mut self, binding: Self::Binding);
}

impl Activation {
    /// Deliver once, after the session borrow ends. Returns whether a command ran.
    /// An event-only launcher, missing binding or veto still receives its click.
    ///
    /// ```
    /// use ribbonkit_core::{CommandHost, Input, RibbonSession, SessionError};
    ///
    /// fn handle_input(session: &mut RibbonSession, host: &mut impl CommandHost,
    ///                 input: Input) -> Result<bool, SessionError> {
    ///     let outcome = session.dispatch(input)?;
    ///     if let Some(click) = outcome.activation {
    ///         click.deliver(host);
    ///     }
    ///     Ok(outcome.changed)
    /// }
    /// ```
    pub fn deliver(self, host: &mut impl CommandHost) -> bool {
        host.on_click(&self);
        let Some(binding) = self.command.as_ref().and_then(|id| host.resolve(id)) else {
            return false;
        };
        if !host.can_execute(&binding) {
            return false;
        }
        host.execute(binding);
        true
    }
}

/// Independent mutable state over an immutable, shareable ribbon definition.
#[derive(Debug)]
pub struct RibbonSession {
    definition: Arc<RibbonDefinition>,
    selected: Option<TabId>,
    // Only differences from the authored defaults consume session storage.
    overrides: HashMap<Target, NodeState>,
    pub(crate) values: Values,
}

impl RibbonSession {
    pub fn new(definition: impl Into<Arc<RibbonDefinition>>) -> Self {
        Self::with_selection(definition, None)
    }

    /// An unknown initial ID falls back to the first visible tab.
    pub fn with_selection(
        definition: impl Into<Arc<RibbonDefinition>>,
        selected: Option<TabId>,
    ) -> Self {
        let definition = definition.into();
        let mut session = Self {
            values: Values::new(&definition),
            definition,
            selected,
            overrides: HashMap::new(),
        };
        session.reconcile_selection();
        session
    }

    pub fn definition(&self) -> &RibbonDefinition {
        &self.definition
    }

    pub fn selected_tab(&self) -> Option<&TabId> {
        self.selected.as_ref()
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.definition.tab_index(self.selected_tab()?)
    }

    /// Reconcile a newly validated tree by stable ID. Removed targets lose their
    /// overrides. A different command kind cannot inherit an old checked value.
    pub fn replace_definition(&mut self, definition: impl Into<Arc<RibbonDefinition>>) {
        let next = definition.into();
        self.values.replace(&self.definition, &next);
        self.overrides.retain(|target, state| {
            let Some(default) = defaults(&next, target) else {
                return false;
            };
            if !compatible_binding(&self.definition, &next, target) {
                return false;
            }
            if defaults(&self.definition, target).is_some_and(|old| old.visible == state.visible) {
                state.visible = default.visible;
            }
            if default.checked.is_some() != state.checked.is_some() {
                state.checked = default.checked;
            }
            *state != default
        });
        self.definition = next;
        self.reconcile_selection();
    }

    /// Local flags for one authored node, independent of ancestor restrictions.
    pub fn state(&self, target: &Target) -> Result<NodeState, SessionError> {
        self.overrides
            .get(target)
            .copied()
            .or_else(|| defaults(&self.definition, target))
            .ok_or_else(|| SessionError::Unknown(target.clone()))
    }

    /// Primary state for a split, opener state for a dropdown or branch.
    /// An inactive tab hides its items without discarding their check state.
    pub fn placement_state(&self, id: &PlacementId) -> Result<NodeState, SessionError> {
        let route = self.route(id)?;
        if route.command.is_none()
            && let Some(menu) = route.placement.menu()
        {
            return Ok(self.expander(id, &route, menu));
        }
        Ok(self.effective_state(id, &route))
    }

    /// Enabled when this menu can open, even if every visible command is
    /// disabled. Non-menu occurrences return None. This never changes selection.
    pub fn menu_state(&self, id: &PlacementId) -> Result<Option<NodeState>, SessionError> {
        let route = self.route(id)?;
        Ok(route
            .placement
            .menu()
            .map(|menu| self.expander(id, &route, menu)))
    }

    /// Validate and stage only the touched nodes. Last write wins for each field.
    /// An invalid batch leaves both selection and all overrides untouched.
    /// Returns true only if the final state changed.
    pub fn apply(
        &mut self,
        updates: impl IntoIterator<Item = Update>,
    ) -> Result<bool, SessionError> {
        let mut pending = HashMap::new();
        for update in updates {
            let target = match &update {
                Update::Enabled(target, _) | Update::Visible(target, _) => target.clone(),
                Update::Checked(id, _) => Target::Command(id.clone()),
            };
            let (_, state) = match pending.entry(target) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let key = entry.key();
                    let default = defaults(&self.definition, key)
                        .ok_or_else(|| SessionError::Unknown(key.clone()))?;
                    let current = self.overrides.get(key).copied().unwrap_or(default);
                    entry.insert((default, current))
                }
            };
            match update {
                Update::Enabled(_, value) => state.enabled = value,
                Update::Visible(_, value) => state.visible = value,
                Update::Checked(id, value) => {
                    *state.checked.as_mut().ok_or(SessionError::NotToggle(id))? = value
                }
            }
        }

        let mut changed = false;
        let mut tabs_changed = false;
        for (target, (default, state)) in pending {
            let old = self.overrides.get(&target).copied().unwrap_or(default);
            if state != old {
                changed = true;
                tabs_changed |= matches!(target, Target::Tab(_)) && state.visible != old.visible;
                self.set_state(target, state, default);
            }
        }
        if tabs_changed {
            self.reconcile_selection();
        }
        if changed {
            self.cancel_ineligible_proposal();
        }
        Ok(changed)
    }

    /// Commit input synchronously. The owned activation can then be delivered
    /// without borrowing the ribbon or retaining a stale application binding.
    pub fn dispatch(&mut self, input: Input) -> Result<DispatchOutcome, SessionError> {
        match input {
            Input::SelectTab(id) => {
                let target = Target::Tab(id.clone());
                let state = self.state(&target)?;
                check_input(target, state)?;
                let changed = self.selected_tab() != Some(&id);
                if changed {
                    self.cancel_value();
                }
                self.selected = Some(id);
                Ok(DispatchOutcome {
                    changed,
                    activation: None,
                })
            }
            Input::Activate(id) => {
                let route = self.route(&id)?;
                let is_launcher = matches!(route.placement, PlacementRef::Launcher(_));
                if !is_launcher && route.command.is_none() {
                    return Err(SessionError::NotActivatable(id));
                }
                if self.selected_tab() != Some(&route.tab.id) {
                    return Err(SessionError::InactiveTab(route.tab.id.clone()));
                }
                let state = self.effective_state(&id, &route);
                check_input(Target::Placement(id.clone()), state)?;
                let toggle = route.command.is_some_and(|c| c.kind == CommandKind::Toggle);
                let activation = Activation {
                    tab: route.tab.id.clone(),
                    group: route.group.id.clone(),
                    placement: id,
                    is_launcher,
                    dismissal: if toggle {
                        Dismissal::KeepOpen
                    } else {
                        Dismissal::CloseAncestors
                    },
                    command: route.command.map(|command| command.id.clone()),
                    checked: state.checked.map(|value| !value),
                };
                if let (Some(command), Some(value)) = (&activation.command, activation.checked) {
                    let target = Target::Command(command.clone());
                    let mut local = self.state(&target)?;
                    local.checked = Some(value);
                    self.set_state(target, local, command_defaults(CommandKind::Toggle));
                }
                Ok(DispatchOutcome {
                    changed: toggle,
                    activation: Some(activation),
                })
            }
        }
    }

    fn set_state(&mut self, target: Target, value: NodeState, default: NodeState) {
        if value == default {
            self.overrides.remove(&target);
        } else {
            self.overrides.insert(target, value);
        }
    }

    fn reconcile_selection(&mut self) {
        // WPF FindFirstVisibleTab checks visibility alone. A disabled tab can
        // remain selected, but its descendants must reject input.
        let visible = |id: &TabId| {
            self.overrides
                .get(&Target::Tab(id.clone()))
                .is_none_or(|s| s.visible)
        };
        if self
            .selected_tab()
            .is_some_and(|id| self.definition.tab(id).is_some() && visible(id))
        {
            return;
        }
        self.selected = self
            .definition
            .tabs()
            .iter()
            .find(|tab| visible(&tab.id))
            .map(|tab| tab.id.clone());
    }

    pub(crate) fn route(&self, id: &PlacementId) -> Result<ResolvedPlacement<'_>, SessionError> {
        self.definition
            .resolve(id)
            .ok_or_else(|| SessionError::Unknown(Target::Placement(id.clone())))
    }

    fn gates(&self, id: &PlacementId, route: &ResolvedPlacement<'_>) -> NodeState {
        let mut state = self
            .overrides
            .get(&Target::Placement(id.clone()))
            .copied()
            .unwrap_or_else(|| placement_defaults(route.placement));
        state.visible &= self.selected_tab() == Some(&route.tab.id);
        for ancestor in [
            Target::Tab(route.tab.id.clone()),
            Target::Group(route.group.id.clone()),
        ] {
            if let Some(flags) = self.overrides.get(&ancestor) {
                state.restrict(*flags);
            }
        }
        for parent in route.menu_ancestors() {
            if let Some(flags) = self.overrides.get(&Target::Placement(parent.clone())) {
                state.restrict(*flags);
            }
        }
        // Hiding the primary source hides the split. Disabling the source
        // affects only the primary, never the arrow or its descendants.
        if let Some(primary) = route.menu_root.and_then(|root| root.command_id()) {
            state.visible &= self.source_visible(primary);
        }
        state
    }

    fn source_visible(&self, id: &CommandId) -> bool {
        self.overrides
            .get(&Target::Command(id.clone()))
            .is_none_or(|s| s.visible)
    }

    fn expander(&self, id: &PlacementId, route: &ResolvedPlacement<'_>, menu: &Menu) -> NodeState {
        let mut state = self.gates(id, route);
        if let Some(primary) = route.command {
            state.visible &= self.source_visible(&primary.id);
        }
        state.enabled &= self.has_visible_content(menu);
        state
    }

    // Ancestor restrictions were checked once above. Only local visibility
    // matters here. A section, separator or empty branch cannot fill a menu.
    fn has_visible_content(&self, menu: &Menu) -> bool {
        menu.rows().any(|row| {
            self.overrides
                .get(&Target::Placement(row.id.clone()))
                .is_none_or(|s| s.visible)
                && match &row.action {
                    MenuAction::Command { command, .. } => self.source_visible(command),
                    MenuAction::Branch { menu, .. } => self.has_visible_content(menu),
                }
        })
    }

    pub(crate) fn effective_state(
        &self,
        id: &PlacementId,
        route: &ResolvedPlacement<'_>,
    ) -> NodeState {
        let mut state = self.gates(id, route);
        if let Some(command) = route.command {
            let source = self
                .overrides
                .get(&Target::Command(command.id.clone()))
                .copied()
                .unwrap_or_else(|| command_defaults(command.kind));
            state.restrict(source);
            state.checked = source.checked;
        } else if let Some(field) = route.field
            && let Some(source) = self.overrides.get(&Target::Field(field.id.clone()))
        {
            state.restrict(*source);
        }
        if let PlacementRef::Item(item) = route.placement
            && let crate::Control::RadioSet(field) = &item.control
        {
            let mut visible = false;
            let mut enabled = false;
            for (_, available) in self.radio_items(field) {
                visible = true;
                enabled |= available;
                if enabled {
                    break;
                }
            }
            state.visible &= visible;
            state.enabled &= enabled;
        }
        state
    }
}

// A rebound occurrence must not inherit the old field's local restrictions.
fn compatible_binding(old: &RibbonDefinition, next: &RibbonDefinition, target: &Target) -> bool {
    match target {
        Target::Field(id) => old
            .field(id)
            .zip(next.field(id))
            .is_some_and(|(a, b)| a.kind.compatible(&b.kind)),
        Target::Placement(id) => {
            let before = old.resolve(id).and_then(|r| r.field);
            let after = next.resolve(id).and_then(|r| r.field);
            match (before, after) {
                (Some(a), Some(b)) => a.id == b.id && a.kind.compatible(&b.kind),
                (None, None) => true,
                _ => false,
            }
        }
        _ => true,
    }
}

pub(crate) fn check_input(target: Target, state: NodeState) -> Result<(), SessionError> {
    if !state.visible {
        Err(SessionError::Hidden(target))
    } else if !state.enabled {
        Err(SessionError::Disabled(target))
    } else {
        Ok(())
    }
}

fn defaults(definition: &RibbonDefinition, target: &Target) -> Option<NodeState> {
    match target {
        Target::Tab(id) => definition.tab(id).map(|_| NodeState::ORDINARY),
        Target::Field(id) => definition.field(id).map(|_| NodeState::ORDINARY),
        Target::Choice(field, item) => definition.choice(field, item).map(|_| NodeState::ORDINARY),
        Target::Group(id) => definition.group(id).map(|_| NodeState::ORDINARY),
        Target::Command(id) => definition
            .command(id)
            .map(|command| command_defaults(command.kind)),
        Target::Placement(id) => definition
            .resolve(id)
            .map(|route| placement_defaults(route.placement)),
    }
}

fn command_defaults(kind: CommandKind) -> NodeState {
    NodeState {
        checked: (kind == CommandKind::Toggle).then_some(false),
        ..NodeState::ORDINARY
    }
}

fn placement_defaults(placement: PlacementRef<'_>) -> NodeState {
    match placement {
        PlacementRef::Item(_) | PlacementRef::MenuRow(_) => NodeState::ORDINARY,
        PlacementRef::Launcher(launcher) => NodeState {
            visible: launcher.visible,
            ..NodeState::ORDINARY
        },
    }
}
