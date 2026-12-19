//! Host state for the diagnostic. All ribbon decisions go through the public APIs.
use super::Language;
use gpui::{Context, Window};
use ribbonkit_core::{
    Activation, CommandHost, CommandId, NodeState, RibbonSession, TabId, Target, Update,
};
use ribbonkit_gpui::Ribbon;
use ribbonkit_themes::{Density, Direction, Mode, Office2024, Rgb, Theme};

const TEAL: Rgb = Rgb(0, 121, 107);

#[derive(Clone, Copy, Debug)]
pub(super) enum Setting {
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

pub(super) struct Demo {
    pub theme: Theme,
    pub language: Language,
    pub rtl: bool,
    pub narrow: bool,
    pub log: ActionLog,
    settings: Office2024,
    hidden: Option<TabId>,
    bold: CommandId,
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
            hidden: None,
            bold: "format.bold".into(),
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

    pub fn bold(&self, session: &RibbonSession) -> NodeState {
        session.state(&Target::Command(self.bold.clone())).unwrap()
    }

    pub fn selected_for(&self, option: Setting, session: &RibbonSession) -> bool {
        match option {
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
            Setting::Disable => !self.bold(session).enabled,
            Setting::Check => self.bold(session).checked == Some(true),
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
        match option {
            Setting::Language => self.set_language(self.language.next(), ribbon, window, cx),
            Setting::Narrow => {
                self.narrow = next;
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
                update = Some(Update::Enabled(Target::Command(self.bold.clone()), !next));
            }
            Setting::Check => {
                update = Some(Update::Checked(self.bold.clone(), next));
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
