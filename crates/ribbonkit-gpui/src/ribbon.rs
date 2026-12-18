use crate::{
    OptionsError, RibbonOptions, RibbonResources, presentation::Presentation, resources::Icons,
};
use gpui::{App, Context, EventEmitter, FocusHandle, SharedString, Window};
use ribbonkit_core::{
    Activation, Input, RibbonDefinition, RibbonSession, SessionError, TabId, Target, Update,
};
use ribbonkit_themes::{Direction, Theme};
use std::{collections::HashMap, rc::Rc, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionChanged {
    pub previous: Option<TabId>,
    pub current: Option<TabId>,
}

pub(super) type Sink = Rc<dyn Fn(Activation, &mut Window, &mut App)>;

/// Mount once per ribbon, then compose the retained entity in the host's render tree.
/// Capture the editor weakly in the activation sink. Delivery occurs synchronously
/// outside the ribbon update, so the host can immediately write back to this view.
pub struct Ribbon {
    pub(super) session: RibbonSession,
    pub(super) options: RibbonOptions,
    icons: Icons,
    pub(super) view: Presentation,
    pub(super) handles: HashMap<Target, FocusHandle>,
    entry: Option<Target>,
    pub(super) suspended: bool,
    pub(super) generation: u64,
    pub(super) press: Option<(Input, crate::input::Press)>,
    pub(super) sink: Sink,
}

impl EventEmitter<SelectionChanged> for Ribbon {}

impl Ribbon {
    pub fn new(
        session: RibbonSession,
        options: RibbonOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
        sink: impl Fn(Activation, &mut Window, &mut App) + 'static,
    ) -> Self {
        let icons = options.resources.validate_icons(cx);
        let view = Presentation::new(&session, &options, &icons, window);
        let mut this = Self {
            session,
            options,
            icons,
            view,
            handles: HashMap::new(),
            entry: None,
            suspended: false,
            generation: 0,
            press: None,
            sink: Rc::new(sink),
        };
        this.reconcile_focus(window, cx);
        cx.observe_window_activation(window, |this, w, _| {
            if !w.is_window_active() {
                this.press = None;
            }
        })
        .detach();
        this
    }

    pub fn session(&self) -> &RibbonSession {
        &self.session
    }

    pub fn apply(
        &mut self,
        updates: impl IntoIterator<Item = Update>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<bool, SessionError> {
        let previous = self.session.selected_tab().cloned();
        let mut visibility = false;
        let mut eligibility = false;
        let changed = self
            .session
            .apply(updates.into_iter().inspect(|update| match update {
                Update::Visible(..) => visibility = true,
                Update::Enabled(..) => eligibility = true,
                Update::Checked(..) => {}
            }))?;
        if changed {
            if visibility {
                self.refresh(window, cx);
            } else if eligibility {
                self.reconcile_focus(window, cx);
            }
            self.notify(previous, cx);
        }
        Ok(changed)
    }

    pub fn select_tab(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<bool, SessionError> {
        let previous = self.session.selected_tab().cloned();
        let changed = self.session.dispatch(Input::SelectTab(id))?.changed;
        if changed {
            self.refresh(window, cx);
            self.notify(previous, cx);
        }
        Ok(changed)
    }

    pub fn replace_definition(
        &mut self,
        definition: impl Into<Arc<RibbonDefinition>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.session.selected_tab().cloned();
        self.session.replace_definition(definition);
        self.refresh(window, cx);
        self.notify(previous, cx);
    }

    fn notify(&self, previous: Option<TabId>, cx: &mut Context<Self>) {
        if self.session.selected_tab() != previous.as_ref() {
            cx.emit(SelectionChanged {
                previous,
                current: self.session.selected_tab().cloned(),
            });
        }
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.theme == theme {
            return;
        }
        let resize = self.options.theme.metrics() != theme.metrics();
        self.options.theme = theme;
        if resize {
            self.refresh(window, cx);
        }
        cx.notify();
    }

    pub fn set_resources(
        &mut self,
        resources: RibbonResources,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.options.resources == resources {
            return;
        }
        self.icons = resources.validate_icons(cx);
        self.options.resources = resources;
        self.refresh(window, cx);
        cx.notify();
    }

    pub fn set_name(
        &mut self,
        name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Result<(), OptionsError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(OptionsError::EmptyName);
        }
        if self.options.name != name {
            self.options.name = name;
            cx.notify();
        }
        Ok(())
    }

    pub fn set_direction(&mut self, direction: Direction, cx: &mut Context<Self>) {
        if self.options.direction != direction {
            self.options.direction = direction;
            self.invalidate_input();
            cx.notify();
        }
    }

    /// Suspend before removing a retained entity from its host's render tree.
    pub fn set_suspended(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.suspended == value {
            return;
        }
        self.suspended = value;
        self.invalidate_input();
        if value && self.handles.values().any(|h| h.is_focused(window)) {
            self.exit(window, cx);
        }
        cx.notify();
    }

    pub fn focus_entry(&self, window: &mut Window, cx: &mut App) -> bool {
        if !self.suspended
            && let Some(target) = &self.entry
        {
            window.focus(&self.handles[target], cx);
            return true;
        }
        false
    }

    fn exit(&self, window: &mut Window, cx: &mut App) {
        if let Some(fallback) = &self.options.fallback {
            window.focus(fallback, cx);
        } else {
            window.blur(cx);
        }
    }

    fn invalidate_input(&mut self) {
        self.press = None;
        self.generation = self.generation.wrapping_add(1);
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = Presentation::new(&self.session, &self.options, &self.icons, window);
        self.reconcile_focus(window, cx);
    }

    pub(super) fn update_scale(&mut self, window: &Window) {
        if self.view.scale != window.scale_factor() {
            self.view = Presentation::new(&self.session, &self.options, &self.icons, window);
            self.invalidate_input();
        }
    }

    fn reconcile_focus(&mut self, window: &mut Window, cx: &mut App) {
        self.invalidate_input();
        let mut old = std::mem::take(&mut self.handles);
        self.entry = None;
        for target in &self.view.order {
            let enabled = match target {
                Target::Placement(id) => self.session.placement_state(id),
                _ => self.session.state(target),
            }
            .is_ok_and(|s| s.visible && s.enabled);
            if !enabled {
                continue;
            }
            if let Target::Tab(id) = target
                && (self.entry.is_none() || self.session.selected_tab() == Some(id))
            {
                self.entry = Some(target.clone());
            }
            let handle = old.remove(target).unwrap_or_else(|| cx.focus_handle());
            let stop = matches!(target, Target::Placement(_));
            self.handles.insert(target.clone(), handle.tab_stop(stop));
        }
        if let Some(target) = &self.entry {
            let handle = self.handles.get_mut(target).unwrap();
            *handle = handle.clone().tab_stop(true);
        }
        if old.values().any(|h| h.is_focused(window)) && !self.focus_entry(window, cx) {
            self.exit(window, cx);
        }
    }
}
