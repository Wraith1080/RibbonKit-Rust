//! Upcoming Controls bindings, shared by external core and GPUI consumers.
//! Intentionally separate from the visible showcase until each face can render.
use ribbonkit_core::{
    CheckState, ChoiceCatalog, ChoiceCategory, ChoiceItem, Control, Field, FieldKind, FieldValue,
    Group, Label, Placement, RibbonDraft, Tab,
};

pub fn controls() -> RibbonDraft {
    let spacing = ChoiceCatalog::new([
        ChoiceItem::new("single", "Single"),
        ChoiceItem::new("medium", "1.5 lines"),
        ChoiceItem::new("double", "Double"),
    ]);
    let mut heading = ChoiceItem::new("heading", "Title");
    heading.label.localization_key = Some("styles.heading".into());
    heading.category = Some("headings".into());
    heading.secondary = Some(Label::new("Main title"));
    heading.visual_key = Some("preview.title".into());
    heading.icon = Some("style.title".into());
    let styles = ChoiceCatalog {
        categories: vec![ChoiceCategory {
            id: "headings".into(),
            label: Label::new("Headings"),
        }],
        allow_empty: true,
        ..ChoiceCatalog::new([heading, ChoiceItem::new("cover", "Title")])
    };
    let fonts = ChoiceCatalog {
        allow_custom_text: true,
        ..ChoiceCatalog::new([ChoiceItem::new("medium", "Medium")])
    };
    let fields = vec![
        Field::new(
            "size",
            "Size",
            FieldKind::Text,
            FieldValue::Text("10".into()),
        ),
        Field::new(
            "mixed",
            "Mixed selection",
            FieldKind::ThreeState,
            FieldValue::ThreeState(CheckState::Mixed),
        ),
        Field::new(
            "spacing",
            "Spacing",
            FieldKind::Choice(spacing),
            FieldValue::Selected("single".into()),
        ),
        Field::new(
            "style",
            "Styles",
            FieldKind::Choice(styles),
            FieldValue::Empty,
        ),
        Field::new(
            "font",
            "Font",
            FieldKind::Choice(fonts),
            FieldValue::CustomText("Noto Sans".into()),
        ),
    ];
    let mut group = Group::new("format", "Format");
    group.items = vec![
        Placement::with_control(
            "size.main",
            Control::TextBox {
                field: "size".into(),
                read_only: false,
            },
        ),
        Placement::with_control(
            "size.copy",
            Control::TextBox {
                field: "size".into(),
                read_only: true,
            },
        ),
        Placement::with_control("check", Control::ThreeState("mixed".into())),
        Placement::with_control("lines", Control::RadioSet("spacing".into())),
        Placement::with_control("styles", Control::Gallery("style".into())),
        Placement::with_control(
            "styles.list",
            Control::ComboBox {
                field: "style".into(),
                editable: false,
            },
        ),
        Placement::with_control(
            "fonts",
            Control::ComboBox {
                field: "font".into(),
                editable: true,
            },
        ),
    ];
    let mut tab = Tab::new("controls", "Controls");
    tab.groups.push(group);
    RibbonDraft {
        fields,
        tabs: vec![tab, Tab::new("other", "Other")],
        ..Default::default()
    }
}
