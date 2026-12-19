//! Mount the editor ribbon on first use and retain its session across page changes.
#[cfg(feature = "visual-tests")]
use super::Language;
use super::{Demo, Foundation, Setting};
use crate::{Page, Showcase, editor};
use gpui::{App, AssetSource, Context, SharedString, Window, prelude::*};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, Launcher, Placement, RibbonSession,
};
use ribbonkit_gpui::{Ribbon, RibbonOptions, SelectionChanged};
use std::borrow::Cow;

const BOLD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill-rule="evenodd" d="M5 3h8a5 5 0 0 1 3 9 5 5 0 0 1-2 9H5zM9 6v4.5h3.5a2.25 2.25 0 0 0 0-4.5zM9 13.5V18h4a2.25 2.25 0 0 0 0-4.5z"/></svg>"#;
const PASTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.6" stroke-linejoin="round" fill="none"><path d="M7 5H4v16h16V5h-3M9 2h6v5H9zM8 12h8m-8 4h6"/></svg>"#;

pub(crate) struct Assets;
const ICONS: &[(&str, &[u8])] = &[
    ("editor/bold.svg", BOLD),
    ("editor/paste.svg", PASTE),
    ("editor/copy.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linejoin="round"><path d="M5 16H3V3h12v2M8 8h12v13H8z"/></svg>"#),
    ("editor/cut.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.7"><circle cx="6" cy="18" r="3"/><circle cx="18" cy="18" r="3"/><path d="M8 16 19 2M16 16 5 2"/></svg>"#),
    ("editor/brush.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linejoin="round"><path d="M4 3h16v10H4zM4 9h16M8 3v3m3-3v2M10 13v7a2 2 0 0 0 4 0v-7"/></svg>"#),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|&(_, bytes)| Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(if path == "editor" {
            ICONS.iter().map(|&(name, _)| name.into()).collect()
        } else {
            vec![]
        })
    }
}

fn editor_session() -> RibbonSession {
    let mut draft = editor::editor();
    let home = &mut draft.tabs[0];
    home.groups[0].launcher.as_mut().unwrap().visible = true;
    let paste = &mut home.groups[1].items[1];
    paste.size = ControlSize::Medium;
    paste.icon = Some("paste.svg".into());
    let mut clipboard = Group::new("group.clipboard", "Clipboard");
    clipboard.layout = GroupLayout::Columns;
    for (key, label, icon, size) in [
        ("paint", "Format painter", "brush.svg", ControlSize::Large),
        ("cut", "Cut", "cut.svg", ControlSize::Medium),
        ("copy", "Copy", "copy.svg", ControlSize::Medium),
        ("paste", "Paste", "paste.svg", ControlSize::Medium),
    ] {
        let source = format!("edit.{key}");
        if key != "paste" {
            draft
                .commands
                .push(Command::new(source.clone(), label, CommandKind::Action));
        }
        let mut item = Placement::new(format!("clipboard.{key}"), source);
        item.icon = Some(icon.into());
        item.size = size;
        clipboard.items.push(item);
    }
    home.groups.push(clipboard);
    let mut editing = Group::new("group.editing", "Editing");
    editing.layout = GroupLayout::Columns;
    for (key, label) in [
        ("find", "Find"),
        ("replace", "Replace"),
        ("select", "Select all"),
    ] {
        let command = Command::new(format!("edit.{key}"), label, CommandKind::Action);
        let mut item = Placement::new(format!("editing.{key}"), command.id.clone());
        item.size = ControlSize::Medium;
        editing.items.push(item);
        draft.commands.push(command);
    }
    home.groups.push(editing);
    let mut more = Launcher::new("view.launcher", "View options");
    more.visible = true;
    let mut group = Group::new("group.view", "View");
    group.launcher = Some(more);
    draft.tabs[1].groups.push(group);
    // Preserve the fixture's explicit keys. This host uses stable IDs as
    // catalog keys for labels that have no assigned key yet.
    for command in &mut draft.commands {
        command
            .label
            .localization_key
            .get_or_insert_with(|| command.id.to_string());
    }
    for tab in &mut draft.tabs {
        tab.label.localization_key = Some(tab.id.to_string());
        for group in &mut tab.groups {
            group.label.localization_key = Some(group.id.to_string());
            if let Some(launcher) = &mut group.launcher {
                launcher.label.localization_key = Some(launcher.id.to_string());
            }
        }
    }
    RibbonSession::new(draft.build().expect("valid editor fixture"))
}

impl Showcase {
    pub(crate) fn foundation(&self) -> &Foundation {
        self.foundation.as_ref().expect("Foundations page mounted")
    }

    pub(crate) fn foundation_mut(&mut self) -> &mut Foundation {
        self.foundation.as_mut().expect("Foundations page mounted")
    }

    pub(crate) fn ribbon_diagnostics(&self, cx: &App) -> Option<ribbonkit_gpui::RibbonDiagnostics> {
        self.foundation.as_ref()?.ribbon.read(cx).diagnostics()
    }

    pub(crate) fn mount_foundation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(foundation) = &self.foundation {
            foundation.suspend(false, window, cx);
            return;
        }
        let mut demo = Demo::default();
        demo.set_dark(self.dark);
        let language = demo.language;
        let options = RibbonOptions::try_new("foundation", language.ribbon_name())
            .unwrap()
            .fallback_focus(self.navigation[Page::Foundation as usize].clone())
            .diagnostics(
                self.workload.is_some() || std::env::var_os("RIBBONKIT_TRACE_IDLE").is_some(),
            )
            .theme(demo.theme.clone())
            .resources(language.resources());
        let host = cx.weak_entity();
        let ribbon = cx.new(|cx| {
            Ribbon::new(
                editor_session(),
                options,
                window,
                cx,
                move |activation, _, app| {
                    let _ = host.update(app, |this, cx| {
                        let f = this.foundation_mut();
                        f.demo.log.deliver(activation, f.ribbon.read(cx).session());
                        cx.notify();
                    });
                },
            )
        });
        if self.workload.is_some() {
            cx.observe(&ribbon, |this, _, _| {
                if let Some(probe) = &mut this.probe {
                    probe.notifications += 1;
                }
            })
            .detach();
        }
        cx.subscribe(&ribbon, |this, _, _: &SelectionChanged, cx| {
            if let Some(probe) = &mut this.probe {
                probe.selections += 1;
            }
            cx.notify();
        })
        .detach();
        self.foundation = Some(Foundation { demo, ribbon });
    }
}

impl Foundation {
    pub(crate) fn set_dark(&mut self, dark: bool, window: &mut Window, cx: &mut App) {
        self.demo.set_dark(dark);
        self.ribbon
            .update(cx, |r, cx| r.set_theme(self.demo.theme.clone(), window, cx));
    }

    pub(crate) fn suspend(&self, value: bool, window: &mut Window, cx: &mut App) {
        self.ribbon
            .update(cx, |r, cx| r.set_suspended(value, window, cx));
    }

    pub(super) fn session<'a>(&'a self, cx: &'a App) -> &'a RibbonSession {
        self.ribbon.read(cx).session()
    }

    pub(super) fn toggle(&mut self, option: Setting, window: &mut Window, cx: &mut App) {
        self.ribbon
            .update(cx, |r, cx| self.demo.toggle(option, r, window, cx))
    }

    #[cfg(feature = "visual-tests")]
    pub(crate) fn capture_narrow(&mut self, window: &mut Window, cx: &mut App) {
        self.capture(false, false, "light", window, cx);
        self.toggle(Setting::Narrow, window, cx);
        self.toggle(Setting::Check, window, cx);
    }

    #[cfg(feature = "visual-tests")]
    pub(crate) fn capture(
        &mut self,
        dark: bool,
        touch: bool,
        scene: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.set_dark(dark, window, cx);
        let language = match scene {
            "arabic-rtl" => Language::Arabic,
            "hebrew-rtl" => Language::Hebrew,
            "mixed-ltr" => Language::Mixed,
            _ if dark => Language::Indonesian,
            _ => Language::English,
        };
        self.ribbon
            .update(cx, |r, cx| self.demo.set_language(language, r, window, cx));
        for (option, expected) in [
            (Setting::Touch, touch),
            (Setting::Direction, scene.ends_with("-rtl")),
            (Setting::Check, dark),
            (Setting::Disable, dark && !touch),
            (Setting::Accent, dark && !touch),
        ] {
            let selected = self.demo.selected_for(option, self.session(cx));
            if selected != expected {
                self.toggle(option, window, cx);
            }
        }
        if touch && !dark {
            let ribbon = &self.ribbon;
            assert!(ribbon.update(cx, |r, cx| r.focus_entry(window, cx)));
            window.focus_next(cx);
        } else {
            window.blur(cx);
        }
    }
}
