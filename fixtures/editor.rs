//! Shared M1 authoring fixture for the portable tests and the showcase.
use ribbonkit_core::{
    Command, CommandKind, ControlSize, Group, Launcher, Placement, RibbonDraft, Tab,
};

pub fn editor() -> RibbonDraft {
    let mut bold = Command::new("format.bold", "Bold", CommandKind::Toggle);
    bold.label.localization_key = Some("commands.bold".into());
    let paste = Command::new("edit.paste", "Paste", CommandKind::Action);
    let options = Command::new("font.options", "Font options", CommandKind::Action);

    let mut primary = Placement::new("bold.primary", bold.id.clone());
    primary.icon = Some("bold.svg".into());
    let mut favorite = Placement::new("bold.favorite", bold.id.clone());
    favorite.size = ControlSize::Small;
    favorite.icon = Some("compact-bold.svg".into());

    let mut launcher = Launcher::new("font.launcher", "More font options");
    launcher.command = Some(options.id.clone());
    let mut font = Group::new("group.font", "Font");
    font.items.push(primary);
    font.launcher = Some(launcher);
    let mut favorites = Group::new("group.favorites", "Favorites");
    favorites.items = vec![favorite, Placement::new("paste.favorite", paste.id.clone())];

    let mut home = Tab::new("tab.home", "Home");
    home.groups = vec![font, favorites];
    RibbonDraft {
        fields: Vec::new(),
        commands: vec![bold, paste, options],
        tabs: vec![home, Tab::new("tab.view", "View")],
    }
}
