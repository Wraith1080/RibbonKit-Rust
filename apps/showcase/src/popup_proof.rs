//! Opt-in M4-A fixture. The two clipped hosts share a definition, never a session.
use crate::{Palette, Showcase, eyebrow, primary};
use gpui::{Context, Entity, FocusHandle, FontWeight, Role, Stateful, Window, div, prelude::*, px};
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, GroupLayout, GroupReduction, Placement, RibbonDraft,
    RibbonSession, Tab,
};
use ribbonkit_gpui::{Ribbon, RibbonOptions, RibbonResources};
use std::sync::Arc;

pub(super) struct ProofScene {
    pub ribbons: [Entity<Ribbon>; 2],
    outside: FocusHandle,
    activations: usize,
    clicks: usize,
    last: String,
}

impl ProofScene {
    pub fn new(w: &mut Window, cx: &mut Context<Showcase>) -> Self {
        let mut group = Group::new("tools", "Layout");
        group.reduction = GroupReduction::Collapse;
        group.layout = GroupLayout::Columns;
        let mut tab = Tab::new("home", "Home");
        let mut commands = Vec::new();
        for (id, name, kind) in [
            ("guides", "Show guides", CommandKind::Toggle),
            ("apply", "Apply layout", CommandKind::Action),
            ("grid", "Show grid", CommandKind::Toggle),
            ("align", "Align to selection", CommandKind::Action),
            ("snap", "Snap to objects", CommandKind::Toggle),
            ("reset", "Reset alignment", CommandKind::Action),
        ] {
            commands.push(Command::new(id, name, kind));
            let mut item = Placement::new(id, id);
            item.size = ControlSize::Medium;
            if matches!(id, "guides" | "apply") {
                item.icon = Some("copy".into());
            }
            group.items.push(item);
        }
        tab.groups.push(group);
        let definition = Arc::new(
            RibbonDraft {
                fields: Vec::new(),
                tabs: vec![tab],
                commands,
            }
            .build()
            .unwrap(),
        );
        let outside = cx.focus_handle();
        if std::env::var_os("RIBBONKIT_TRACE_IDLE").is_some() {
            // The Windows test can read actual GPUI focus even when the OS
            // refuses foreground activation. Sampling never requests a draw.
            cx.spawn_in(w, async move |host, cx| {
                let start = std::time::Instant::now();
                let mut previous = None;
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(80))
                        .await;
                    let Ok(snapshot) = host.update_in(cx, |host, w, cx| {
                        let scene = host.proof.as_ref().unwrap();
                        let [left, right] = scene.ribbons.each_ref().map(|r| r.read(cx));
                        let focus = left
                            .popup_proof_focus(w)
                            .or_else(|| right.popup_proof_focus(w))
                            .unwrap_or(if scene.outside.is_focused(w) {
                                "outside"
                            } else {
                                "none"
                            });
                        let stats = [left, right].map(|r| r.diagnostics().unwrap());
                        (
                            focus,
                            stats.map(|s| s.renders),
                            stats.map(|s| s.motion_requests),
                        )
                    }) else {
                        break;
                    };
                    if previous != Some(snapshot) {
                        println!(
                            "proof_ms={} focus={} renders={:?} motion={:?}",
                            start.elapsed().as_millis(),
                            snapshot.0,
                            snapshot.1,
                            snapshot.2
                        );
                        previous = Some(snapshot);
                    }
                }
            })
            .detach();
        }
        let ribbons = [("left", "guides"), ("right", "apply")].map(|(instance, target)| {
            let host = cx.weak_entity();
            let options = RibbonOptions::try_new(instance, format!("Layout {instance}"))
                .unwrap()
                .resources(RibbonResources::new("en-US").icon("copy", "editor/copy.svg"))
                .fallback_focus(outside.clone())
                .reduce_motion(true)
                .minimizable(true)
                .diagnostics(true);
            cx.new(|cx| {
                let mut ribbon = Ribbon::new(
                    RibbonSession::new(definition.clone()),
                    options,
                    w,
                    cx,
                    move |event, _, a| {
                        let _ = host.update(a, |host, cx| {
                            let scene = host.proof.as_mut().unwrap();
                            scene.activations += 1;
                            scene.last = format!("{instance} / {}", event.placement.as_str());
                            println!("proof_activation={} {}", scene.activations, scene.last);
                            cx.notify();
                        });
                    },
                );
                ribbon.enable_popup_proof(target.into());
                ribbon.set_minimized(true, w, cx);
                ribbon
            })
        });
        Self {
            ribbons,
            outside,
            activations: 0,
            clicks: 0,
            last: "None".into(),
        }
    }

    pub fn view(&self, host: &Showcase, cx: &Context<Showcase>) -> Stateful<gpui::Div> {
        let p = Palette::new(false);
        let status = format!(
            "Commands {}   ·   Outside {}   ·   Last {}",
            self.activations, self.clicks, self.last
        );
        div().id("proof").role(Role::Application).aria_label("Popup ownership")
            .track_focus(&host.root).size_full()
            .when_some(host.preview, |d, s| d.w(s.width).h(s.height))
            .bg(p.base).text_color(p.text).font_family("Segoe UI").text_size(px(14.))
            .flex().flex_col().p(px(32.)).gap(px(12.))
            .child(eyebrow("RIBBONKIT    /    M4-A",p))
            .child(div().text_size(px(25.)).font_weight(FontWeight::SEMIBOLD).child("Popup ownership"))
            .child(div().text_color(p.muted).child("Open Home → Layout. Use the split arrow or press F4 on its primary. Escape returns one level."))
            .child(div().flex().gap(px(24.)).children(self.ribbons.iter().zip(["Toggle primary","Action primary"]).map(|(ribbon,label)| {
                div().flex().flex_col().w(px(200.)).gap(px(6.)).child(eyebrow(label,p))
                    .child(div().overflow_hidden().rounded(px(6.)).bg(p.panel).border_1().border_color(p.line).child(ribbon.clone()))
            })))
            .child(div().flex_1())
            .child(div().border_t_1().border_color(p.line).pt(px(14.)).flex().items_center().gap(px(18.))
                .child(primary("Outside",p).accessibility_id("proof.outside").track_focus(&self.outside)
                    .child("Outside").on_click(cx.listener(|host,_,w,cx| {
                        let scene = host.proof.as_mut().unwrap();
                        w.focus(&scene.outside,cx);
                        scene.clicks += 1;
                        println!("proof_outside={}",scene.clicks);
                        cx.notify();
                    })))
                .child(div().id("result").accessibility_id("proof.result").role(Role::Status)
                    .aria_label(status.clone()).child(status)))
    }
}
