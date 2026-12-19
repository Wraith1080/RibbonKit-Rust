use crate::{
    OptionsError, RibbonOptions, RibbonResources,
    presentation::{Presentation, TextCache},
    resources::Icons,
    viewport::{HeaderAnchor, Scroll},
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

/// Cumulative counters for this mount, with current cache and focus handle counts.
/// An arrangement is one prepaint of the strip or body viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RibbonDiagnostics {
    pub renders: u64,
    pub projections: u64,
    pub requests: u64,
    pub misses: u64,
    pub arrangements: u64,
    pub entries: usize,
    pub handles: usize,
}

/// Mount once per ribbon, then compose the retained entity in the host's render tree.
/// Capture the editor weakly in the activation sink. Delivery occurs synchronously
/// outside the ribbon update, so the host can immediately write back to this view.
pub struct Ribbon {
    pub(super) session: RibbonSession,
    pub(super) options: RibbonOptions,
    icons: Icons,
    pub(super) view: Presentation,
    pub(super) cache: TextCache,
    pub(super) strip: Scroll,
    pub(super) header_anchor: HeaderAnchor,
    pub(super) body: Scroll,
    pub(super) keyboard_focus: Option<Target>,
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
        let mut cache = TextCache::new(options.diagnostics);
        let view = Presentation::new(&session, &options, &icons, window, &mut cache);
        let mut this = Self {
            session,
            options,
            icons,
            view,
            cache,
            strip: Scroll::default(),
            header_anchor: HeaderAnchor::default(),
            body: Scroll::default(),
            keyboard_focus: None,
            handles: HashMap::new(),
            entry: None,
            suspended: false,
            generation: 0,
            press: None,
            sink: Rc::new(sink),
        };
        this.reconcile_focus(window, cx);
        cx.observe_window_activation(window, |this, w, cx| {
            if !w.is_window_active() && this.press.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        this
    }

    pub fn session(&self) -> &RibbonSession {
        &self.session
    }

    /// Available when enabled through [`RibbonOptions::diagnostics`].
    pub fn diagnostics(&self) -> Option<RibbonDiagnostics> {
        self.cache.stats.map(|stats| RibbonDiagnostics {
            arrangements: self.strip.arrangements() + self.body.arrangements(),
            handles: self.handles.len(),
            ..stats
        })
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
        self.cache.prune(&self.session);
        self.refresh(window, cx);
        self.notify(previous, cx);
    }

    fn notify(&self, previous: Option<TabId>, cx: &mut Context<Self>) {
        if self.session.selected_tab() != previous.as_ref() {
            self.body.reset();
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
        if !self.options.resources.same_icons(&resources) {
            self.icons = resources.validate_icons(cx);
        }
        if self.options.resources.locale() != resources.locale() {
            self.cache.clear();
        }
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
        self.project(window);
        self.reconcile_focus(window, cx);
    }

    fn project(&mut self, window: &Window) {
        if self.view.scale != window.scale_factor() {
            self.cache.clear();
        }
        self.view = Presentation::new(
            &self.session,
            &self.options,
            &self.icons,
            window,
            &mut self.cache,
        );
    }

    pub(super) fn update_scale(&mut self, window: &Window) {
        if self.view.scale != window.scale_factor() {
            self.project(window);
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
