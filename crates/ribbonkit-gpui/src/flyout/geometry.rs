use gpui::{Bounds, Pixels, Size, point, px, size};
use ribbonkit_themes::{FlyoutMetrics, Rect};

pub(crate) fn natural_size(full: Rect, m: FlyoutMetrics) -> Size<Pixels> {
    size(
        px(full.width) + px(m.padding.start + m.padding.end + 2. * m.border),
        px(full.height) + px(m.padding.top + m.padding.bottom + 2. * m.border),
    )
}

/// Work in window coordinates. The shadow is outside the interactive panel.
pub(super) fn place(
    anchor: Bounds<Pixels>,
    full: Rect,
    client: Size<Pixels>,
    m: FlyoutMetrics,
    rtl: bool,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    use ribbonkit_themes::{
        Direction,
        layout::{PopupAnchor, PopupKind},
    };
    let limits = PopupAnchor {
        anchor: Rect::new(
            anchor.left().into(),
            anchor.top().into(),
            anchor.size.width.into(),
            anchor.size.height.into(),
        ),
        client: Rect::new(0., 0., client.width.into(), client.height.into()),
        direction: if rtl { Direction::Rtl } else { Direction::Ltr },
        kind: PopupKind::Below,
    };
    let natural = natural_size(full, m);
    let placed = limits.place(
        ribbonkit_themes::Size::new(natural.width.into(), natural.height.into()),
        m.shadow_margin,
    )?;
    let bounds = |r: Rect| {
        Bounds::new(
            point(px(r.start), px(r.top)),
            size(px(r.width), px(r.height)),
        )
    };
    let card = bounds(placed.card);
    if card.size.width <= natural.width - px(full.width)
        || card.size.height <= natural.height - px(full.height)
    {
        return None;
    }
    Some((bounds(placed.anchor), card))
}
