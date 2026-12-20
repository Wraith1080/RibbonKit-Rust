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
    let anchor = anchor.intersect(&Bounds::new(Default::default(), client));
    if anchor.size.width <= px(0.) || anchor.size.height <= px(0.) {
        return None;
    }
    let margin = m.shadow_margin;
    let (left, right) = if rtl {
        (margin.end, margin.start)
    } else {
        (margin.start, margin.end)
    };
    let left = px(left);
    let right = client.width - px(right);
    let top = px(margin.top);
    let bottom = client.height - px(margin.bottom);
    let natural = natural_size(full, m);
    let width = natural.width.min(right - left);
    let above = anchor.top() - top;
    let below = bottom - anchor.bottom();
    let flip = below < natural.height && above > below;
    let height = natural.height.min(above.max(below));
    if width <= natural.width - px(full.width) || height <= natural.height - px(full.height) {
        return None;
    }
    let x = if rtl {
        anchor.right() - width
    } else {
        anchor.left()
    };
    let y = if flip {
        anchor.top() - height
    } else {
        anchor.bottom()
    };
    let origin = point(x.max(left).min(right - width), y);
    Some((anchor, Bounds::new(origin, size(width, height))))
}
