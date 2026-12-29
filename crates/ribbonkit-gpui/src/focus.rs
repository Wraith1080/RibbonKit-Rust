//! Navigation uses logical positions from the measured layout. The source order
//! remains the tab order even when the physical x axis is reversed.
use crate::Ribbon;
use gpui::{App, Context, Window};
use ribbonkit_core::{TabId, Target};
use ribbonkit_themes::{Direction, Rect, layout::GroupBox};

#[derive(Clone, Copy)]
enum Move {
    Previous,
    Next,
    First,
    Last,
    Up,
    Down,
}

impl Move {
    fn from_key(key: &str, direction: Direction) -> Option<Self> {
        Some(match key {
            "left" | "right" if (key == "right") == (direction == Direction::Ltr) => Self::Next,
            "left" | "right" => Self::Previous,
            "home" => Self::First,
            "end" => Self::Last,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }
}

struct Stop {
    key: Target,
    group: usize,
    column: usize,
    bounds: Rect,
    launcher: bool,
}

impl Stop {
    fn column_key(&self) -> (usize, usize) {
        (self.group, self.column)
    }

    fn vertical_rank(&self, other: &Self) -> (bool, f32) {
        let a = self.bounds;
        let b = other.bounds;
        let overlap = a.top < b.top + b.height && b.top < a.top + a.height;
        (
            !overlap,
            (a.top + a.height / 2. - b.top - b.height / 2.).abs(),
        )
    }
}

fn stops<'a>(
    ribbon: &'a Ribbon,
    groups: &'a [GroupBox],
    popup: bool,
) -> impl DoubleEndedIterator<Item = Stop> + 'a {
    groups.iter().enumerate().flat_map(move |(group, g)| {
        let opener = ribbon.opener(&g.id).filter(|_| !popup).map(|o| Stop {
            key: Target::Group(g.id.clone()),
            group,
            column: 0,
            bounds: o.target,
            launcher: false,
        });
        opener.into_iter().chain(
            g.items
                .iter()
                .map(move |item| Stop {
                    key: Target::Placement(item.id.clone()),
                    group,
                    column: item.column,
                    bounds: item.target,
                    launcher: false,
                })
                .chain(g.launcher.iter().map(move |item| Stop {
                    key: Target::Placement(item.id.clone()),
                    group,
                    column: g.items.last().map_or(0, |i| i.column),
                    bounds: item.target,
                    launcher: true,
                })),
        )
    })
}

fn body_neighbor(ribbon: &Ribbon, current: &Target, movement: Move) -> Option<Target> {
    let popup = ribbon.surface(current);
    let groups = popup.map_or(ribbon.view.layout.groups.as_slice(), |f| {
        std::slice::from_ref(&f.content)
    });
    let all = || stops(ribbon, groups, popup.is_some());
    let from = all().find(|s| &s.key == current)?;
    let available = || all().filter(|s| ribbon.handles.contains_key(&s.key));
    let in_group = || available().filter(|s| s.group == from.group);
    let neighbor = match movement {
        Move::First => in_group().next(),
        Move::Last => in_group().next_back(),
        Move::Up if from.launcher => {
            let center = |r: Rect| r.start + r.width / 2.;
            // Find the bottom eligible item of each column, then the one
            // horizontally closest to the launcher.
            let mut last = None;
            in_group()
                .rev()
                .filter(|s| !s.launcher && last.replace(s.column) != Some(s.column))
                .min_by(|a, b| {
                    let distance = |s: &Stop| (center(s.bounds) - center(from.bounds)).abs();
                    distance(a).total_cmp(&distance(b))
                })
        }
        Move::Up => in_group()
            .rev()
            .find(|s| !s.launcher && s.column == from.column && s.bounds.top < from.bounds.top),
        Move::Down if from.launcher => None,
        Move::Down => in_group()
            .find(|s| s.launcher || (s.column == from.column && s.bounds.top > from.bounds.top)),
        Move::Previous | Move::Next => {
            let forward = matches!(movement, Move::Next);
            let mut best: Option<Stop> = None;
            for candidate in available() {
                let column = candidate.column_key();
                if (forward && column <= from.column_key())
                    || (!forward && column >= from.column_key())
                {
                    continue;
                }
                if best.as_ref().is_none_or(|old| {
                    if column != old.column_key() {
                        return (column < old.column_key()) == forward;
                    }
                    from.vertical_rank(&candidate) < from.vertical_rank(old)
                }) {
                    best = Some(candidate);
                }
            }
            best
        }
    };
    neighbor.map(|s| s.key)
}

impl Ribbon {
    /// Focused authored target in this mount, including commands inside an
    /// open surface. Host controls and the minimize toggle have no authored ID.
    pub fn focused_target(&self, window: &Window) -> Option<Target> {
        self.handles
            .iter()
            .chain(&self.arrows)
            .find(|(_, h)| h.is_focused(window))
            .map(|(key, _)| key.clone())
            .or_else(|| self.surfaces.row(window))
    }

    /// Which button has focus within a split, if any. A menu row has its own target.
    pub fn focused_split_part(&self, window: &Window) -> Option<crate::SplitPart> {
        let key = self.focused_target(window)?;
        self.split(&key).then(|| {
            if self
                .part_handle(&key, true)
                .is_some_and(|h| h.is_focused(window))
            {
                crate::SplitPart::Arrow
            } else {
                crate::SplitPart::Primary
            }
        })
    }

    pub(super) fn set_keyboard_focus(&mut self, focused: Option<&Target>, w: &Window) {
        if self
            .radio_focus
            .as_ref()
            .is_some_and(|(key, _)| Some(key) != focused)
        {
            self.radio_focus = None;
        }
        self.keyboard_focus = focused.filter(|_| w.last_input_was_keyboard()).cloned();
        self.arrow_focus = self
            .keyboard_focus
            .as_ref()
            .and_then(|key| self.part_handle(key, true))
            .is_some_and(|h| h.is_focused(w));
    }

    pub(super) fn split(&self, key: &Target) -> bool {
        matches!(key, Target::Placement(id) if self.session.definition().resolve(id)
            .is_some_and(|r| r.command.is_some() && r.placement.menu().is_some()))
    }

    pub(super) fn part_handle(&self, key: &Target, arrow: bool) -> Option<&gpui::FocusHandle> {
        let default = self.handles.get(key)?;
        if let Some(extra) = self.arrows.get(key) {
            return Some(if arrow { extra } else { default });
        }
        let arrow_only =
            matches!(key, Target::Placement(id) if self.split(key) && self.menu_enabled(id));
        (arrow == arrow_only).then_some(default)
    }

    fn header_neighbor(&self, id: &TabId, movement: Move) -> Option<Target> {
        let headers = &self.view.layout.headers;
        let index = headers.iter().position(|h| &h.id == id)?;
        let len = headers.len();
        (0..len).find_map(|i| {
            let next = match movement {
                Move::First => i,
                Move::Last => len - 1 - i,
                Move::Next => (index + i + 1) % len,
                Move::Previous => (index + len - 1 - i) % len,
                _ => return None,
            };
            let key = Target::Tab(headers[next].id.clone());
            self.handles.contains_key(&key).then_some(key)
        })
    }

    pub(super) fn navigate(
        &mut self,
        current: &Target,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key == "escape" {
            if self.cancel_press(cx) {
                return true;
            }
            if self.close_flyout(true, window, cx) {
                return true;
            }
            if self.close_temporary_body(window, cx) {
                return true;
            }
            if matches!(current, Target::Placement(_) | Target::Group(_)) {
                return self.focus_entry(window, cx);
            }
            if let Some(host) = &self.options.fallback {
                window.focus(host, cx);
                return true;
            }
            return false;
        }
        let Some(movement) = Move::from_key(key, self.options.direction) else {
            return false;
        };
        let next = match current {
            Target::Tab(id) if self.is_minimized() && matches!(movement, Move::Down) => {
                return self.open_temporary_body(id.clone(), window, cx);
            }
            Target::Tab(_) if matches!(movement, Move::Down) => {
                stops(self, &self.view.layout.groups, false)
                    .find(|s| self.handles.contains_key(&s.key))
                    .map(|s| s.key)
            }
            Target::Tab(_) if matches!(movement, Move::Up) => None,
            Target::Tab(id) => self.header_neighbor(id, movement),
            Target::Group(id) if matches!(movement, Move::Down | Move::Up) => {
                return self.show_group(id, matches!(movement, Move::Up), window, cx);
            }
            Target::Placement(_) | Target::Group(_) => {
                let neighbor = body_neighbor(self, current, movement);
                if neighbor.is_none()
                    && matches!(movement, Move::Up | Move::Down)
                    && let Target::Placement(id) = current
                    && self.split(current)
                    && self.show_menu(id, matches!(movement, Move::Up), window, cx)
                {
                    return true;
                }
                neighbor.or_else(|| {
                    if self.surface(current).is_some() {
                        return self.flyout_edge(matches!(movement, Move::Previous | Move::Up));
                    }
                    if matches!(movement, Move::Up) {
                        self.entry.clone()
                    } else {
                        None
                    }
                })
            }
            _ => None,
        };
        let Some(next) = next else { return false };
        if matches!(current, Target::Tab(_))
            && let Target::Tab(id) = &next
            && self.select_tab(id.clone(), window, cx).is_err()
        {
            return false;
        }
        window.focus(&self.handles[&next], cx);
        true
    }

    pub(super) fn reconcile_focus(
        &mut self,
        previous: Option<&crate::presentation::Presentation>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.invalidate_input();
        self.retire_invalid_body();
        let mut old = std::mem::take(&mut self.handles);
        let mut arrows = std::mem::take(&mut self.arrows);
        let remeasured = previous.is_some();
        let changed_tab = previous.is_some_and(|p| p.panel != self.view.panel);
        // A replacement can move the same placement ID to a different tab.
        let lost_panel_focus = changed_tab
            && (self.surfaces.focused(window)
                || old.iter().chain(&arrows).any(|(t, handle)| {
                    matches!(t, Target::Placement(_) | Target::Group(_))
                        && handle.is_focused(window)
                }));
        self.entry = None;
        if self.body_visible()
            && let Some(inline) = &self.view.inline
        {
            let tab_enabled = self.session.selected_tab().is_some_and(|id| {
                self.session
                    .state(&Target::Tab(id.clone()))
                    .is_ok_and(|s| s.enabled)
            });
            for id in inline.collapsed.keys() {
                let key = Target::Group(id.clone());
                if tab_enabled
                    && self
                        .session
                        .state(&key)
                        .is_ok_and(|s| s.enabled && s.visible)
                {
                    let handle = old.remove(&key).unwrap_or_else(|| cx.focus_handle());
                    self.handles.insert(key, handle.tab_stop(true));
                }
            }
        }
        if let Some(f) = &mut self.groups.open {
            if changed_tab || !self.handles.contains_key(&Target::Group(f.id.clone())) {
                self.groups.open = None;
            } else if remeasured
                && let Some(full) = self.view.inline.as_ref().and_then(|i| i.full(&f.id))
            {
                f.content = full;
            }
        }
        let mut mounted = true;
        for target in &self.view.order {
            if !self.body_visible() && !matches!(target, Target::Tab(_)) {
                break;
            }
            if let Target::Group(id) = target {
                mounted = self.opener(id).is_none() || self.open_group_id() == Some(id);
                continue;
            }
            if !mounted {
                continue;
            }
            let enabled = match target {
                Target::Placement(id) => self.session.placement_state(id),
                _ => self.session.state(target),
            }
            .is_ok_and(|s| s.visible && s.enabled);
            let arrow = matches!(target, Target::Placement(id) if self.split(target) && self.menu_enabled(id));
            if !enabled && !arrow {
                continue;
            }
            if enabled && arrow {
                let extra = arrows
                    .remove(target)
                    .unwrap_or_else(|| cx.focus_handle().tab_stop(false));
                self.arrows.insert(target.clone(), extra);
            }
            if let Target::Tab(id) = target
                && (self.entry.is_none() || self.session.selected_tab() == Some(id))
            {
                self.entry = Some(target.clone());
            }
            let handle = old.remove(target).unwrap_or_else(|| cx.focus_handle());
            let stop = matches!(target, Target::Placement(_));
            self.handles.insert(target.clone(), handle.tab_stop(stop));
        }
        // When the second part disappears, repair through the same occurrence
        // before falling back to the collapsed opener or a neighboring command.
        if let Some((key, _)) = arrows.iter().find(|(_, h)| h.is_focused(window))
            && let Some(h) = self.handles.get(key).or_else(|| old.get(key))
        {
            window.focus(h, cx);
        }
        self.reconcile_menu(&old, window, cx);
        let previous = previous.unwrap_or(&self.view);
        if let Some(target) = &self.entry {
            let handle = self.handles.get_mut(target).unwrap();
            *handle = handle.clone().tab_stop(true);
        }
        // A still-eligible target kept its handle. Only repair a disappearing
        // handle that actually owned focus in this window.
        if lost_panel_focus {
            if !self.focus_entry(window, cx) {
                self.exit(window, cx);
            }
            return;
        }
        let Some((lost, _)) = old.iter().find(|(_, handle)| handle.is_focused(window)) else {
            return;
        };
        if let Target::Placement(id) = lost
            && let Some(route) = self.session.definition().resolve(id)
            && self.open_group_id() != Some(&route.group.id)
            && let Some(handle) = self.handles.get(&Target::Group(route.group.id.clone()))
        {
            self.groups
                .remembered
                .insert(route.group.id.clone(), id.clone());
            window.focus(handle, cx);
            return;
        }
        if let Target::Group(id) = lost {
            let remembered = self
                .groups
                .remembered
                .get(id)
                .and_then(|i| self.handles.get(&Target::Placement(i.clone())));
            let first = || {
                self.view.order.iter().find_map(|t| match t {
                    Target::Placement(p)
                        if self
                            .session
                            .definition()
                            .resolve(p)
                            .is_some_and(|r| &r.group.id == id) =>
                    {
                        self.handles.get(t)
                    }
                    _ => None,
                })
            };
            if let Some(h) = remembered.or_else(first) {
                window.focus(h, cx);
                return;
            }
        }
        if matches!(lost, Target::Placement(_) | Target::Group(_))
            && let Some(index) = previous.order.iter().position(|t| t == lost)
            && let Some(handle) = previous.order[index + 1..]
                .iter()
                .chain(previous.order[..index].iter().rev())
                .filter(|t| matches!(t, Target::Placement(_) | Target::Group(_)))
                .find_map(|t| self.handles.get(t))
        {
            window.focus(handle, cx);
        } else if !self.focus_entry(window, cx) {
            self.exit(window, cx);
        }
    }
}
