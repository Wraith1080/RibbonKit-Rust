//! Mount the editor ribbon on first use and retain its session across page changes.
#[cfg(feature = "visual-tests")]
use super::Language;
use super::{Demo, Foundation, Setting};
use crate::{Page, Showcase, editor};
use gpui::{App, AssetSource, Context, SharedString, Window, prelude::*};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, GroupReduction, Launcher, Placement,
    ReducedSizes, RibbonDefinition, RibbonSession, Tab,
};
use ribbonkit_gpui::{Ribbon, RibbonOptions, SelectionChanged};
use std::borrow::Cow;

const BOLD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill-rule="evenodd" d="M5 3h8a5 5 0 0 1 3 9 5 5 0 0 1-2 9H5zM9 6v4.5h3.5a2.25 2.25 0 0 0 0-4.5zM9 13.5V18h4a2.25 2.25 0 0 0 0-4.5z"/></svg>"#;
const PASTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.6" stroke-linejoin="round" fill="none"><path d="M7 5H4v16h16V5h-3M9 2h6v5H9zM8 12h8m-8 4h6"/></svg>"#;

pub(crate) struct Assets;
const ICONS: &[(&str, &[u8])] = &[
    ("editor/bold.svg", BOLD),
    ("editor/paste.svg", PASTE),
    ("editor/grid.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linejoin="round"><path d="M3 3h18v18H3zM9 3v18m6-18v18M3 9h18M3 15h18"/></svg>"#),
    ("editor/guides.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6"><path d="M5 5h14v14H5z"/><path stroke-dasharray="3 2" d="M12 1v22M1 12h22"/></svg>"#),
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

fn controls_tab(commands: &mut Vec<Command>) -> Tab {
    use ribbonkit_core::{Control, Label, Menu, MenuEntry, MenuRow};
    let dropdown = |id: &str, title: &str, mut menu: Menu| {
        let mut label = Label::new(title);
        label.localization_key = Some(id.into());
        let mut heading = Label::new(if id == "select" {
            "Selection tools"
        } else {
            "Document sections"
        });
        heading.localization_key = Some(format!("{id}.heading"));
        menu.heading = Some(heading);
        let mut item = Placement::with_control(id, Control::DropDown { label, menu });
        item.size = ControlSize::Medium;
        item
    };
    let mut group = Group::new("group.selection", "Selection");
    group.reduction = GroupReduction::Collapse;
    for (id, label) in [
        ("edit.objects", "Select objects"),
        ("edit.similar", "Select similar text"),
    ] {
        commands.push(Command::new(id, label, CommandKind::Action));
    }
    group.items.push(dropdown(
        "select",
        "Select",
        Menu::new([
            MenuRow::command("select.all", "edit.select").into(),
            MenuRow::command("select.objects", "edit.objects").into(),
            MenuRow::command("select.hidden", "edit.find").into(),
            MenuEntry::Separator,
            MenuRow::command("select.similar", "edit.similar").into(),
        ]),
    ));
    let sections = Menu::new((1..=40).map(|n| {
        let id = format!("section.{n}");
        commands.push(Command::new(
            id.clone(),
            format!("Section {n}"),
            CommandKind::Action,
        ));
        MenuRow::command(format!("select.{n}"), id).into()
    }));
    group
        .items
        .push(dropdown("sections", "Select section", sections));
    let mut tab = Tab::new("tab.controls", "Controls");
    tab.groups.push(group);
    tab.groups.push(split_group(commands));
    tab
}

fn paste_menu() -> ribbonkit_core::Menu {
    use ribbonkit_core::{Label, LogicalLength, Menu, MenuAction, MenuEntry, MenuRow, MenuSlot};
    let label = |key: &str, text: &str| {
        let mut label = Label::new(text);
        label.localization_key = Some(key.into());
        label
    };
    let branch = |id: &str, text: &str, menu: Menu| {
        MenuRow::new(
            id,
            MenuAction::Branch {
                label: label(id, text),
                menu,
            },
        )
    };
    let slot = |key: &str| MenuSlot {
        key: key.into(),
        width: LogicalLength::new(48.).unwrap(),
        height: LogicalLength::new(18.).unwrap(),
    };
    let mut rich = MenuRow::command("paste.source", "edit.paste_source");
    rich.large_icon = Some("brush.svg".into());
    rich.help = Some(label(
        "paste.source.help",
        "Keep the original fonts, colors and paragraph spacing.",
    ));
    let mut palette = MenuRow::command("paste.palette", "edit.paste_theme");
    palette.slot = Some(slot("document.colors"));
    palette.help = Some(label(
        "paste.palette.help",
        "Use the blue, teal and gold colors from this document.",
    ));
    let mut plain = MenuRow::command("paste.plain", "edit.paste_text");
    // No registered face. The accessible text action is still usable.
    plain.slot = Some(slot("optional.preview"));
    let format = Menu::new([
        MenuEntry::Section {
            id: "source".into(),
            label: label("paste.original", "From the source"),
        },
        rich.into(),
        MenuEntry::Section {
            id: "destination".into(),
            label: label("paste.match", "Match destination"),
        },
        palette.into(),
        plain.into(),
    ]);
    let special = Menu::new([
        branch("paste.format", "Format", format).into(),
        MenuRow::command("paste.link", "edit.paste_link").into(),
        MenuRow::command("paste.text", "edit.paste_text").into(),
    ]);
    let mut menu = Menu::new([
        branch("paste.special", "Special", special).into(),
        branch(
            "paste.picture",
            "As picture",
            Menu::new([
                MenuRow::command("paste.png", "edit.paste_png").into(),
                MenuRow::command("paste.svg", "edit.paste_svg").into(),
            ]),
        )
        .into(),
        MenuEntry::Separator,
        MenuRow::command("split.paste.options", "edit.paste_text").into(),
    ]);
    menu.heading = Some(label("paste.heading", "Paste options"));
    menu
}

fn split_group(commands: &mut Vec<Command>) -> Group {
    use ribbonkit_core::{Menu, MenuRow, SplitLayout};
    let mut group = Group::new("group.splits", "Split buttons");
    group.layout = GroupLayout::Columns;
    group.reduction = GroupReduction::ResizeThenCollapse;
    group.collapsed_icon = Some("grid.svg".into());
    for (id, label, kind) in [
        ("view.guides", "Show guides", CommandKind::Toggle),
        ("view.grid", "Gridlines", CommandKind::Toggle),
        (
            "edit.paste_source",
            "Keep source formatting and preserve paragraph styles",
            CommandKind::Action,
        ),
        (
            "edit.paste_theme",
            "Use document colors",
            CommandKind::Action,
        ),
        ("edit.paste_link", "Paste link", CommandKind::Action),
        ("edit.paste_png", "Bitmap image", CommandKind::Action),
        ("edit.paste_svg", "Vector image", CommandKind::Action),
        ("edit.paste_text", "Paste text only", CommandKind::Action),
        ("view.guide_options", "Guide settings", CommandKind::Action),
        ("view.grid_options", "Grid settings", CommandKind::Action),
    ] {
        commands.push(Command::new(id, label, kind));
    }
    for (id, primary, secondary, icon, layout) in [
        (
            "split.paste",
            "edit.paste",
            "edit.paste_text",
            "paste.svg",
            SplitLayout::Vertical,
        ),
        (
            "split.grid",
            "view.grid",
            "view.grid_options",
            "grid.svg",
            SplitLayout::Vertical,
        ),
        (
            "split.guides",
            "view.guides",
            "view.guide_options",
            "guides.svg",
            SplitLayout::Horizontal,
        ),
    ] {
        let menu = if id == "split.paste" {
            paste_menu()
        } else {
            Menu::new([MenuRow::command(format!("{id}.options"), secondary).into()])
        };
        let mut item = Placement::split_with_layout(id, primary, menu, layout);
        item.icon = Some(icon.into());
        if layout == SplitLayout::Vertical {
            item.reduced_sizes = ReducedSizes::Two(ControlSize::Medium, ControlSize::Small);
        } else {
            // Keep the label available at the smallest inline tier. The final
            // collapsed opener must still save space after the icons shrink.
            item.size = ControlSize::Medium;
        }
        group.items.push(item);
    }
    let mut shared = Placement::new("guides.shared", "view.guides");
    shared.icon = Some("guides.svg".into());
    shared.size = ControlSize::Medium;
    group.items.push(shared);
    group
        .items
        .push(Placement::check_box("guides.check", "view.guides"));
    group
}

fn options_group(fields: &mut Vec<ribbonkit_core::Field>) -> Group {
    use ribbonkit_core::{CheckState, ChoiceCatalog, ChoiceItem, Field, FieldKind, FieldValue};
    let mut mixed = Field::new(
        "mixed",
        "Mixed selection",
        FieldKind::ThreeState,
        FieldValue::ThreeState(CheckState::Mixed),
    );
    mixed.label.localization_key = Some("mixed".into());
    let lines = ChoiceCatalog::new(
        [
            ("single", "Single"),
            ("medium", "1.5 lines"),
            ("double", "Double"),
        ]
        .map(|(id, label)| {
            let mut choice = ChoiceItem::new(id, label);
            choice.label.localization_key = Some(format!("spacing.{id}"));
            choice
        }),
    );
    let mut spacing = Field::new(
        "spacing",
        "Line spacing",
        FieldKind::Choice(lines),
        FieldValue::Selected("single".into()),
    );
    spacing.label.localization_key = Some("spacing".into());
    fields.extend([mixed, spacing]);
    let mut group = Group::new("group.options", "Options");
    group.reduction = GroupReduction::ResizeThenCollapse;
    group.reduction_priority = Some(10);
    let mut radios = Placement::radio_set("lines", "spacing");
    radios.separator_before = true;
    group.items = vec![Placement::three_state("mixed", "mixed"), radios];
    group
}

pub(super) fn editor_definition(
    adaptive: bool,
    inline_only: bool,
    controls: bool,
) -> RibbonDefinition {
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
    if adaptive {
        let [font, favorites, clipboard, editing] = home.groups.as_mut_slice() else {
            unreachable!("editor groups")
        };
        font.reduction = GroupReduction::Collapse;
        font.collapsed_icon = Some("bold.svg".into());
        favorites.layout = GroupLayout::Columns;
        favorites.reduction = GroupReduction::Resize;
        clipboard.reduction = GroupReduction::ResizeThenCollapse;
        if inline_only {
            // Reproduce the M3-C to M3-E inline and scroll fixtures.
            font.reduction = GroupReduction::Fixed;
            clipboard.reduction = GroupReduction::Resize;
        } else {
            let mut launcher = Launcher::new("clipboard.launcher", "Clipboard options");
            launcher.visible = true;
            clipboard.launcher = Some(launcher);
        }
        clipboard.reduction_priority = Some(10);
        clipboard.collapsed_icon = Some("paste.svg".into());
        for item in favorites.items.iter_mut().chain(&mut clipboard.items) {
            item.size = ControlSize::Large;
            item.reduced_sizes = ReducedSizes::Two(ControlSize::Medium, ControlSize::Small);
        }
        // A mixed stack at the first Favorites step. Bold stays Small on the next.
        favorites.items[0].reduced_sizes = ReducedSizes::One(ControlSize::Small);
        // Keep a wide fixed group. The unresolved Small icon falls back to text.
        let mut extra = Placement::new("editing.advanced", "edit.advanced");
        extra.size = ControlSize::Small;
        extra.icon = Some("absent.svg".into());
        editing.items.push(extra);
        draft.commands.push(Command::new(
            "edit.advanced",
            "Advanced find",
            CommandKind::Action,
        ));
    }
    let mut more = Launcher::new("view.launcher", "View options");
    more.visible = true;
    let mut group = Group::new("group.view", "View");
    group.launcher = Some(more);
    draft.tabs[1].groups.push(group);
    if adaptive {
        // Reuse the editor's actual commands on the extra tabs.
        for (key, label, source) in [
            ("insert", "Insert", 2),
            ("layout", "Page layout", 1),
            ("references", "References", 3),
            ("review", "Review", 3),
            ("tools", "Document tools", 2),
            ("format", "Formatting", 0),
            ("help", "Help", 3),
        ] {
            let mut tab = Tab::new(format!("tab.{key}"), label);
            let original = &draft.tabs[0].groups[source];
            let mut group = Group::new(format!("group.{key}"), &original.label.fallback);
            group.layout = original.layout;
            group.items = original.items.clone();
            for item in &mut group.items {
                item.id = format!("{key}.{}", item.id).into();
            }
            group.label.localization_key = Some(original.id.to_string());
            tab.groups.push(group);
            draft.tabs.push(tab);
        }
    }
    if controls {
        let mut tab = controls_tab(&mut draft.commands);
        tab.groups.push(options_group(&mut draft.fields));
        draft.tabs.insert(1, tab);
    }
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
            group
                .label
                .localization_key
                .get_or_insert_with(|| group.id.to_string());
            if let Some(launcher) = &mut group.launcher {
                launcher.label.localization_key = Some(launcher.id.to_string());
            }
        }
    }
    draft.build().expect("valid editor fixture")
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
                RibbonSession::new(editor_definition(false, false, false)),
                options,
                window,
                cx,
                move |activation, _, app| {
                    let _ = host.update(app, |this, cx| {
                        let f = this.foundation_mut();
                        f.demo.report = None;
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
            this.foundation_mut().demo.report = None;
            if let Some(probe) = &mut this.probe {
                probe.selections += 1;
            }
            cx.notify();
        })
        .detach();
        self.foundation = Some(Foundation { demo, ribbon });
        if self.workload == Some(crate::Workload::RibbonScroll) {
            let f = self.foundation_mut();
            f.toggle(Setting::Adaptive, window, cx);
            f.toggle(Setting::InlineOnly, window, cx);
            f.toggle(Setting::Narrow, window, cx);
        } else if self.workload.is_some_and(crate::Workload::adaptive) {
            self.foundation_mut().toggle(Setting::Adaptive, window, cx);
        }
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
        // Every static reference is a settled frame, independent of GPU speed.
        self.ribbon
            .update(cx, |r, cx| r.set_reduce_motion(true, cx));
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
        let controls = scene.contains("-menu-")
            || scene.contains("-split-")
            || scene.contains("-branch-")
            || scene.contains("-option-");
        for (option, expected) in [
            (
                Setting::Adaptive,
                scene.contains("-inline-")
                    || scene.contains("-scroll-")
                    || scene.contains("-collapsed-")
                    || scene.contains("-minimized-")
                    || scene.contains("-temporary-")
                    || controls
                    || scene.contains("-flyout-"),
            ),
            (
                Setting::InlineOnly,
                scene.contains("-inline-") || scene.contains("-scroll-"),
            ),
            (Setting::Controls, controls),
            (Setting::Narrow, scene.contains("-scroll-")),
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
        if self.demo.adaptive {
            use super::demo::PreviewWidth;
            self.demo.width = match scene {
                "light-inline-full" => PreviewWidth::Full,
                _ if controls => PreviewWidth::Auto,
                "light-inline-step" => PreviewWidth::Step,
                _ if self.demo.narrow || scene.ends_with("-motion") => PreviewWidth::Auto,
                _ => PreviewWidth::Minimum,
            };
        }
        if touch && !dark {
            let ribbon = &self.ribbon;
            assert!(ribbon.update(cx, |r, cx| r.focus_entry(window, cx)));
            window.focus_next(cx);
        } else {
            window.blur(cx);
        }
        self.ribbon.update(cx, |r, cx| {
            r.close_menu(window, cx);
            r.close_temporary_body(window, cx);
            r.set_minimized(
                scene.contains("-minimized-") || scene.contains("-temporary-"),
                window,
                cx,
            );
        });
    }
}
