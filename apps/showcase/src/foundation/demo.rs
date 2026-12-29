//! Host state for the diagnostic. All ribbon decisions go through the public APIs.
use super::Language;
use gpui::{Context, Window};
use ribbonkit_core::{
    Activation, CommandHost, CommandId, GroupTier, NodeState, RibbonSession, TabId, Target, Update,
};
use ribbonkit_gpui::Ribbon;
use ribbonkit_themes::{Density, Direction, Mode, Office2024, Rgb, Theme};

const TEAL: Rgb = Rgb(0, 121, 107);

#[derive(Clone, Copy, Debug)]
pub(super) enum Setting {
    ReduceMotion,
    Adaptive,
    Controls,
    InlineOnly,
    Width,
    Inspect,
    Narrow,
    Language,
    LockHome,
    LockClipboard,
    Direction,
    Accent,
    Title,
    Touch,
    Disable,
    Check,
    TabVisibility,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum PreviewWidth {
    #[default]
    Auto,
    Full,
    Step,
    Minimum,
    Overflow,
}

impl PreviewWidth {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Full => "Full",
            Self::Step => "First step",
            Self::Minimum => "Minimum",
            Self::Overflow => "Overflow",
        }
    }

    pub fn limit(self, ribbon: &Ribbon) -> Option<f32> {
        let mut widths = ribbon.inline_widths()?;
        let width = match self {
            Self::Auto => return None,
            Self::Full => widths.next()?,
            // Options can resize its divider or collapse before Paste reorients.
            Self::Step
                if ribbon
                    .session()
                    .selected_tab()
                    .is_some_and(|id| id.as_str() == "tab.controls") =>
            {
                ribbon
                    .first_reduced_width(&"group.splits".into())
                    .or_else(|| widths.nth(1))?
            }
            Self::Step => widths.nth(1)?,
            Self::Minimum => widths.next_back()?,
            Self::Overflow => (widths.next_back()? - 64.).max(1.),
        };
        // Include the editor's own border on each side.
        Some(width.ceil() + 2.)
    }
}

pub(super) struct Demo {
    pub theme: Theme,
    pub language: Language,
    pub rtl: bool,
    pub narrow: bool,
    pub adaptive: bool,
    pub controls: bool,
    pub inline_only: bool,
    reduce_motion: bool,
    pub width: PreviewWidth,
    pub report: Option<String>,
    pub log: ActionLog,
    settings: Office2024,
    hidden: Option<TabId>,
}

impl Default for Demo {
    fn default() -> Self {
        let settings = Office2024::default();
        Self {
            theme: settings.resolve(),
            settings,
            language: Language::English,
            rtl: false,
            narrow: false,
            adaptive: false,
            controls: false,
            inline_only: false,
            reduce_motion: false,
            width: PreviewWidth::Auto,
            report: None,
            hidden: None,
            log: ActionLog::default(),
        }
    }
}

impl Demo {
    pub fn set_dark(&mut self, dark: bool) {
        let mode = if dark { Mode::Dark } else { Mode::Light };
        if self.settings.mode != mode {
            self.settings.mode = mode;
            self.theme = self.settings.resolve();
        }
    }

    pub fn toggle_source(&self, session: &RibbonSession) -> (&'static str, &'static str) {
        if self.controls
            && session
                .selected_tab()
                .is_some_and(|id| id.as_str() == "tab.controls")
        {
            ("Guides", "view.guides")
        } else {
            ("Bold", "format.bold")
        }
    }

    pub fn toggle_state(&self, session: &RibbonSession) -> NodeState {
        session
            .state(&Target::Command(self.toggle_source(session).1.into()))
            .unwrap()
    }

    pub fn selected_for(&self, option: Setting, session: &RibbonSession) -> bool {
        match option {
            Setting::Adaptive => self.adaptive,
            Setting::Controls => self.controls,
            Setting::InlineOnly => self.inline_only,
            Setting::ReduceMotion => self.reduce_motion,
            Setting::Width | Setting::Inspect => false,
            Setting::Narrow => self.narrow,
            Setting::Language => false,
            Setting::LockHome => {
                !session
                    .state(&Target::Tab("tab.home".into()))
                    .unwrap()
                    .enabled
            }
            Setting::LockClipboard => session
                .state(&Target::Group("group.clipboard".into()))
                .is_ok_and(|s| !s.enabled),
            Setting::Direction => self.rtl,
            Setting::Accent => self.settings.accent.is_some(),
            Setting::Title => self.settings.colored_title,
            Setting::Touch => self.settings.density == Density::Touch,
            Setting::Disable => !self.toggle_state(session).enabled,
            Setting::Check => self.toggle_state(session).checked == Some(true),
            Setting::TabVisibility => self.hidden.is_some(),
        }
    }

    pub fn tab_action(&self, session: &RibbonSession) -> String {
        let (verb, id) = match &self.hidden {
            Some(id) => ("Show", id),
            None => ("Hide", session.selected_tab().unwrap()),
        };
        let tab = session.definition().tab(id).unwrap();
        format!("{verb} {}", tab.label.fallback)
    }

    pub fn set_language(
        &mut self,
        language: Language,
        ribbon: &mut Ribbon,
        window: &mut Window,
        cx: &mut Context<Ribbon>,
    ) {
        self.language = language;
        ribbon.set_name(language.ribbon_name(), cx).unwrap();
        ribbon.set_resources(language.resources(), window, cx);
    }

    pub fn toggle(
        &mut self,
        option: Setting,
        ribbon: &mut Ribbon,
        window: &mut Window,
        cx: &mut Context<Ribbon>,
    ) {
        let next = !self.selected_for(option, ribbon.session());
        let mut update = None;
        let previous = self.settings;
        self.report = None;
        match option {
            Setting::ReduceMotion => {
                self.reduce_motion = next;
                ribbon.set_reduce_motion(next, cx);
            }
            Setting::Adaptive | Setting::InlineOnly | Setting::Controls => {
                if matches!(option, Setting::Controls) {
                    self.controls = next;
                    self.adaptive = true;
                    self.inline_only = false;
                } else if matches!(option, Setting::Adaptive) {
                    self.controls = false;
                    self.adaptive = next;
                    self.inline_only = false;
                } else {
                    self.inline_only = next;
                }
                self.width = PreviewWidth::Auto;
                ribbon.set_minimized(false, window, cx);
                ribbon.set_minimizable(self.adaptive && !self.inline_only, window, cx);
                ribbon.replace_definition(
                    super::mount::editor_definition(self.adaptive, self.inline_only, self.controls),
                    window,
                    cx,
                );
                if self
                    .hidden
                    .as_ref()
                    .is_some_and(|id| ribbon.session().definition().tab(id).is_none())
                {
                    self.hidden = None;
                }
                if self.controls {
                    ribbon
                        .apply(
                            [
                                Update::Enabled(
                                    Target::Choice("spacing".into(), "medium".into()),
                                    false,
                                ),
                                Update::Enabled(Target::Placement("select.objects".into()), false),
                                Update::Enabled(Target::Placement("paste.link".into()), false),
                                Update::Visible(Target::Placement("select.hidden".into()), false),
                            ],
                            window,
                            cx,
                        )
                        .unwrap();
                    ribbon
                        .select_tab("tab.controls".into(), window, cx)
                        .unwrap();
                }
                if self.adaptive {
                    update = Some(Update::Enabled(
                        Target::Command("edit.advanced".into()),
                        false,
                    ));
                }
            }
            Setting::Width => {
                self.narrow = false;
                self.width = match self.width {
                    PreviewWidth::Auto => PreviewWidth::Full,
                    PreviewWidth::Full => PreviewWidth::Step,
                    PreviewWidth::Step => PreviewWidth::Minimum,
                    PreviewWidth::Minimum => PreviewWidth::Overflow,
                    PreviewWidth::Overflow => PreviewWidth::Auto,
                };
            }
            Setting::Inspect => {
                if ribbon.is_minimized() && !ribbon.is_temporary_body_open() {
                    self.report = Some(format!("Minimized  ·  Clicks {}", self.log.clicks));
                }
                if let Some(fit) = ribbon.inline_fit() {
                    let tiers: String = fit
                        .groups
                        .iter()
                        .map(|(_, tier)| match tier {
                            GroupTier::Full => 'F',
                            GroupTier::Intermediate => 'I',
                            GroupTier::Smallest => 'S',
                            GroupTier::Collapsed => 'C',
                        })
                        .collect();
                    let scroll = ribbon.scroll_state();
                    let pending = if scroll.strip.target != fit.strip_offset
                        || scroll.body.target != fit.body_offset
                    {
                        format!(" → {:.0}/{:.0}", scroll.strip.target, scroll.body.target)
                    } else {
                        String::new()
                    };
                    self.report = Some(format!(
                        "{:.0}/{:.0} px  ·  {tiers}  ·  Pan {:.0}/{:.0}{pending}  ·  Clicks {}",
                        fit.viewport,
                        fit.extent,
                        fit.strip_offset,
                        fit.body_offset,
                        self.log.clicks
                    ));
                }
            }
            Setting::Language => self.set_language(self.language.next(), ribbon, window, cx),
            Setting::Narrow => {
                self.narrow = next;
                self.width = PreviewWidth::Auto;
            }
            Setting::Direction => {
                self.rtl = next;
                ribbon.set_direction(if next { Direction::Rtl } else { Direction::Ltr }, cx);
            }
            Setting::LockHome => {
                update = Some(Update::Enabled(Target::Tab("tab.home".into()), !next));
            }
            Setting::LockClipboard => {
                update = Some(Update::Enabled(
                    Target::Group("group.clipboard".into()),
                    !next,
                ));
            }
            Setting::Disable => {
                let (_, source) = self.toggle_source(ribbon.session());
                // Disable both Guides presentations and the split's own menu
                // in one update, including any currently open menu rows.
                let command = Update::Enabled(Target::Command(source.into()), !next);
                let split = (source == "view.guides")
                    .then(|| Update::Enabled(Target::Placement("split.guides".into()), !next));
                ribbon
                    .apply(std::iter::once(command).chain(split), window, cx)
                    .expect("valid editor update");
            }
            Setting::Check => {
                update = Some(Update::Checked(
                    self.toggle_source(ribbon.session()).1.into(),
                    next,
                ));
            }
            Setting::TabVisibility => {
                // Restore the hidden tab before hiding another.
                let id = self
                    .hidden
                    .take()
                    .or_else(|| ribbon.session().selected_tab().cloned())
                    .unwrap();
                self.hidden = next.then_some(id.clone());
                update = Some(Update::Visible(Target::Tab(id), !next));
            }
            Setting::Accent => self.settings.accent = next.then_some(TEAL),
            Setting::Title => self.settings.colored_title = next,
            Setting::Touch => {
                self.settings.density = if next {
                    Density::Touch
                } else {
                    Density::Compact
                }
            }
        }
        if let Some(update) = update {
            ribbon
                .apply([update], window, cx)
                .expect("valid editor update");
        } else if previous != self.settings {
            self.theme = self.settings.resolve();
            ribbon.set_theme(self.theme.clone(), window, cx);
        }
    }
}

#[derive(Default)]
pub(super) struct ActionLog {
    pub last: Option<String>,
    pub clicks: u32,
    pub executions: u32,
}

impl ActionLog {
    pub fn deliver(&mut self, click: Activation, session: &RibbonSession) {
        click.deliver(&mut Commands { log: self, session });
    }
}

struct Commands<'a> {
    log: &'a mut ActionLog,
    session: &'a RibbonSession,
}

impl CommandHost for Commands<'_> {
    type Binding = CommandId;

    fn on_click(&mut self, a: &Activation) {
        self.log.clicks += 1;
        self.log.last = Some(a.placement.to_string());
    }

    fn resolve(&self, id: &CommandId) -> Option<Self::Binding> {
        self.session
            .state(&Target::Command(id.clone()))
            .is_ok_and(|s| s.visible && s.enabled)
            .then(|| id.clone())
    }

    fn can_execute(&self, _: &Self::Binding) -> bool {
        true
    }

    fn execute(&mut self, _: Self::Binding) {
        // This host logs actions, including Paste, without touching the clipboard.
        self.log.executions += 1;
    }
}
