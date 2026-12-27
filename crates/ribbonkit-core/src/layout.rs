//! Logical geometry for fixed ribbon content. All measurements are in logical
//! pixels. Keep authored order and mirror only when placing the finished boxes.

use crate::{ControlSize, GroupLayout};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn at_least(self, minimum: f32) -> Self {
        Self::new(self.width.max(minimum), self.height.max(minimum))
    }

    pub fn padded(self, insets: Insets) -> Self {
        Self::new(
            self.width + insets.horizontal(),
            self.height + insets.vertical(),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub start: f32,
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
}

impl Insets {
    pub const fn new(start: f32, top: f32, end: f32, bottom: f32) -> Self {
        Self {
            start,
            top,
            end,
            bottom,
        }
    }

    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self::new(horizontal, vertical, horizontal, vertical)
    }

    pub fn horizontal(self) -> f32 {
        self.start + self.end
    }

    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

/// A box measured from the logical start edge of its container.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub start: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(start: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            start,
            top,
            width,
            height,
        }
    }

    pub fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Keep even a fully consumed box within its parent.
    pub fn inset(self, insets: Insets) -> Self {
        Self::new(
            self.start + insets.start.min(self.width),
            self.top + insets.top.min(self.height),
            (self.width - insets.horizontal()).max(0.0),
            (self.height - insets.vertical()).max(0.0),
        )
    }

    pub fn centered(self, size: Size) -> Self {
        let width = size.width.min(self.width);
        let height = size.height.min(self.height);
        Self::new(
            self.start + (self.width - width) / 2.0,
            self.top + (self.height - height) / 2.0,
            width,
            height,
        )
    }

    /// Physical left coordinate. Overflow on the left in RTL may be negative.
    pub fn left(self, direction: Direction, container_width: f32) -> f32 {
        direction.left(container_width, self.start, self.width)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl Direction {
    /// Physical left edge relative to a container, given an offset from logical start.
    pub fn left(self, container_width: f32, start: f32, width: f32) -> f32 {
        match self {
            Self::Ltr => start,
            Self::Rtl => container_width - start - width,
        }
    }
}

/// A contiguous range in the visible input, including the outer margins of its items.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub items: Range<usize>,
    pub size: Size,
}

/// Partition measured occurrences in one pass without allocating. Supply only
/// visible items, in authored order, with their outer sizes. A fixed height
/// limits stacking, while a growing row uses only the three-item limit.
/// An oversized single item still makes progress and retains its natural size.
pub fn columns(
    layout: GroupLayout,
    height_limit: Option<f32>,
    items: impl IntoIterator<Item = (ControlSize, Size)>,
) -> impl Iterator<Item = Column> {
    columns_with_breaks(
        layout,
        height_limit,
        items.into_iter().map(|(kind, size)| (kind, size, false)),
    )
}

/// As [`columns`], with an explicit break before a marked occurrence.
pub fn columns_with_breaks(
    layout: GroupLayout,
    height_limit: Option<f32>,
    items: impl IntoIterator<Item = (ControlSize, Size, bool)>,
) -> impl Iterator<Item = Column> {
    let mut items = items.into_iter().peekable();
    let mut index = 0;
    std::iter::from_fn(move || {
        let (kind, mut size, _) = items.next()?;
        let first = index;
        index += 1;
        if layout == GroupLayout::Columns && kind != ControlSize::Large {
            while index - first < 3 {
                let Some(&(next, outer, false)) = items.peek() else {
                    break;
                };
                if next == ControlSize::Large
                    || height_limit.is_some_and(|limit| size.height + outer.height > limit)
                {
                    break;
                }
                items.next();
                size.width = size.width.max(outer.width);
                size.height += outer.height;
                index += 1;
            }
        }
        Some(Column {
            items: first..index,
            size,
        })
    })
}
