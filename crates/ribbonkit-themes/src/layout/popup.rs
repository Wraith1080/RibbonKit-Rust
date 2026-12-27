use crate::{Direction, Insets, Rect, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Below,
    Submenu,
    Gallery,
}

/// Physical window coordinates in logical pixels. The host clips the anchor
/// to its ancestors first. The client may have a nonzero origin.
#[derive(Clone, Copy, Debug)]
pub struct PopupAnchor {
    pub anchor: Rect,
    pub client: Rect,
    pub direction: Direction,
    pub kind: PopupKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPlacement {
    pub anchor: Rect,
    /// Painted card, excluding shadow.
    pub card: Rect,
}

impl PopupAnchor {
    pub fn place(self, natural: Size, mut shadow: Insets) -> Option<PopupPlacement> {
        let rtl = self.direction == Direction::Rtl;
        if rtl {
            std::mem::swap(&mut shadow.start, &mut shadow.end);
        }
        let a = self.anchor;
        let c = self.client;
        if ![
            a.start,
            a.top,
            c.start,
            c.top,
            a.start + a.width,
            a.top + a.height,
            c.start + c.width,
            c.top + c.height,
        ]
        .iter()
        .all(|v| v.is_finite())
            || ![
                natural.width,
                natural.height,
                a.width,
                a.height,
                c.width,
                c.height,
            ]
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
            || ![shadow.start, shadow.top, shadow.end, shadow.bottom]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.)
        {
            return None;
        }
        let x = a.start.max(c.start);
        let y = a.top.max(c.top);
        let right = (a.start + a.width).min(c.start + c.width);
        let bottom = (a.top + a.height).min(c.top + c.height);
        if right <= x || bottom <= y {
            return None;
        }
        let anchor = Rect::new(x, y, right - x, bottom - y);
        let area = c.inset(shadow);
        let end = area.start + area.width;
        let floor = area.top + area.height;
        let width = natural.width.min(area.width);
        if width <= 0. || area.height <= 0. {
            return None;
        }
        let leading = if rtl { right - width } else { x };
        let aligned = leading.max(area.start).min(end - width);
        let mut side = None;
        if self.kind == PopupKind::Submenu {
            let left = (x - area.start >= width).then_some(x - width);
            let right = (end - right >= width).then_some(right);
            side = if rtl { left.or(right) } else { right.or(left) };
        }
        let card = if side.is_some() || self.kind == PopupKind::Gallery {
            let height = natural.height.min(area.height);
            Rect::new(
                side.unwrap_or(aligned),
                y.max(area.top).min(floor - height),
                width,
                height,
            )
        } else {
            let above = y - area.top;
            let below = floor - bottom;
            let flip = below < natural.height && above > below;
            let height = natural.height.min(above.max(below));
            if height <= 0. {
                return None;
            }
            Rect::new(
                aligned,
                if flip { y - height } else { bottom },
                width,
                height,
            )
        };
        Some(PopupPlacement { anchor, card })
    }
}
