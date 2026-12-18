//! Behavioral contract for a host with no UI framework.
#[path = "../../../fixtures/editor.rs"]
mod common;
use common::editor;
use ribbonkit_core::{
    Activation, CommandHost, CommandId, CommandKind, Input, RibbonDraft, RibbonSession,
    SessionError, Tab, TabId, Target,
    Update::{Checked, Enabled, Visible},
};
use std::sync::Arc;

fn session() -> RibbonSession {
    RibbonSession::new(editor().build().unwrap())
}

fn select(tab: &str) -> Input {
    Input::SelectTab(tab.into())
}

fn activate(placement: &str) -> Input {
    Input::Activate(placement.into())
}

fn tab(id: &str) -> Target {
    Target::Tab(id.into())
}

fn item(id: &str) -> Target {
    Target::Placement(id.into())
}

fn bold() -> Target {
    Target::Command("format.bold".into())
}

#[test]
fn fallback_uses_first_visible_tab_even_when_disabled() {
    let mut draft = editor();
    draft.tabs.insert(1, Tab::new("tab.insert", "Insert"));
    let mut ribbon =
        RibbonSession::with_selection(draft.build().unwrap(), Some("tab.insert".into()));
    assert_eq!(ribbon.selected_index(), Some(1));
    assert!(!ribbon.dispatch(select("tab.insert")).unwrap().changed);

    ribbon
        .apply([
            Enabled(tab("tab.home"), false),
            Visible(tab("tab.insert"), false),
        ])
        .unwrap();
    assert_eq!(ribbon.selected_index(), Some(0));
    assert_eq!(
        ribbon.dispatch(select("tab.home")).unwrap_err(),
        SessionError::Disabled(tab("tab.home"))
    );
    assert_eq!(
        ribbon.dispatch(activate("bold.primary")).unwrap_err(),
        SessionError::Disabled(item("bold.primary"))
    );
    assert_eq!(
        ribbon.dispatch(select("tab.insert")).unwrap_err(),
        SessionError::Hidden(tab("tab.insert"))
    );
    assert_eq!(
        ribbon.dispatch(select("missing")).unwrap_err(),
        SessionError::Unknown(tab("missing"))
    );
    assert_eq!(ribbon.selected_index(), Some(0));

    ribbon
        .apply([
            Visible(tab("tab.home"), false),
            Visible(tab("tab.view"), false),
        ])
        .unwrap();
    assert_eq!(ribbon.selected_tab(), None);
    assert_eq!(ribbon.selected_index(), None);
    ribbon.apply([Visible(tab("tab.view"), true)]).unwrap();
    assert_eq!(ribbon.selected_index(), Some(2));
    ribbon.apply([Visible(tab("tab.home"), true)]).unwrap();
    assert_eq!(ribbon.selected_tab().map(TabId::as_str), Some("tab.view"));
}

#[test]
fn selection_follows_id_across_definition_changes_and_drops_removed_overrides() {
    let mut ribbon =
        RibbonSession::with_selection(editor().build().unwrap(), Some("missing".into()));
    assert_eq!(ribbon.selected_index(), Some(0));
    let outcome = ribbon.dispatch(select("tab.view")).unwrap();
    assert!(outcome.changed && outcome.activation.is_none());
    ribbon.apply([Checked("format.bold".into(), true)]).unwrap();
    let mut draft = editor();
    draft.tabs.reverse();
    ribbon.replace_definition(draft.build().unwrap());
    assert_eq!(ribbon.selected_tab().map(TabId::as_str), Some("tab.view"));
    assert_eq!(ribbon.selected_index(), Some(0));
    assert_eq!(ribbon.state(&bold()).unwrap().checked, Some(true));

    let mut draft = editor();
    draft.tabs.pop();
    draft.commands[0].kind = CommandKind::Action;
    ribbon.replace_definition(draft.build().unwrap());
    assert_eq!(ribbon.selected_tab().map(TabId::as_str), Some("tab.home"));
    assert_eq!(ribbon.state(&bold()).unwrap().checked, None);
    ribbon.apply([Enabled(bold(), false)]).unwrap();
    ribbon.replace_definition(RibbonDraft::default().build().unwrap());
    assert_eq!(ribbon.selected_tab(), None);
    assert_eq!(ribbon.state(&bold()), Err(SessionError::Unknown(bold())));
    ribbon.replace_definition(editor().build().unwrap());
    assert!(ribbon.state(&bold()).unwrap().enabled);
}

#[test]
fn batches_validate_before_commit_and_ignore_transient_changes() {
    let mut ribbon = session();
    assert!(ribbon.dispatch(select("tab.view")).unwrap().changed);
    let view = tab("tab.view");
    assert!(
        !ribbon
            .apply([
                Visible(view.clone(), false),
                Checked("format.bold".into(), true),
                Visible(view.clone(), true),
                Checked("format.bold".into(), false),
            ])
            .unwrap()
    );
    assert_eq!(ribbon.selected_index(), Some(1));

    for (invalid, error) in [
        (
            Checked("edit.paste".into(), true),
            SessionError::NotToggle("edit.paste".into()),
        ),
        (
            Enabled(item("missing"), false),
            SessionError::Unknown(item("missing")),
        ),
        (
            Visible(tab("missing"), false),
            SessionError::Unknown(tab("missing")),
        ),
    ] {
        assert_eq!(
            ribbon.apply([
                Visible(view.clone(), false),
                Checked("format.bold".into(), true),
                invalid
            ]),
            Err(error)
        );
        assert_eq!(ribbon.selected_index(), Some(1));
        assert!(ribbon.state(&view).unwrap().visible);
        assert_eq!(ribbon.state(&bold()).unwrap().checked, Some(false));
    }
}

#[test]
fn host_writes_merge_fields_preserve_hidden_toggles_and_report_only_changes() {
    let mut ribbon = session();
    let batch = [
        Visible(bold(), false),
        Enabled(bold(), false),
        Checked("format.bold".into(), true),
    ];
    assert!(ribbon.apply(batch.clone()).unwrap());
    assert!(!ribbon.apply(batch).unwrap());
    assert!(!ribbon.apply([]).unwrap());
    assert_eq!(
        ribbon.dispatch(activate("bold.favorite")).unwrap_err(),
        SessionError::Hidden(item("bold.favorite"))
    );
    assert!(ribbon.apply([Visible(bold(), true)]).unwrap());
    let state = ribbon.placement_state(&"bold.favorite".into()).unwrap();
    assert!(state.visible && !state.enabled);
    assert_eq!(state.checked, Some(true));
    ribbon.apply([Enabled(bold(), true)]).unwrap();
    let click = ribbon
        .dispatch(activate("bold.primary"))
        .unwrap()
        .activation
        .unwrap();
    assert_eq!(click.checked, Some(false));
}

#[test]
fn placement_and_group_flags_restrict_only_their_own_route() {
    for (target, shared) in [
        (item("bold.primary"), false),
        (Target::Group("group.font".into()), false),
        (tab("tab.home"), true),
        (bold(), true),
    ] {
        for hidden in [true, false] {
            let mut ribbon = session();
            let update = if hidden {
                Visible(target.clone(), false)
            } else {
                Enabled(target.clone(), false)
            };
            ribbon.apply([update]).unwrap();
            let state = ribbon.placement_state(&"bold.primary".into()).unwrap();
            assert!(!state.enabled || !state.visible);
            assert!(ribbon.dispatch(activate("bold.primary")).is_err());
            assert_eq!(ribbon.state(&bold()).unwrap().checked, Some(false));
            assert_eq!(ribbon.dispatch(activate("bold.favorite")).is_ok(), !shared);
            assert_eq!(ribbon.state(&bold()).unwrap().checked, Some(!shared));
        }
    }
}

#[test]
fn stale_or_missing_input_never_toggles_a_command() {
    let mut ribbon = session();
    let queued = activate("bold.primary");
    assert!(ribbon.dispatch(select("tab.view")).unwrap().changed);
    assert_eq!(
        ribbon.dispatch(queued).unwrap_err(),
        SessionError::InactiveTab("tab.home".into())
    );
    assert!(
        !ribbon
            .placement_state(&"bold.primary".into())
            .unwrap()
            .visible
    );
    assert_eq!(
        ribbon.dispatch(activate("removed")).unwrap_err(),
        SessionError::Unknown(item("removed"))
    );
    assert_eq!(ribbon.state(&bold()).unwrap().checked, Some(false));
}

#[test]
fn sessions_share_a_definition_but_never_live_state() {
    let definition = Arc::new(editor().build().unwrap());
    let mut a = RibbonSession::new(definition.clone());
    let b = RibbonSession::new(definition);
    assert!(std::ptr::eq(a.definition(), b.definition()));
    let outcome = a.dispatch(activate("bold.favorite")).unwrap();
    assert!(outcome.changed);
    let click = outcome.activation.unwrap();
    assert_eq!(click.placement.as_str(), "bold.favorite");
    assert_eq!(click.command.unwrap().as_str(), "format.bold");
    assert_eq!(click.checked, Some(true));
    for id in ["bold.primary", "bold.favorite"] {
        assert_eq!(a.placement_state(&id.into()).unwrap().checked, Some(true));
        assert_eq!(b.placement_state(&id.into()).unwrap().checked, Some(false));
    }
    a.apply([Visible(tab("tab.home"), false)]).unwrap();
    assert_eq!(a.selected_index(), Some(1));
    assert_eq!(b.selected_index(), Some(0));
}

// The binding belongs to the consumer. The same command may acquire a new
// handler, document target and argument while its click is being processed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    handler: &'static str,
    target: &'static str,
    parameter: u32,
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Click(Option<bool>),
    Execute(Binding),
}

struct Editor {
    ribbon: RibbonSession,
    binding: Option<Binding>,
    allowed: bool,
    on_click: fn(&mut Self),
    log: Vec<Event>,
}

impl Editor {
    fn new() -> Self {
        Self {
            ribbon: session(),
            binding: Some(Binding {
                handler: "apply",
                target: "first",
                parameter: 1,
            }),
            allowed: true,
            on_click: |_| {},
            log: vec![],
        }
    }
}

impl CommandHost for Editor {
    type Binding = Binding;

    fn on_click(&mut self, activation: &Activation) {
        if let Some(checked) = activation.checked {
            for id in ["bold.primary", "bold.favorite"] {
                assert_eq!(
                    self.ribbon.placement_state(&id.into()).unwrap().checked,
                    Some(checked)
                );
            }
        }
        self.log.push(Event::Click(activation.checked));
        (self.on_click)(self);
    }

    fn resolve(&self, source: &CommandId) -> Option<Binding> {
        let flags = self.ribbon.state(&Target::Command(source.clone())).ok()?;
        if flags.enabled && flags.visible {
            self.binding
        } else {
            None
        }
    }

    fn can_execute(&self, _: &Binding) -> bool {
        self.allowed
    }

    fn execute(&mut self, binding: Binding) {
        self.log.push(Event::Execute(binding));
    }
}

#[test]
fn both_placements_commit_state_then_click_then_execute_the_current_binding_once() {
    let mut host = Editor::new();
    let original = host.binding.unwrap();
    const REPLACEMENT: Binding = Binding {
        handler: "preview",
        target: "second",
        parameter: 2,
    };
    let first = host.ribbon.dispatch(activate("bold.primary")).unwrap();
    assert!(first.activation.unwrap().deliver(&mut host));
    host.on_click = |host| host.binding = Some(REPLACEMENT);
    let second = host.ribbon.dispatch(activate("bold.favorite")).unwrap();
    assert!(second.activation.unwrap().deliver(&mut host));
    assert_eq!(
        host.log,
        [
            Event::Click(Some(true)),
            Event::Execute(original),
            Event::Click(Some(false)),
            Event::Execute(REPLACEMENT),
        ]
    );
}

#[test]
fn click_can_veto_or_remove_the_binding_without_rolling_back_the_toggle() {
    let mut host = Editor::new();
    host.on_click = |host| host.allowed = false;
    let click = host
        .ribbon
        .dispatch(activate("bold.favorite"))
        .unwrap()
        .activation
        .unwrap();
    assert!(!click.deliver(&mut host));
    assert_eq!(host.ribbon.state(&bold()).unwrap().checked, Some(true));
    host.allowed = true;
    host.on_click = |host| host.binding = None;
    let click = host
        .ribbon
        .dispatch(activate("bold.primary"))
        .unwrap()
        .activation
        .unwrap();
    assert!(!click.deliver(&mut host));
    assert_eq!(
        host.log,
        [Event::Click(Some(true)), Event::Click(Some(false))]
    );
}

#[test]
fn click_can_update_the_session_before_resolving_the_command() {
    let mut host = Editor::new();
    host.on_click = |host| {
        host.ribbon.apply([Enabled(bold(), false)]).unwrap();
    };
    let outcome = host.ribbon.dispatch(activate("bold.primary")).unwrap();
    assert!(!outcome.activation.unwrap().deliver(&mut host));
    let other = host
        .ribbon
        .placement_state(&"bold.favorite".into())
        .unwrap();
    assert!(!other.enabled);
    assert_eq!(other.checked, Some(true));
    assert!(host.ribbon.dispatch(activate("bold.favorite")).is_err());
    assert_eq!(host.log, [Event::Click(Some(true))]);
}

#[test]
fn replacing_a_definition_refreshes_launcher_defaults_independently_of_enabled_state() {
    let mut ribbon = session();
    let slot = item("font.launcher");
    ribbon.apply([Enabled(slot.clone(), false)]).unwrap();
    let mut draft = editor();
    draft.tabs[0].groups[0].launcher.as_mut().unwrap().visible = true;
    ribbon.replace_definition(draft.build().unwrap());
    let state = ribbon.state(&slot).unwrap();
    assert!(state.visible && !state.enabled);
    ribbon.apply([Enabled(slot, true)]).unwrap();
    assert!(
        ribbon
            .dispatch(activate("font.launcher"))
            .unwrap()
            .activation
            .is_some()
    );
}

#[test]
fn ordinary_actions_and_launchers_deliver_clicks_without_paint_changes() {
    let mut host = Editor::new();
    let action = host.ribbon.dispatch(activate("paste.favorite")).unwrap();
    assert!(!action.changed);
    let paste = action.activation.unwrap();
    assert!(!paste.is_launcher);
    assert_eq!(paste.command.as_ref().unwrap().as_str(), "edit.paste");
    assert!(paste.deliver(&mut host));

    let launcher = item("font.launcher");
    assert_eq!(
        host.ribbon.dispatch(activate("font.launcher")).unwrap_err(),
        SessionError::Hidden(launcher.clone())
    );
    host.ribbon.apply([Visible(launcher, true)]).unwrap();
    let launch = host.ribbon.dispatch(activate("font.launcher")).unwrap();
    assert!(!launch.changed);
    let click = launch.activation.unwrap();
    assert!(click.is_launcher);
    assert_eq!(click.group.as_str(), "group.font");
    assert_eq!(click.command.as_ref().unwrap().as_str(), "font.options");
    assert!(click.deliver(&mut host));

    let mut draft = editor();
    let slot = draft.tabs[0].groups[0].launcher.as_mut().unwrap();
    slot.visible = true;
    slot.command = None;
    host.ribbon = RibbonSession::new(draft.build().unwrap());
    let event = host
        .ribbon
        .dispatch(activate("font.launcher"))
        .unwrap()
        .activation
        .unwrap();
    assert!(event.is_launcher && event.command.is_none());
    assert!(!event.deliver(&mut host));
    let binding = host.binding.unwrap();
    assert_eq!(
        host.log,
        [
            Event::Click(None),
            Event::Execute(binding),
            Event::Click(None),
            Event::Execute(binding),
            Event::Click(None),
        ]
    );
}
