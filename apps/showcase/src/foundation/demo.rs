//! Host state for the diagnostic. All ribbon decisions go through the public APIs.
use crate::editor;
use ribbonkit_core::{
    Activation, CommandHost, CommandId, Input, Label, NodeState, RibbonSession, TabId, Target,
    Update,
};
use ribbonkit_themes::{Density, Mode, Office2024, Rgb, Theme};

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
    pub session: RibbonSession,
    pub theme: Theme,
    pub rtl: bool,
    pub narrow: bool,
    pub indonesian: bool,
    pub log: ActionLog,
    settings: Office2024,
    pub hidden: Option<TabId>,
    bold: CommandId,
}

impl Default for Demo {
    fn default() -> Self {
        let mut session =
            RibbonSession::new(editor::editor().build().expect("valid editor fixture"));
        session
            .apply([Update::Visible(
                Target::Placement("font.launcher".into()),
                true,
            )])
            .unwrap();
        let settings = Office2024::default();
        Self {
            session,
            theme: settings.resolve(),
            settings,
            rtl: false,
            narrow: false,
            indonesian: false,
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

    pub fn localized(&self, label: &Label) -> Option<&'static str> {
        if !self.indonesian {
            return None;
        }
        match label.localization_key.as_deref() {
            Some("commands.bold") => Some("Tebal"),
            _ => None,
        }
    }

    pub fn eligible(&self, target: &Target) -> bool {
        let state = match target {
            Target::Placement(id) => self.session.placement_state(id),
            _ => self.session.state(target),
        };
        state.is_ok_and(|s| s.visible && s.enabled)
    }

    pub fn input(&mut self, input: Input) -> bool {
        let Ok(outcome) = self.session.dispatch(input) else {
            return false;
        };
        if let Some(click) = outcome.activation {
            self.log.deliver(click, &self.session);
            return true;
        }
        outcome.changed
    }

    pub fn selected(&self, option: Setting) -> bool {
        self.selected_for(option, &self.session)
    }

    pub fn selected_for(&self, option: Setting, session: &RibbonSession) -> bool {
        match option {
            Setting::Narrow => self.narrow,
            Setting::Language => self.indonesian,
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

    pub fn toggle(&mut self, option: Setting) -> bool {
        let next = !self.selected(option);
        let previous = self.settings;
        match option {
            Setting::Narrow => self.narrow = next,
            Setting::Language => self.indonesian = next,
            Setting::LockHome | Setting::LockClipboard => return false,
            Setting::Direction => self.rtl = next,
            Setting::Disable => {
                return self
                    .session
                    .apply([Update::Enabled(Target::Command(self.bold.clone()), !next)])
                    .unwrap();
            }
            Setting::Check => {
                return self
                    .session
                    .apply([Update::Checked(self.bold.clone(), next)])
                    .unwrap();
            }
            Setting::TabVisibility => {
                // The fixture has two tabs. Restore the hidden tab before hiding another.
                let id = self
                    .hidden
                    .clone()
                    .or_else(|| self.session.selected_tab().cloned())
                    .unwrap();
                let changed = self
                    .session
                    .apply([Update::Visible(Target::Tab(id.clone()), !next)])
                    .unwrap();
                self.hidden = next.then_some(id);
                return changed;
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
        if previous != self.settings {
            self.theme = self.settings.resolve();
        }
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    fn activate(id: &str) -> Input {
        Input::Activate(id.into())
    }

    #[test]
    fn duplicate_placements_and_host_writes_share_state_but_only_clicks_execute() {
        let mut demo = Demo::default();
        let other = Demo::default();
        assert!(demo.input(activate("bold.primary")));
        assert_eq!(
            demo.session
                .placement_state(&"bold.favorite".into())
                .unwrap()
                .checked,
            Some(true)
        );
        assert!(demo.input(activate("bold.favorite")));
        assert_eq!(demo.bold(&demo.session).checked, Some(false));
        assert_eq!(demo.log.executions, 2);
        demo.toggle(Setting::Disable);
        demo.toggle(Setting::Check);
        for id in ["bold.primary", "bold.favorite"] {
            assert!(!demo.input(activate(id)));
        }
        assert_eq!(demo.log.executions, 2);
        assert_eq!(demo.log.last.as_deref(), Some("bold.favorite"));
        assert_eq!(demo.bold(&demo.session).checked, Some(true));
        assert_eq!(
            other
                .session
                .placement_state(&"bold.primary".into())
                .unwrap()
                .checked,
            Some(false)
        );
        assert!(demo.input(activate("paste.favorite")));
        assert!(demo.input(activate("font.launcher")));
        assert_eq!(demo.log.executions, 4);
        assert_eq!(demo.log.last.as_deref(), Some("font.launcher"));
    }

    #[test]
    fn presentation_and_tab_repair_preserve_command_state() {
        let mut demo = Demo::default();
        demo.input(activate("bold.primary"));
        demo.set_dark(true);
        for option in [
            Setting::Language,
            Setting::Accent,
            Setting::Title,
            Setting::Touch,
            Setting::Direction,
        ] {
            demo.toggle(option);
        }
        let label = &demo.session.definition().command(&demo.bold).unwrap().label;
        assert_eq!(label.accessible_text(demo.localized(label)), "Tebal");
        assert_eq!(demo.theme.colors().title_background, TEAL);
        assert_eq!(demo.theme.metrics().minimum_target(), 44.);
        assert_eq!(demo.session.selected_index(), Some(0));
        demo.toggle(Setting::TabVisibility);
        assert_eq!(demo.session.selected_index(), Some(1));
        assert!(!demo.input(activate("font.launcher")));
        demo.toggle(Setting::TabVisibility);
        assert_eq!(demo.session.selected_index(), Some(1));
        assert!(demo.input(Input::SelectTab("tab.home".into())));
        assert_eq!(demo.bold(&demo.session).checked, Some(true));
        assert_eq!(demo.log.executions, 1);
    }
}
