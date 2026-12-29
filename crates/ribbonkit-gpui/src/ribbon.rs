use crate::{
    OptionsError, RibbonOptions, RibbonResources,
    presentation::{Presentation, TextCache},
    resources::Icons,
    viewport::{HeaderAnchor, Motion, Scroll},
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
    /// Next-frame requests for animation, coalesced across all active tracks.
    pub motion_requests: u64,
    /// Start of the most recent ribbon render, before layout and paint.
    pub last_render: Option<std::time::Instant>,
    /// Whether the last arranged body extended past its viewport.
    pub body_clipped: bool,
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
    pub(super) icons: Icons,
    pub(super) view: Presentation,
    pub(super) cache: TextCache,
    pub(super) strip: Scroll,
    pub(super) header_anchor: HeaderAnchor,
    pub(super) body: Scroll,
    pub(super) motion: Motion,
    pub(super) transitions: crate::transitions::Transitions,
    pub(super) groups: crate::flyout::Groups,
    pub(super) surfaces: crate::menu::Surfaces,
    pub(super) minimize: crate::minimized::Minimize,
    pub(super) keyboard_focus: Option<Target>,
    pub(super) handles: HashMap<Target, FocusHandle>,
    // Only splits with two eligible parts need a second, non-Tab focus handle.
    pub(super) arrows: HashMap<Target, FocusHandle>,
    pub(super) arrow_focus: bool,
    pub(super) entry: Option<Target>,
    pub(super) suspended: bool,
    pub(super) generation: u64,
    pub(super) field_epoch: u64,
    pub(super) radio_focus: Option<(Target, ribbonkit_core::ItemId)>,
    pub(super) press: Option<Rc<crate::input::Armed>>,
    pub(super) sink: Sink,
    pub(super) value_policy: Option<crate::value::Policy>,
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
            minimize: crate::minimized::Minimize::new(options.minimizable, cx),
            session,
            options,
            icons,
            view,
            cache,
            strip: Scroll::default(),
            header_anchor: HeaderAnchor::default(),
            body: Scroll::default(),
            motion: Motion::default(),
            transitions: Default::default(),
            groups: Default::default(),
            surfaces: Default::default(),
            keyboard_focus: None,
            handles: HashMap::new(),
            arrows: HashMap::new(),
            arrow_focus: false,
            entry: None,
            suspended: false,
            generation: 0,
            field_epoch: 0,
            radio_focus: None,
            press: None,
            sink: Rc::new(sink),
            value_policy: None,
        };
        this.reconcile_focus(None, window, cx);
        cx.observe_window_activation(window, |this, w, cx| {
            if !w.is_window_active() {
                this.session.cancel_value();
                this.dismiss_menu(false, w, cx);
                this.dismiss_temporary(false, w, cx);
                this.close_flyout(false, w, cx);
                this.cancel_press(cx);
                this.strip.interrupt();
                this.body.interrupt();
                if this.transitions.active() {
                    this.transitions = Default::default();
                    cx.notify();
                }
            }
        })
        .detach();
        this
    }

    pub fn session(&self) -> &RibbonSession {
        &self.session
    }

    /// A failed body projection leaves only the tab strip mounted. The next
    /// successful layout clears the error, even without diagnostics enabled.
    pub fn layout_error(&self) -> Option<&ribbonkit_themes::layout::LayoutError> {
        self.view.error.as_ref()
    }

    /// Available when enabled through [`RibbonOptions::diagnostics`].
    pub fn diagnostics(&self) -> Option<RibbonDiagnostics> {
        self.cache.stats.map(|stats| RibbonDiagnostics {
            motion_requests: self.motion.requests.get(),
            arrangements: self.strip.arrangements() + self.body.arrangements(),
            handles: self.handles.len()
                + self.arrows.len()
                + self.surfaces.handles()
                + usize::from(self.minimize.toggle.is_some()),
            body_clipped: self.body_visible() && self.body.clipped(),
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
                self.reconcile_focus(None, window, cx);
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
            let from = self.transitions.marker().or(self.view.layout.marker);
            self.refresh(window, cx);
            if !self.suspended
                && self.strip.width() > 0.
                && let Some(start) = self.motion_start(cx)
                && let (Some(from), Some(to)) = (from, self.view.layout.marker)
            {
                let incoming = !self.is_minimized() && !self.view.layout.groups.is_empty();
                self.transitions.select(from, to, incoming, start);
            }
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
        self.close_menu(window, cx);
        self.dismiss_temporary(true, window, cx);
        self.close_flyout(true, window, cx);
        self.groups.remembered.clear();
        self.field_epoch = self.field_epoch.wrapping_add(1);
        self.radio_focus = None;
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
            self.transitions = Default::default();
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
        if value {
            self.session.cancel_value();
            self.close_menu(window, cx);
            self.dismiss_temporary(false, window, cx);
            self.close_flyout(false, window, cx);
            self.transitions = Default::default();
        }
        if value && let Some(inline) = &mut self.view.inline {
            inline.suspend();
        }
        self.invalidate_input();
        if value
            && (self.focused_target(window).is_some()
                || self
                    .minimize
                    .toggle
                    .as_ref()
                    .is_some_and(|h| h.is_focused(window)))
        {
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

    pub(super) fn exit(&self, window: &mut Window, cx: &mut App) {
        if let Some(fallback) = &self.options.fallback {
            window.focus(fallback, cx);
        } else {
            window.blur(cx);
        }
    }

    pub(super) fn invalidate_input(&mut self) {
        if let Some(f) = &self.groups.open {
            f.scroll.interrupt();
        }
        self.strip.interrupt();
        self.body.interrupt();
        self.surfaces.cancel();
        self.press = None;
        self.generation = self.generation.wrapping_add(1);
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transitions = Default::default();
        let previous = self.project(window);
        self.reconcile_focus(Some(&previous), window, cx);
    }

    fn project(&mut self, window: &Window) -> Presentation {
        if self.view.scale != window.scale_factor() {
            self.cache.clear();
        }
        let mut view = Presentation::new(
            &self.session,
            &self.options,
            &self.icons,
            window,
            &mut self.cache,
        );
        // Preserve the previous fit while refreshing density, scale or labels.
        // Prepaint will revalidate against the actual allocation.
        if let Some(old) = &self.view.inline
            && let Some(new) = &mut view.inline
        {
            new.restore(old, view.scale, &mut view.layout, &mut view.nodes);
        }
        std::mem::replace(&mut self.view, view)
    }

    pub(super) fn update_scale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view.scale != window.scale_factor() {
            self.refresh(window, cx);
        }
    }
}
