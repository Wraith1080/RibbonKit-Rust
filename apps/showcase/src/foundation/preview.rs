//! Temporary M2 consumer. Only the host owns assets, settings and command effects.
use super::{BOLD, Foundation, Language, PASTE, Setting};
use crate::{Page, Showcase, editor};
use gpui::{App, AssetSource, Context, SharedString, Window, prelude::*};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, Launcher, Placement, RibbonSession,
    Target, Update,
};
use ribbonkit_gpui::{Ribbon, RibbonOptions, SelectionChanged};
use ribbonkit_themes::Direction;
use std::borrow::Cow;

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

fn preview_session() -> RibbonSession {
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
    RibbonSession::new(draft.build().expect("valid preview fixture"))
}

impl Showcase {
    pub(crate) fn mount_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let language = self.foundation.language;
        let options = RibbonOptions::try_new("foundation", language.ribbon_name())
            .unwrap()
            .fallback_focus(self.navigation[Page::Foundation as usize].clone())
            .diagnostics(std::env::var_os("RIBBONKIT_TRACE_IDLE").is_some())
            .resources(language.resources());
        let host = cx.weak_entity();
        let ribbon = cx.new(|cx| {
            Ribbon::new(
                preview_session(),
                options,
                window,
                cx,
                move |activation, _, app| {
                    let _ = host.update(app, |this, cx| {
                        let f = &mut this.foundation;
                        if let Some(ribbon) = &f.mounted {
                            f.demo.log.deliver(activation, ribbon.read(cx).session());
                            cx.notify();
                        }
                    });
                },
            )
        });
        cx.subscribe(&ribbon, |_, _, _: &SelectionChanged, cx| cx.notify())
            .detach();
        self.foundation.mounted = Some(ribbon);
        self.foundation
            .suspend(self.page != Page::Foundation, window, cx);
    }
}

impl Foundation {
    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut App) {
        self.language = language;
        self.mounted.as_ref().unwrap().update(cx, |r, cx| {
            r.set_name(language.ribbon_name(), cx).unwrap();
            r.set_resources(language.resources(), window, cx);
        });
    }

    pub(crate) fn diagnostics(&self, cx: &App) -> Option<ribbonkit_gpui::RibbonDiagnostics> {
        self.mounted.as_ref()?.read(cx).diagnostics()
    }
    pub(crate) fn suspend(&self, value: bool, window: &mut Window, cx: &mut App) {
        if let Some(ribbon) = &self.mounted {
            ribbon.update(cx, |r, cx| r.set_suspended(value, window, cx));
        }
    }

    pub(super) fn session<'a>(&'a self, cx: &'a App) -> &'a RibbonSession {
        self.mounted
            .as_ref()
            .map_or(&self.demo.session, |r| r.read(cx).session())
    }

    pub(super) fn toggle(&mut self, option: Setting, window: &mut Window, cx: &mut App) -> bool {
        let Some(ribbon) = &self.mounted else {
            return self.demo.toggle(option);
        };
        if matches!(option, Setting::Language) {
            self.set_language(self.language.next(), window, cx);
            return true;
        }
        ribbon.update(cx, |r, cx| {
            let bold = Target::Command("format.bold".into());
            let update = match option {
                Setting::LockHome | Setting::LockClipboard => {
                    let target = if matches!(option, Setting::LockHome) {
                        Target::Tab("tab.home".into())
                    } else {
                        Target::Group("group.clipboard".into())
                    };
                    let enabled = r.session().state(&target).unwrap().enabled;
                    Update::Enabled(target, !enabled)
                }
                Setting::Disable => {
                    Update::Enabled(bold.clone(), !r.session().state(&bold).unwrap().enabled)
                }
                Setting::Check => Update::Checked(
                    "format.bold".into(),
                    r.session().state(&bold).unwrap().checked != Some(true),
                ),
                Setting::TabVisibility => {
                    let show = self.demo.hidden.is_some();
                    let id = self
                        .demo
                        .hidden
                        .take()
                        .or_else(|| r.session().selected_tab().cloned())
                        .unwrap();
                    if !show {
                        self.demo.hidden = Some(id.clone());
                    }
                    Update::Visible(Target::Tab(id), show)
                }
                _ => {
                    self.demo.toggle(option);
                    match option {
                        Setting::Direction => r.set_direction(
                            if self.demo.rtl {
                                Direction::Rtl
                            } else {
                                Direction::Ltr
                            },
                            cx,
                        ),
                        _ => r.set_theme(self.demo.theme.clone(), window, cx),
                    }
                    return true;
                }
            };
            r.apply([update], window, cx).unwrap()
        })
    }

    #[cfg(feature = "visual-tests")]
    pub(crate) fn capture_narrow(&mut self, window: &mut Window, cx: &mut App) {
        self.capture_preview(false, false, "light", window, cx);
        self.toggle(Setting::Narrow, window, cx);
        self.toggle(Setting::Check, window, cx);
    }

    #[cfg(feature = "visual-tests")]
    pub(crate) fn capture_preview(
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
        self.set_language(language, window, cx);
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
            let ribbon = self.mounted.as_ref().unwrap();
            assert!(ribbon.update(cx, |r, cx| r.focus_entry(window, cx)));
            window.focus_next(cx);
        } else {
            window.blur(cx);
        }
    }
}
