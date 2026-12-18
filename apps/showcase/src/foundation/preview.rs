//! Temporary M2 consumer. Only the host owns assets, settings and command effects.
use super::{BOLD, Foundation, PASTE, Setting};
use crate::{Page, Showcase, editor};
use gpui::{App, AssetSource, Context, SharedString, Window, prelude::*};
use ribbonkit_core::{ControlSize, Group, Launcher, RibbonSession, Target, Update};
use ribbonkit_gpui::{Ribbon, RibbonOptions, RibbonResources, SelectionChanged};
use ribbonkit_themes::Direction;
use std::borrow::Cow;

pub(crate) struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "editor/bold.svg" => Some(Cow::Borrowed(BOLD)),
            "editor/paste.svg" => Some(Cow::Borrowed(PASTE)),
            _ => None,
        })
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(if path == "editor" {
            vec!["editor/bold.svg".into(), "editor/paste.svg".into()]
        } else {
            vec![]
        })
    }
}

fn resources(indonesian: bool) -> RibbonResources {
    let assets = RibbonResources::new(if indonesian { "id-ID" } else { "en-US" })
        .icon("bold.svg", "editor/bold.svg")
        .icon("compact-bold.svg", "editor/bold.svg")
        .icon("paste.svg", "editor/paste.svg");
    if indonesian {
        assets.text("commands.bold", "Tebal")
    } else {
        assets
    }
}

fn preview_session() -> RibbonSession {
    let mut draft = editor::editor();
    let home = &mut draft.tabs[0];
    home.groups[0].launcher.as_mut().unwrap().visible = true;
    let paste = &mut home.groups[1].items[1];
    paste.size = ControlSize::Medium;
    paste.icon = Some("paste.svg".into());
    let mut more = Launcher::new("view.launcher", "View options");
    more.visible = true;
    let mut group = Group::new("group.view", "View");
    group.launcher = Some(more);
    draft.tabs[1].groups.push(group);
    RibbonSession::new(draft.build().expect("valid preview fixture"))
}

impl Showcase {
    pub(crate) fn mount_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = RibbonOptions::try_new("foundation", "Document commands")
            .unwrap()
            .fallback_focus(self.navigation[Page::Foundation as usize].clone())
            .resources(resources(false));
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
        ribbon.update(cx, |r, cx| {
            let bold = Target::Command("format.bold".into());
            let update = match option {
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
                        Setting::Language => {
                            r.set_resources(resources(self.demo.indonesian), window, cx)
                        }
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
    pub(crate) fn capture_preview(&mut self, dark: bool, window: &mut Window, cx: &mut App) {
        self.set_dark(dark, window, cx);
        for option in [
            Setting::Touch,
            Setting::Language,
            Setting::Direction,
            Setting::Check,
        ] {
            let selected = self.demo.selected_for(option, self.session(cx));
            if selected != dark {
                self.toggle(option, window, cx);
            }
        }
    }
}
