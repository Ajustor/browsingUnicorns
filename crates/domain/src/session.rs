use std::ops::Range;

use crate::{GroupColor, GroupId, Tab, TabGroup, TabId, WebAddress};

/// What is needed to reopen a window's tabs: their pages, which one was
/// shown, which are pinned and how they are grouped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub tabs: Vec<WebAddress>,
    /// The tabs' titles, side by side with `tabs` (shorter in old files).
    pub titles: Vec<String>,
    /// Index into `tabs`.
    pub active: Option<usize>,
    /// The first `pinned` tabs are pinned.
    pub pinned: usize,
    pub groups: Vec<SavedGroup>,
    pub splits: Vec<SavedSplit>,
}

/// A split of a [`SessionSnapshot`]: its tabs are `first` and the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedSplit {
    pub first: usize,
    /// The first tab's share of the width, per thousand.
    pub ratio: u16,
}

/// Two tabs shown side by side: `first` on the left, `second` right after
/// it in the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub first: TabId,
    pub second: TabId,
    /// The first tab's share of the width, per thousand.
    pub ratio: u16,
}

/// A split's ratio: (narrowest, default, widest), per thousand.
pub const SPLIT_RATIO: (u16, u16, u16) = (100, 500, 900);

/// A group of a [`SessionSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedGroup {
    pub name: String,
    pub color: GroupColor,
    pub collapsed: bool,
    /// Its tabs, those of the groups inside it included: indexes into the
    /// snapshot's tabs, side by side. A group comes before the groups inside
    /// it, whose ranges are within its own.
    pub tabs: Range<usize>,
}

impl SessionSnapshot {
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }
}

/// The open tabs of a window and which one is shown.
///
/// The pinned tabs come first; the tabs of a group, those of the groups
/// inside it included, are side by side, and there is at least one. A tab's
/// own group is the innermost it is in. A split's two tabs follow each other,
/// in the same group and pinned alike; a tab is in one split at most.
#[derive(Debug, Clone, Default)]
pub struct Session {
    tabs: Vec<Tab>,
    active: Option<TabId>,
    next_id: u64,
    groups: Vec<TabGroup>,
    next_group: u64,
    splits: Vec<Split>,
    /// Bumped by every change that may alter [`Self::snapshot`].
    revision: u64,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// A number that changes whenever [`Self::snapshot`] may have: equal
    /// revisions mean equal snapshots, without building them. It may also
    /// change when the snapshot does not (a tab borrowed mutably).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active
    }

    pub fn active(&self) -> Option<&Tab> {
        self.active.and_then(|id| self.tab(id))
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id() == id)
    }

    /// Counts as a change (see [`Self::revision`]): the tab's address or
    /// title may change through it.
    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        let index = self.position(id)?;
        self.touch();
        Some(&mut self.tabs[index])
    }

    fn position(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id() == id)
    }

    /// Opens an empty tab after the last one and shows it.
    pub fn open_tab(&mut self) -> TabId {
        let id = self.insert(self.tabs.len(), false, None);
        self.active = Some(id);
        id
    }

    /// [`Self::open_tab`] for a private tab.
    pub fn open_private_tab(&mut self) -> TabId {
        let id = self.insert(self.tabs.len(), true, None);
        self.active = Some(id);
        id
    }

    /// Opens a tab for a link of `opener`'s page, without showing it: right
    /// after `opener` and the tabs it already opened, so a series of links
    /// keeps its order. Private when `opener` is. `None` when `opener` is
    /// not open.
    ///
    /// It joins `opener`'s group; a pinned `opener`'s links go after the
    /// pinned tabs.
    pub fn open_tab_from(&mut self, opener: TabId) -> Option<TabId> {
        let index = self.position(opener)?;
        let private = self.tabs[index].is_private();
        let start = if self.tabs[index].pinned {
            self.pinned_count()
        } else if self.splits.iter().any(|s| s.first == opener) {
            // After its split, kept whole.
            index + 2
        } else {
            index + 1
        };
        let at = start
            + self.tabs[start..]
                .iter()
                .take_while(|t| t.opener() == Some(opener))
                .count();
        let group = self.tabs[index].group;
        let id = self.insert(at, private, Some(opener));
        self.tabs[at].group = group;
        self.settle(at);
        self.prune_splits();
        Some(id)
    }

    fn insert(&mut self, at: usize, private: bool, opener: Option<TabId>) -> TabId {
        self.touch();
        self.next_id += 1;
        let id = TabId::new(self.next_id);
        let mut tab = if private {
            Tab::new_private(id)
        } else {
            Tab::new(id)
        };
        tab.opener = opener;
        self.tabs.insert(at, tab);
        id
    }

    /// Moves `id` to index `to` (clamped to the last place), the other tabs
    /// shifting around it. Returns whether the order changed.
    ///
    /// A pinned tab stays among the pinned ones, another one after them.
    /// Dropped between two tabs of a group, it joins it; away from its
    /// group's other tabs, it leaves it.
    pub fn move_tab(&mut self, id: TabId, to: usize) -> bool {
        let Some(from) = self.position(id) else {
            return false;
        };
        let pinned = self.pinned_count();
        let to = if self.tabs[from].pinned {
            to.min(pinned - 1)
        } else {
            to.clamp(pinned, self.tabs.len() - 1)
        };
        if from == to {
            return false;
        }
        self.touch();
        // Placed by hand: it no longer belongs to its opener's series.
        self.tabs[from].opener = None;
        self.shift(from, to);
        self.settle(to);
        self.prune_groups();
        self.prune_splits();
        true
    }

    /// Moves the tab at `from` to `to`, nothing else.
    fn shift(&mut self, from: usize, to: usize) {
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
    }

    /// The group the tab at `index` belongs to once there: its own if it is
    /// still next to its other tabs, else the innermost of those holding it
    /// that it is still next to, else the innermost one around it. A
    /// group's only tab takes its group along, unless dropped inside another.
    fn settle(&mut self, index: usize) {
        let path_at = |i: Option<usize>| {
            i.and_then(|i| self.tabs.get(i))
                .and_then(Tab::group)
                .map_or_else(Vec::new, |g| self.path_ids(g))
        };
        let left = path_at(index.checked_sub(1));
        let right = path_at(Some(index + 1));
        let around = left
            .iter()
            .zip(&right)
            .take_while(|(l, r)| l == r)
            .last()
            .map(|(&g, _)| g);
        // The groups a tab may be in there: the one around it, and those
        // inside that one which end or start there.
        let fits = |g: Option<GroupId>| match g {
            None => around.is_none(),
            Some(g) => {
                (left.contains(&g) || right.contains(&g))
                    && around.is_none_or(|a| self.path_ids(g).contains(&a))
            }
        };
        let own = self.tabs[index].group;
        if fits(own) {
            return;
        }
        // The outermost of its groups it is the only tab of.
        let alone = own.and_then(|own| {
            self.path_ids(own).into_iter().find(|&g| {
                self.tabs
                    .iter()
                    .enumerate()
                    .all(|(i, t)| i == index || !self.is_within(t.group, g))
            })
        });
        if let Some(alone) = alone {
            if fits(self.group(alone).and_then(TabGroup::parent)) {
                return;
            }
            if around.is_none() {
                self.set_parent(alone, None);
                return;
            }
        }
        // Out of its group, but maybe still in one that holds it.
        self.tabs[index].group = own
            .and_then(|own| self.path_ids(own).into_iter().rfind(|&g| fits(Some(g))))
            .or(around);
    }

    /// Forgets the groups left without tabs, in them or in the groups inside.
    fn prune_groups(&mut self) {
        let used: Vec<GroupId> = self
            .groups
            .iter()
            .map(TabGroup::id)
            .filter(|&g| self.group_range(g).is_some())
            .collect();
        self.groups.retain(|g| used.contains(&g.id()));
    }

    /// The groups `id` is in, outermost first, itself last.
    pub fn group_path(&self, id: GroupId) -> Vec<&TabGroup> {
        let mut path = Vec::new();
        let mut next = self.group(id);
        while let Some(group) = next {
            path.push(group);
            next = group.parent.and_then(|p| self.group(p));
        }
        path.reverse();
        path
    }

    fn path_ids(&self, id: GroupId) -> Vec<GroupId> {
        self.group_path(id).iter().map(|g| g.id()).collect()
    }

    /// Whether `group` is `outer` or inside it.
    fn is_within(&self, group: Option<GroupId>, outer: GroupId) -> bool {
        group.is_some_and(|g| self.group_path(g).iter().any(|g| g.id() == outer))
    }

    /// Where the tabs of `id` are, those of the groups inside it included.
    fn group_range(&self, id: GroupId) -> Option<Range<usize>> {
        let within = |t: &Tab| self.is_within(t.group, id);
        let first = self.tabs.iter().position(within)?;
        let last = self.tabs.iter().rposition(within)?;
        Some(first..last + 1)
    }

    /// The groups whose first tab is the one at `index`, outermost first:
    /// their labels go before it.
    pub fn groups_starting_at(&self, index: usize) -> Vec<&TabGroup> {
        let group_at = |i: usize| self.tabs.get(i).and_then(Tab::group);
        let Some(group) = group_at(index) else {
            return Vec::new();
        };
        let before = index.checked_sub(1).and_then(group_at);
        let mut path = self.group_path(group);
        path.retain(|g| !self.is_within(before, g.id()));
        path
    }

    /// The groups as they show: in the order of their tabs, each before the
    /// groups inside it.
    pub fn groups_in_order(&self) -> Vec<&TabGroup> {
        (0..self.tabs.len())
            .flat_map(|i| self.groups_starting_at(i))
            .collect()
    }

    /// Whether the label of `id` is out of sight, in a collapsed group.
    pub fn is_group_hidden(&self, id: GroupId) -> bool {
        self.group_path(id)
            .iter()
            .any(|g| g.collapsed && g.id() != id)
    }

    fn set_parent(&mut self, id: GroupId, parent: Option<GroupId>) {
        if let Some(group) = self.group_mut(id) {
            group.parent = parent;
        }
    }

    /// How many tabs are pinned (the first ones).
    pub fn pinned_count(&self) -> usize {
        self.tabs.iter().take_while(|t| t.pinned).count()
    }

    /// Pins `id` (after the pinned tabs, out of its group) or unpins it
    /// (first after them). Returns whether it changed.
    pub fn set_pinned(&mut self, id: TabId, pinned: bool) -> bool {
        let Some(from) = self.position(id) else {
            return false;
        };
        if self.tabs[from].pinned == pinned {
            return false;
        }
        self.touch();
        let count = self.pinned_count();
        let tab = &mut self.tabs[from];
        tab.pinned = pinned;
        tab.group = None;
        tab.opener = None;
        if pinned {
            self.shift(from, count);
        } else {
            self.shift(from, count - 1);
        }
        self.prune_groups();
        self.prune_splits();
        true
    }

    pub fn groups(&self) -> &[TabGroup] {
        &self.groups
    }

    pub fn group(&self, id: GroupId) -> Option<&TabGroup> {
        self.groups.iter().find(|g| g.id() == id)
    }

    /// Counts as a change (see [`Self::revision`]).
    fn group_mut(&mut self, id: GroupId) -> Option<&mut TabGroup> {
        let index = self.groups.iter().position(|g| g.id() == id)?;
        self.touch();
        Some(&mut self.groups[index])
    }

    /// The tabs of a group, in order, those of the groups inside it included.
    pub fn group_tabs(&self, id: GroupId) -> Vec<TabId> {
        self.group_range(id)
            .map(|range| self.tabs[range].iter().map(Tab::id).collect())
            .unwrap_or_default()
    }

    /// An empty group in `parent`: the caller puts its first tab in it.
    fn create_group(&mut self, parent: Option<GroupId>) -> GroupId {
        self.touch();
        self.next_group += 1;
        let id = GroupId::new(self.next_group);
        let color = GroupColor::next(self.groups.iter().map(|g| g.color));
        let mut group = TabGroup::new(id, color);
        group.parent = parent;
        self.groups.push(group);
        id
    }

    /// Puts `id` in a new group of its own, where it is (unpinned, and out
    /// of its groups first). `None` when `id` is not open.
    pub fn new_group(&mut self, id: TabId) -> Option<GroupId> {
        self.position(id)?;
        self.set_pinned(id, false);
        while self.remove_from_group(id) {}
        let group = self.create_group(None);
        let index = self.position(id)?;
        self.tabs[index].group = Some(group);
        self.prune_splits();
        Some(group)
    }

    /// Puts `id` in a new group inside the one it is in, where it is. `None`
    /// when it is in no group.
    pub fn new_subgroup(&mut self, id: TabId) -> Option<GroupId> {
        let index = self.position(id)?;
        let parent = self.tabs[index].group?;
        let group = self.create_group(Some(parent));
        self.tabs[index].group = Some(group);
        self.prune_splits();
        // Its label is where it is named: in sight.
        self.reveal(id);
        Some(group)
    }

    /// Moves `id` to the end of `group`. Returns whether it changed.
    pub fn add_to_group(&mut self, id: TabId, group: GroupId) -> bool {
        if self.group(group).is_none() || self.tab(id).is_none_or(|t| t.group == Some(group)) {
            return false;
        }
        self.touch();
        self.set_pinned(id, false);
        let (Some(from), Some(range)) = (self.position(id), self.group_range(group)) else {
            return false;
        };
        self.tabs[from].group = Some(group);
        self.tabs[from].opener = None;
        self.shift_block(from..from + 1, range.end);
        self.prune_groups();
        self.prune_splits();
        true
    }

    /// Takes `id` out of its group, right after it: into the group around
    /// it, if any. Returns whether it was in one.
    pub fn remove_from_group(&mut self, id: TabId) -> bool {
        let Some(from) = self.position(id) else {
            return false;
        };
        let Some(group) = self.tabs[from].group else {
            return false;
        };
        self.touch();
        let end = self.group_range(group).map_or(from + 1, |r| r.end);
        self.tabs[from].group = self.group(group).and_then(TabGroup::parent);
        self.tabs[from].opener = None;
        self.shift_block(from..from + 1, end);
        self.prune_groups();
        self.prune_splits();
        true
    }

    /// Moves the tabs of `block` to the gap before index `to` (as it is
    /// before the move), out of `block`.
    fn shift_block(&mut self, block: Range<usize>, to: usize) {
        let len = block.len();
        if to >= block.end {
            self.tabs[block.start..to].rotate_left(len);
        } else {
            self.tabs[to..block.end].rotate_right(len);
        }
    }

    /// Whether `group` can move to the end of `into`: not inside itself, nor
    /// already right in it.
    pub fn can_nest(&self, group: GroupId, into: GroupId) -> bool {
        self.group(into).is_some()
            && !self.is_within(Some(into), group)
            && self.group(group).is_some_and(|g| g.parent() != Some(into))
    }

    /// Moves `group`, with all it has, to the end of the group `into`.
    /// Returns whether it changed.
    pub fn nest_group(&mut self, group: GroupId, into: GroupId) -> bool {
        self.can_nest(group, into) && self.move_group(group, into, Some(into))
    }

    /// Takes `group`, with all it has, out of the group it is in, right
    /// after it. Returns whether it was in one.
    pub fn unnest_group(&mut self, group: GroupId) -> bool {
        let Some(parent) = self.group(group).and_then(TabGroup::parent) else {
            return false;
        };
        let around = self.group(parent).and_then(TabGroup::parent);
        self.move_group(group, parent, around)
    }

    /// Moves `group` after the last tab of `after`, inside `parent`.
    fn move_group(&mut self, group: GroupId, after: GroupId, parent: Option<GroupId>) -> bool {
        let (Some(block), Some(target)) = (self.group_range(group), self.group_range(after)) else {
            return false;
        };
        self.set_parent(group, parent);
        for tab in &mut self.tabs[block.clone()] {
            // Placed by hand: no longer in their openers' series.
            tab.opener = None;
        }
        self.shift_block(block, target.end);
        self.prune_groups();
        self.prune_splits();
        true
    }

    /// Takes all the tabs and groups of `group` out of it, where they are:
    /// into the group around it, if any.
    pub fn ungroup(&mut self, group: GroupId) -> bool {
        let Some(parent) = self.group(group).map(TabGroup::parent) else {
            return false;
        };
        self.touch();
        for tab in self.tabs.iter_mut().filter(|t| t.group == Some(group)) {
            tab.group = parent;
        }
        for inner in self.groups.iter_mut().filter(|g| g.parent == Some(group)) {
            inner.parent = parent;
        }
        self.prune_groups();
        true
    }

    pub fn rename_group(&mut self, group: GroupId, name: &str) -> bool {
        self.group_mut(group)
            .map(|g| g.name = name.trim().to_owned())
            .is_some()
    }

    pub fn set_group_color(&mut self, group: GroupId, color: GroupColor) -> bool {
        self.group_mut(group).map(|g| g.color = color).is_some()
    }

    /// Collapses `group` (only its label shows) or expands it. Collapsed
    /// while it has the active tab, the nearest tab out of it becomes active
    /// (it stays open when it has all the tabs).
    pub fn set_group_collapsed(&mut self, group: GroupId, collapsed: bool) -> bool {
        if self.group(group).is_none() {
            return false;
        }
        if collapsed && self.is_within(self.active().and_then(Tab::group), group) {
            let index = self.active.and_then(|a| self.position(a)).unwrap_or(0);
            let outside = self.tabs[index..]
                .iter()
                .chain(self.tabs[..index].iter().rev())
                .find(|t| !self.is_within(t.group, group))
                .map(Tab::id);
            match outside {
                Some(id) => self.active = Some(id),
                None => return false,
            }
        }
        if let Some(g) = self.group_mut(group) {
            g.collapsed = collapsed;
        }
        true
    }

    /// Whether `id` is out of sight, in a collapsed group.
    pub fn is_hidden(&self, id: TabId) -> bool {
        self.tab(id)
            .and_then(Tab::group)
            .is_some_and(|g| self.group_path(g).iter().any(|g| g.collapsed))
    }

    /// Expands the groups of `id` that are collapsed: it is being shown.
    fn reveal(&mut self, id: TabId) {
        let Some(group) = self.tab(id).and_then(Tab::group) else {
            return;
        };
        for id in self.path_ids(group) {
            if self.group(id).is_some_and(|g| g.collapsed)
                && let Some(g) = self.group_mut(id)
            {
                g.collapsed = false;
            }
        }
    }

    /// Pins and groups the tabs `ids` (just restored, in the order of
    /// `snapshot.tabs`) as they were.
    pub fn restore_layout(&mut self, ids: &[TabId], snapshot: &SessionSnapshot) {
        for &id in ids.iter().take(snapshot.pinned) {
            self.set_pinned(id, true);
        }
        // The groups restored, with their places in `ids`.
        let mut placed: Vec<(Range<usize>, GroupId)> = Vec::new();
        for saved in &snapshot.groups {
            // Read from disk: a range past the tabs (`0..usize::MAX`) would
            // not end.
            let end = saved.tabs.end.min(ids.len());
            // Pinned tabs are in no group.
            let range = saved.tabs.start.max(snapshot.pinned)..end;
            // Inside the groups before it, or apart from them; a file that
            // says otherwise is wrong.
            let apart = |r: &Range<usize>| r.end <= range.start || range.end <= r.start;
            let inside = |r: &Range<usize>| r.start <= range.start && range.end <= r.end;
            if range.is_empty() || !placed.iter().all(|(r, _)| apart(r) || inside(r)) {
                continue;
            }
            let parent = placed.iter().rfind(|(r, _)| inside(r)).map(|&(_, g)| g);
            let group = self.create_group(parent);
            for &id in &ids[range.clone()] {
                if let Some(index) = self.position(id) {
                    self.tabs[index].group = Some(group);
                }
            }
            placed.push((range, group));
            if let Some(g) = self.group_mut(group) {
                g.name = saved.name.clone();
                g.color = saved.color;
                g.collapsed = saved.collapsed;
            }
        }
        for saved in &snapshot.splits {
            if let (Some(&first), Some(&second)) = (
                ids.get(saved.first),
                saved.first.checked_add(1).and_then(|i| ids.get(i)),
            ) && self.split(first, second)
            {
                self.set_split_ratio(first, saved.ratio);
            }
        }
    }

    /// Closes `id`. When it was the active tab, the tab that opened it (an
    /// extension's window, a link) becomes active again, else its right
    /// neighbour (else its left one). Returns whether a tab was closed.
    pub fn close_tab(&mut self, id: TabId) -> bool {
        let Some(index) = self.position(id) else {
            return false;
        };
        let opener = self.tabs[index].opener;
        self.touch();
        self.tabs.remove(index);
        self.prune_groups();
        self.prune_splits();
        if self.active == Some(id) {
            self.active = opener.filter(|&o| self.position(o).is_some()).or_else(|| {
                self.tabs
                    .get(index)
                    .or_else(|| self.tabs.last())
                    .map(Tab::id)
            });
            if let Some(active) = self.active {
                self.reveal(active);
            }
        }
        true
    }

    /// Shows `id`, expanding its group if collapsed.
    pub fn activate(&mut self, id: TabId) -> bool {
        let known = self.position(id).is_some();
        if known {
            if self.active != Some(id) {
                self.touch();
            }
            self.active = Some(id);
            self.reveal(id);
        }
        known
    }

    /// The tabs that show a page, in order. Tabs that have not loaded
    /// anything yet, and private ones, are left out.
    pub fn snapshot(&self) -> SessionSnapshot {
        let mut snapshot = SessionSnapshot::default();
        // The groups of `snapshot.groups`, side by side with it.
        let mut groups: Vec<GroupId> = Vec::new();
        // Where each saved tab is in the snapshot.
        let mut saved = Vec::new();
        for tab in self.tabs.iter().filter(|t| !t.is_private() && !t.transient) {
            let Some(address) = tab.address() else {
                continue;
            };
            let index = snapshot.tabs.len();
            saved.push((tab.id(), index));
            if Some(tab.id()) == self.active {
                snapshot.active = Some(index);
            }
            if tab.pinned {
                snapshot.pinned += 1;
            }
            let path = tab.group.map_or_else(Vec::new, |g| self.group_path(g));
            for group in path {
                if let Some(at) = groups.iter().position(|&g| g == group.id()) {
                    snapshot.groups[at].tabs.end = index + 1;
                    continue;
                }
                groups.push(group.id());
                snapshot.groups.push(SavedGroup {
                    name: group.name.clone(),
                    color: group.color,
                    collapsed: group.collapsed,
                    tabs: index..index + 1,
                });
            }
            snapshot.tabs.push(address.clone());
            snapshot.titles.push(tab.title().to_owned());
        }
        let at = |id: TabId| saved.iter().find(|(t, _)| *t == id).map(|(_, i)| *i);
        for split in &self.splits {
            // Both saved, still side by side.
            if let (Some(first), Some(second)) = (at(split.first), at(split.second))
                && second == first + 1
            {
                snapshot.splits.push(SavedSplit {
                    first,
                    ratio: split.ratio,
                });
            }
        }
        snapshot
    }

    /// Leaves `id` out of the saved session (an extension's window: it
    /// goes with the run).
    pub fn set_transient(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.transient = true;
        }
    }

    /// The split `id` is in.
    pub fn split_of(&self, id: TabId) -> Option<&Split> {
        self.splits.iter().find(|s| s.first == id || s.second == id)
    }

    /// The tab shown beside `id`, in its split.
    pub fn split_partner(&self, id: TabId) -> Option<TabId> {
        self.split_of(id)
            .map(|s| if s.first == id { s.second } else { s.first })
    }

    /// Shows `second` beside `first`: it moves right after it (into its
    /// group, pinned alike). Returns whether they are split now; neither may
    /// be in a split already.
    pub fn split(&mut self, first: TabId, second: TabId) -> bool {
        if first == second
            || self.split_of(first).is_some()
            || self.split_of(second).is_some()
            || self.position(first).is_none()
            || self.position(second).is_none()
        {
            return false;
        }
        let (Some(a), Some(b)) = (self.position(first), self.position(second)) else {
            return false;
        };
        self.touch();
        let (pinned, group) = (self.tabs[a].pinned, self.tabs[a].group);
        self.tabs[b].pinned = pinned;
        self.tabs[b].group = group;
        self.tabs[b].opener = None;
        let to = if b > a { a + 1 } else { a };
        self.shift(b, to);
        self.prune_groups();
        self.splits.push(Split {
            first,
            second,
            ratio: SPLIT_RATIO.1,
        });
        self.prune_splits();
        self.split_of(first).is_some()
    }

    /// Ends the split `id` is in. Returns whether it was in one.
    pub fn unsplit(&mut self, id: TabId) -> bool {
        let before = self.splits.len();
        self.splits.retain(|s| s.first != id && s.second != id);
        let changed = self.splits.len() != before;
        if changed {
            self.touch();
        }
        changed
    }

    /// Sets the share of the width of the split `id` is in (its first tab's,
    /// per thousand, kept within [`SPLIT_RATIO`]).
    pub fn set_split_ratio(&mut self, id: TabId, ratio: u16) -> bool {
        let (min, _, max) = SPLIT_RATIO;
        match self
            .splits
            .iter_mut()
            .find(|s| s.first == id || s.second == id)
        {
            Some(split) => {
                let ratio = ratio.clamp(min, max);
                let changed = split.ratio != ratio;
                split.ratio = ratio;
                if changed {
                    self.touch();
                }
                true
            }
            None => false,
        }
    }

    /// Forgets the splits whose tabs parted: closed, no longer side by side,
    /// in different groups or pinned differently.
    fn prune_splits(&mut self) {
        let tabs = &self.tabs;
        let index = |id: TabId| tabs.iter().position(|t| t.id() == id);
        self.splits
            .retain(|s| match (index(s.first), index(s.second)) {
                (Some(a), Some(b)) => {
                    b == a + 1 && tabs[a].group == tabs[b].group && tabs[a].pinned == tabs[b].pinned
                }
                _ => false,
            });
    }

    /// The tab `offset` places away from the active one, wrapping around,
    /// among those in sight (not in a collapsed group).
    pub fn neighbour(&self, offset: isize) -> Option<TabId> {
        let shown: Vec<TabId> = self
            .tabs
            .iter()
            .map(Tab::id)
            .filter(|&id| Some(id) == self.active || !self.is_hidden(id))
            .collect();
        let index = self
            .active
            .and_then(|a| shown.iter().position(|&id| id == a))?;
        let len = shown.len() as isize;
        let target = (index as isize + offset).rem_euclid(len) as usize;
        Some(shown[target])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(s: &Session) -> Vec<u64> {
        s.tabs().iter().map(|t| t.id().get()).collect()
    }

    #[test]
    fn a_new_tab_goes_last_and_shows() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        s.activate(a);
        let c = s.open_tab();
        assert_eq!(ids(&s), vec![a.get(), b.get(), c.get()]);
        assert_eq!(s.active_id(), Some(c));
    }

    #[test]
    fn links_open_after_their_opener_in_order_without_showing() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        s.activate(a);
        let l1 = s.open_tab_from(a).unwrap();
        let l2 = s.open_tab_from(a).unwrap();
        assert_eq!(ids(&s), vec![a.get(), l1.get(), l2.get(), b.get()]);
        assert_eq!(s.active_id(), Some(a), "the opener stays shown");
        assert_eq!(s.tab(l1).unwrap().opener(), Some(a));
        assert!(s.open_tab_from(TabId::new(99)).is_none());
    }

    #[test]
    fn a_private_tab_opens_private_links() {
        let mut s = Session::new();
        let p = s.open_private_tab();
        let link = s.open_tab_from(p).unwrap();
        assert!(s.tab(link).unwrap().is_private());
    }

    #[test]
    fn tabs_can_be_moved() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        let c = s.open_tab();
        assert!(s.move_tab(a, 2));
        assert_eq!(ids(&s), vec![b.get(), c.get(), a.get()]);
        assert!(s.move_tab(a, 0));
        assert_eq!(ids(&s), vec![a.get(), b.get(), c.get()]);
        assert!(s.move_tab(b, 99), "clamped to the end");
        assert_eq!(ids(&s), vec![a.get(), c.get(), b.get()]);
        assert!(!s.move_tab(b, 2));
        assert!(!s.move_tab(TabId::new(99), 0));
        assert_eq!(
            s.active_id(),
            Some(c),
            "moving does not change the active tab"
        );
    }

    #[test]
    fn a_moved_link_leaves_its_openers_series() {
        let mut s = Session::new();
        let a = s.open_tab();
        let l1 = s.open_tab_from(a).unwrap();
        s.move_tab(l1, 0);
        let l2 = s.open_tab_from(a).unwrap();
        assert_eq!(ids(&s), vec![l1.get(), a.get(), l2.get()]);
    }

    #[test]
    fn closing_the_active_tab_activates_its_right_then_left_neighbour() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        let c = s.open_tab();
        s.activate(b);
        assert!(s.close_tab(b));
        assert_eq!(s.active_id(), Some(c));
        assert!(s.close_tab(c));
        assert_eq!(s.active_id(), Some(a));
        assert!(s.close_tab(a));
        assert_eq!(s.active_id(), None);
        assert!(s.is_empty());
    }

    #[test]
    fn closing_another_tab_keeps_the_active_one() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        assert!(s.close_tab(a));
        assert_eq!(s.active_id(), Some(b));
        assert!(!s.close_tab(a));
    }

    #[test]
    fn a_layout_read_from_disk_out_of_range_is_bounded() {
        let mut s = Session::new();
        let ids = vec![s.open_tab(), s.open_tab()];
        let snapshot = SessionSnapshot {
            groups: vec![
                SavedGroup {
                    name: "G".into(),
                    color: GroupColor::Blue,
                    collapsed: false,
                    tabs: 0..usize::MAX,
                },
                SavedGroup {
                    name: "H".into(),
                    color: GroupColor::Red,
                    collapsed: false,
                    tabs: usize::MAX - 1..usize::MAX,
                },
            ],
            splits: vec![SavedSplit {
                first: usize::MAX,
                ratio: 500,
            }],
            ..SessionSnapshot::default()
        };
        s.restore_layout(&ids, &snapshot);
        assert_eq!(s.groups().len(), 1);
        assert_eq!(s.group_tabs(s.groups()[0].id()), ids);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut s = Session::new();
        let a = s.open_tab();
        s.close_tab(a);
        assert_ne!(s.open_tab(), a);
    }

    #[test]
    fn snapshot_keeps_loaded_tabs_and_the_active_index() {
        let mut s = Session::new();
        let a = s.open_tab();
        let _blank = s.open_tab();
        let c = s.open_tab();
        let page = |p: &str| WebAddress::parse(&format!("https://x.com/{p}")).unwrap();
        s.tab_mut(a).unwrap().load_started(page("a"));
        s.tab_mut(c).unwrap().load_started(page("c"));
        let snap = s.snapshot();
        assert_eq!(snap.tabs, vec![page("a"), page("c")]);
        assert_eq!(snap.active, Some(1));
        assert!(Session::new().snapshot().is_empty());
    }

    #[test]
    fn private_tabs_are_not_in_the_snapshot() {
        let mut s = Session::new();
        let a = s.open_tab();
        let p = s.open_private_tab();
        assert!(s.tab(p).unwrap().is_private());
        assert!(!s.tab(a).unwrap().is_private());
        let page = |p: &str| WebAddress::parse(&format!("https://x.com/{p}")).unwrap();
        s.tab_mut(a).unwrap().load_started(page("a"));
        s.tab_mut(p).unwrap().load_started(page("secret"));
        let snap = s.snapshot();
        assert_eq!(snap.tabs, vec![page("a")]);
        assert_eq!(snap.active, None, "the active tab is private");
    }

    #[test]
    fn neighbour_wraps_around() {
        let mut s = Session::new();
        let a = s.open_tab();
        let b = s.open_tab();
        assert_eq!(s.neighbour(1), Some(a));
        assert_eq!(s.neighbour(-1), Some(a));
        s.activate(a);
        assert_eq!(s.neighbour(1), Some(b));
        assert!(!s.activate(TabId::new(99)));
    }

    fn open(s: &mut Session, n: usize) -> Vec<TabId> {
        (0..n).map(|_| s.open_tab()).collect()
    }

    fn group_of(s: &Session, id: TabId) -> Option<GroupId> {
        s.tab(id).unwrap().group()
    }

    #[test]
    fn pinned_tabs_come_first_and_stay_there() {
        let mut s = Session::new();
        let t = open(&mut s, 4);
        assert!(s.set_pinned(t[2], true));
        assert!(s.set_pinned(t[3], true));
        assert_eq!(ids(&s), [t[2], t[3], t[0], t[1]].map(TabId::get));
        assert_eq!(s.pinned_count(), 2);
        assert!(!s.set_pinned(t[3], true));
        // A pinned tab moves among the pinned ones, another after them.
        s.move_tab(t[2], 3);
        assert_eq!(ids(&s), [t[3], t[2], t[0], t[1]].map(TabId::get));
        s.move_tab(t[1], 0);
        assert_eq!(ids(&s), [t[3], t[2], t[1], t[0]].map(TabId::get));
        // Unpinned: first after the pinned tabs.
        assert!(s.set_pinned(t[3], false));
        assert_eq!(ids(&s), [t[2], t[3], t[1], t[0]].map(TabId::get));
    }

    #[test]
    fn a_pinned_tabs_links_open_after_the_pinned_tabs() {
        let mut s = Session::new();
        let t = open(&mut s, 3);
        s.set_pinned(t[2], true);
        let link = s.open_tab_from(t[2]).unwrap();
        assert_eq!(ids(&s), [t[2], link, t[0], t[1]].map(TabId::get));
        assert!(!s.tab(link).unwrap().is_pinned());
    }

    #[test]
    fn grouped_tabs_stay_side_by_side() {
        let mut s = Session::new();
        let t = open(&mut s, 5);
        let g = s.new_group(t[1]).unwrap();
        assert!(s.add_to_group(t[4], g));
        assert_eq!(ids(&s), [t[0], t[1], t[4], t[2], t[3]].map(TabId::get));
        assert_eq!(s.group_tabs(g), vec![t[1], t[4]]);
        // Out of it: right after it.
        assert!(s.remove_from_group(t[1]));
        assert_eq!(ids(&s), [t[0], t[4], t[1], t[2], t[3]].map(TabId::get));
        assert_eq!(group_of(&s, t[1]), None);
        // Its last tab gone, the group is too.
        assert!(s.remove_from_group(t[4]));
        assert!(s.group(g).is_none());
        assert!(s.groups().is_empty());
    }

    #[test]
    fn a_tab_dropped_inside_a_group_joins_it_and_leaves_it_dropped_away() {
        let mut s = Session::new();
        let t = open(&mut s, 5);
        let g = s.new_group(t[1]).unwrap();
        s.add_to_group(t[2], g);
        // Between t1 and t2: in.
        s.move_tab(t[4], 2);
        assert_eq!(group_of(&s, t[4]), Some(g));
        // At its group's edge: still in.
        s.move_tab(t[4], 3);
        assert_eq!(group_of(&s, t[4]), Some(g));
        // Far away: out.
        s.move_tab(t[4], 4);
        assert_eq!(group_of(&s, t[4]), None);
        // A group's only tab takes its group along.
        let h = s.new_group(t[0]).unwrap();
        s.move_tab(t[0], 4);
        assert_eq!(group_of(&s, t[0]), Some(h));
    }

    #[test]
    fn links_join_their_openers_group() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        let g = s.new_group(t[0]).unwrap();
        let link = s.open_tab_from(t[0]).unwrap();
        assert_eq!(group_of(&s, link), Some(g));
        let other = s.open_tab();
        assert_eq!(group_of(&s, other), None);
    }

    #[test]
    fn pinning_takes_a_tab_out_of_its_group_and_closing_its_tabs_ends_it() {
        let mut s = Session::new();
        let t = open(&mut s, 3);
        let g = s.new_group(t[1]).unwrap();
        s.add_to_group(t[2], g);
        s.set_pinned(t[2], true);
        assert_eq!(group_of(&s, t[2]), None);
        s.close_tab(t[1]);
        assert!(s.groups().is_empty());
    }

    #[test]
    fn collapsing_the_active_tabs_group_shows_a_tab_out_of_it() {
        let mut s = Session::new();
        let t = open(&mut s, 3);
        let g = s.new_group(t[0]).unwrap();
        s.add_to_group(t[1], g);
        s.activate(t[1]);
        assert!(s.set_group_collapsed(g, true));
        assert_eq!(s.active_id(), Some(t[2]));
        assert!(s.is_hidden(t[0]));
        // Ctrl+Tab skips the hidden tabs.
        assert_eq!(s.neighbour(1), Some(t[2]));
        // Shown again, its group opens.
        s.activate(t[0]);
        assert!(!s.group(g).unwrap().collapsed);
        // A group of every tab stays open.
        let mut all = Session::new();
        let a = all.open_tab();
        let ga = all.new_group(a).unwrap();
        assert!(!all.set_group_collapsed(ga, true));
    }

    #[test]
    fn a_new_group_gets_a_colour_no_other_has() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        let a = s.new_group(t[0]).unwrap();
        let b = s.new_group(t[1]).unwrap();
        assert_ne!(s.group(a).unwrap().color, s.group(b).unwrap().color);
        assert!(s.rename_group(b, "  Work "));
        assert_eq!(s.group(b).unwrap().name, "Work");
        assert!(s.ungroup(a));
        assert!(s.group(a).is_none());
    }

    #[test]
    fn pins_and_groups_are_saved_and_restored() {
        let mut s = Session::new();
        let t = open(&mut s, 5);
        let page = |p: &str| WebAddress::parse(&format!("https://x.com/{p}")).unwrap();
        for (i, &id) in t.iter().enumerate() {
            s.tab_mut(id).unwrap().load_started(page(&i.to_string()));
        }
        s.set_pinned(t[0], true);
        let g = s.new_group(t[2]).unwrap();
        s.add_to_group(t[3], g);
        s.rename_group(g, "Work");
        s.set_group_color(g, GroupColor::Orange);
        s.set_group_collapsed(g, true);
        let snap = s.snapshot();
        assert_eq!(snap.pinned, 1);
        assert_eq!(snap.groups.len(), 1);
        assert_eq!(snap.groups[0].tabs, 2..4);
        assert!(snap.groups[0].collapsed);

        let mut restored = Session::new();
        let ids: Vec<TabId> = snap
            .tabs
            .iter()
            .map(|address| {
                let id = restored.open_tab();
                restored.tab_mut(id).unwrap().load_started(address.clone());
                id
            })
            .collect();
        restored.restore_layout(&ids, &snap);
        assert_eq!(restored.snapshot(), snap);
        assert_eq!(restored.groups()[0].name, "Work");
    }

    /// What nested groups must always satisfy; saved and restored, they are
    /// the same.
    fn check(s: &Session) {
        for g in s.groups() {
            assert!(g.parent().is_none_or(|p| s.group(p).is_some()), "{g:?}");
            let range = s.group_range(g.id()).expect("a group without tabs");
            assert!(
                s.tabs()[range].iter().all(|t| s.is_within(t.group, g.id())),
                "{g:?} is not in one piece"
            );
        }
        assert_eq!(s.groups_in_order().len(), s.groups().len());
        let snap = s.snapshot();
        assert_eq!(snap.tabs.len(), s.len(), "every tab has a page");
        let mut restored = Session::new();
        let ids: Vec<TabId> = snap
            .tabs
            .iter()
            .map(|address| {
                let id = restored.open_tab();
                restored.tab_mut(id).unwrap().load_started(address.clone());
                id
            })
            .collect();
        if let Some(active) = snap.active {
            restored.active = Some(ids[active]);
        }
        restored.restore_layout(&ids, &snap);
        assert_eq!(restored.snapshot(), snap);
    }

    /// Seven tabs: 0, A[1, B[2, 3], 4], 5, 6.
    fn nested() -> (Session, Vec<TabId>, GroupId, GroupId) {
        let mut s = Session::new();
        let t = open(&mut s, 7);
        for (i, &id) in t.iter().enumerate() {
            let page = WebAddress::parse(&format!("https://x.com/{i}")).unwrap();
            s.tab_mut(id).unwrap().load_started(page);
        }
        let a = s.new_group(t[1]).unwrap();
        for &id in &t[2..5] {
            s.add_to_group(id, a);
        }
        let b = s.new_subgroup(t[2]).unwrap();
        s.add_to_group(t[3], b);
        assert_eq!(order(&s), t, "nothing had to move");
        check(&s);
        (s, t, a, b)
    }

    #[test]
    fn a_group_holds_the_tabs_of_the_groups_inside_it() {
        let (mut s, t, a, b) = nested();
        assert_eq!(s.group_tabs(a), t[1..5]);
        assert_eq!(s.group_tabs(b), t[2..4]);
        assert_eq!(s.group(b).unwrap().parent(), Some(a));
        let starting = |s: &Session, i| -> Vec<GroupId> {
            s.groups_starting_at(i).iter().map(|g| g.id()).collect()
        };
        assert_eq!(starting(&s, 1), [a]);
        assert_eq!(starting(&s, 2), [b]);
        assert!(starting(&s, 4).is_empty(), "back in A: no second label");
        // No tab right in A: both labels go before B's first tab.
        s.close_tab(t[1]);
        s.close_tab(t[4]);
        check(&s);
        assert_eq!(starting(&s, 1), [a, b]);
        // Its last tabs gone, both are.
        s.close_tab(t[2]);
        s.close_tab(t[3]);
        assert!(s.groups().is_empty());
        assert!(s.new_subgroup(t[0]).is_none(), "in no group");
    }

    #[test]
    fn tabs_leave_nested_groups_one_level_at_a_time() {
        let (mut s, t, a, b) = nested();
        s.remove_from_group(t[2]);
        check(&s);
        assert_eq!(order(&s), [t[0], t[1], t[3], t[2], t[4], t[5], t[6]]);
        assert_eq!(group_of(&s, t[2]), Some(a));
        s.remove_from_group(t[2]);
        check(&s);
        assert_eq!(group_of(&s, t[2]), None);
        // A new group is out of all of them.
        let c = s.new_group(t[3]).unwrap();
        check(&s);
        assert_eq!(s.group(c).unwrap().parent(), None);
        assert!(s.group(b).is_none());
    }

    #[test]
    fn ungrouping_leaves_what_it_had_in_the_group_around() {
        let (mut s, t, a, b) = nested();
        let mut inner = s.clone();
        assert!(inner.ungroup(b));
        check(&inner);
        assert_eq!(group_of(&inner, t[2]), Some(a));
        assert!(s.ungroup(a));
        check(&s);
        assert_eq!(s.group(b).unwrap().parent(), None);
        assert_eq!(group_of(&s, t[1]), None);
        assert_eq!(group_of(&s, t[2]), Some(b));
        assert_eq!(order(&s), t);
    }

    #[test]
    fn groups_move_into_and_out_of_others() {
        let (mut s, t, a, b) = nested();
        let c = s.new_group(t[5]).unwrap();
        s.add_to_group(t[6], c);
        assert!(!s.nest_group(a, b), "inside itself");
        assert!(!s.nest_group(a, a));
        assert!(!s.nest_group(b, a), "already there");
        assert!(s.nest_group(c, b));
        check(&s);
        assert_eq!(s.group_tabs(b), [t[2], t[3], t[5], t[6]]);
        assert_eq!(order(&s)[6], t[4]);
        // Out one level, then another.
        assert!(s.unnest_group(c));
        check(&s);
        assert_eq!(s.group(c).unwrap().parent(), Some(a));
        assert!(s.unnest_group(c));
        check(&s);
        assert_eq!(order(&s), t);
        assert!(!s.unnest_group(c));
        // Leftwards: C before A, into it.
        s.move_tab(t[0], 6);
        assert!(s.nest_group(a, c));
        check(&s);
        assert_eq!(s.group_path(b).len(), 3);
        // A group left with nothing goes.
        let d = s.new_group(t[0]).unwrap();
        let e = s.new_subgroup(t[0]).unwrap();
        assert!(s.unnest_group(e));
        check(&s);
        assert!(s.group(d).is_none());
    }

    #[test]
    fn a_dropped_tab_joins_the_innermost_group_around_it() {
        let (s, t, a, b) = nested();
        let moved = |i: usize, to: usize| {
            let mut s = s.clone();
            s.move_tab(t[i], to);
            check(&s);
            group_of(&s, t[i])
        };
        assert_eq!(moved(6, 3), Some(b), "between B's tabs");
        assert_eq!(moved(6, 2), Some(a), "between A's and B's");
        assert_eq!(moved(6, 4), Some(a));
        assert_eq!(moved(6, 1), None, "at the edge of A");
        assert_eq!(moved(2, 3), Some(b), "still in B");
        assert_eq!(moved(2, 4), Some(a), "out of B, in A");
        assert_eq!(moved(2, 6), None);
        assert_eq!(moved(1, 2), Some(b));
        // Every tab, everywhere: the groups stay in one piece.
        for i in 0..7 {
            for to in 0..7 {
                moved(i, to);
            }
        }
    }

    #[test]
    fn a_nested_groups_only_tab_takes_it_along() {
        let (mut s, t, a, b) = nested();
        s.remove_from_group(t[2]);
        // B[3] moves within A, then out of it.
        s.move_tab(t[3], 3);
        check(&s);
        assert_eq!(group_of(&s, t[3]), Some(b));
        assert_eq!(s.group(b).unwrap().parent(), Some(a));
        s.move_tab(t[3], 6);
        check(&s);
        assert_eq!(group_of(&s, t[3]), Some(b));
        assert_eq!(s.group(b).unwrap().parent(), None);
    }

    #[test]
    fn collapsing_a_group_hides_the_groups_inside_it() {
        let (mut s, t, a, b) = nested();
        s.activate(t[3]);
        assert!(s.set_group_collapsed(b, true));
        assert_eq!(s.active_id(), Some(t[4]), "the nearest out of B");
        assert!(!s.is_group_hidden(b));
        assert!(s.set_group_collapsed(a, true));
        assert_eq!(s.active_id(), Some(t[5]));
        assert!(s.is_group_hidden(b));
        assert!(!s.is_group_hidden(a));
        assert!(s.is_hidden(t[2]) && s.is_hidden(t[4]));
        check(&s);
        // Shown again: every group around it opens.
        s.activate(t[2]);
        assert!(!s.is_hidden(t[2]));
        assert!(s.groups().iter().all(|g| !g.collapsed));
    }

    #[test]
    fn whatever_happens_nested_groups_stay_in_one_piece() {
        let (mut s, ..) = nested();
        let mut seed = 42_u64;
        let mut pick = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let mut deepest = 0;
        for step in 0..3000 {
            let (tab, other) = (s.tabs()[pick(s.len())].id(), s.tabs()[pick(s.len())].id());
            let groups: Vec<GroupId> = s.groups().iter().map(TabGroup::id).collect();
            let group = (!groups.is_empty()).then(|| groups[pick(groups.len())]);
            let into = (!groups.is_empty()).then(|| groups[pick(groups.len())]);
            let what = pick(14);
            match (what, group, into) {
                (0, ..) if s.len() > 5 => {
                    s.close_tab(tab);
                }
                (1, ..) if s.len() < 14 => {
                    let id = s.open_tab_from(tab).unwrap();
                    let page = WebAddress::parse(&format!("https://x.com/n{step}")).unwrap();
                    s.tab_mut(id).unwrap().load_started(page);
                }
                (2, ..) => {
                    s.set_pinned(tab, pick(4) == 0);
                }
                (3, ..) => {
                    s.split(tab, other);
                }
                (4, ..) => {
                    s.unsplit(tab);
                }
                (5, ..) => {
                    s.new_group(tab);
                }
                (6, ..) => {
                    s.new_subgroup(tab);
                }
                (7, ..) => {
                    s.remove_from_group(tab);
                }
                (8, Some(g), _) => {
                    s.add_to_group(tab, g);
                }
                (9, Some(g), Some(into)) => {
                    s.nest_group(g, into);
                }
                (10, Some(g), _) => {
                    s.unnest_group(g);
                }
                (11, Some(g), _) if pick(3) == 0 => {
                    s.ungroup(g);
                }
                (12, Some(g), _) => {
                    s.set_group_collapsed(g, pick(2) == 0);
                }
                _ => {
                    s.move_tab(tab, pick(s.len()));
                }
            }
            check(&s);
            let pinned = s.pinned_count();
            assert!(s.tabs()[pinned..].iter().all(|t| !t.pinned), "step {step}");
            deepest = groups
                .iter()
                .map(|&g| s.group_path(g).len())
                .fold(deepest, usize::max);
        }
        assert!(deepest >= 3, "deep enough to mean something: {deepest}");
    }

    #[test]
    fn saved_groups_that_overlap_are_left_out() {
        let mut s = Session::new();
        let ids = open(&mut s, 4);
        let group = |tabs| SavedGroup {
            name: String::new(),
            color: GroupColor::Blue,
            collapsed: false,
            tabs,
        };
        let snapshot = SessionSnapshot {
            // The second across the first's end, the third around it.
            groups: vec![group(1..3), group(2..4), group(0..4), group(1..3)],
            ..SessionSnapshot::default()
        };
        s.restore_layout(&ids, &snapshot);
        assert_eq!(s.groups().len(), 2);
        assert_eq!(s.group_path(s.groups()[1].id()).len(), 2);
    }

    fn order(s: &Session) -> Vec<TabId> {
        s.tabs().iter().map(Tab::id).collect()
    }

    #[test]
    fn a_split_puts_its_second_tab_right_after_the_first() {
        let mut s = Session::new();
        let t = open(&mut s, 4);
        assert!(s.split(t[0], t[3]));
        assert_eq!(order(&s), vec![t[0], t[3], t[1], t[2]]);
        let split = s.split_of(t[3]).unwrap();
        assert_eq!((split.first, split.second, split.ratio), (t[0], t[3], 500));
        assert_eq!(s.split_of(t[0]), s.split_of(t[3]));
        assert_eq!(s.split_partner(t[0]), Some(t[3]));
        assert!(s.split_of(t[1]).is_none());
        // A tab is in one split at most; not with itself.
        assert!(!s.split(t[1], t[0]));
        assert!(!s.split(t[1], t[1]));
        assert!(s.unsplit(t[3]));
        assert!(s.split_of(t[0]).is_none());
    }

    #[test]
    fn a_split_ends_when_its_tabs_part() {
        let mut s = Session::new();
        let t = open(&mut s, 4);
        // Closed.
        s.split(t[0], t[1]);
        s.close_tab(t[1]);
        assert!(s.split_of(t[0]).is_none());
        // Moved away.
        s.split(t[2], t[3]);
        s.move_tab(t[3], 0);
        assert!(s.split_of(t[2]).is_none());
        // Pinned.
        s.split(t[0], t[2]);
        s.set_pinned(t[0], true);
        assert!(s.split_of(t[2]).is_none());
        // Grouped alone.
        s.split(t[2], t[3]);
        s.new_group(t[3]);
        assert!(s.split_of(t[2]).is_none());
    }

    #[test]
    fn a_splits_links_open_after_it() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        s.split(t[0], t[1]);
        let link = s.open_tab_from(t[0]).unwrap();
        assert_eq!(order(&s), vec![t[0], t[1], link]);
        assert!(s.split_of(t[0]).is_some());
    }

    #[test]
    fn a_splits_ratio_stays_in_bounds() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        s.split(t[0], t[1]);
        s.set_split_ratio(t[1], 2000);
        assert_eq!(s.split_of(t[0]).unwrap().ratio, 900);
        s.set_split_ratio(t[0], 10);
        assert_eq!(s.split_of(t[0]).unwrap().ratio, 100);
    }

    #[test]
    fn splits_are_saved_and_restored() {
        let mut s = Session::new();
        let t = open(&mut s, 4);
        let page = |p: &str| WebAddress::parse(&format!("https://x.com/{p}")).unwrap();
        for (i, &id) in t.iter().enumerate() {
            s.tab_mut(id).unwrap().load_started(page(&i.to_string()));
        }
        s.split(t[2], t[3]);
        s.set_split_ratio(t[2], 300);
        let snap = s.snapshot();
        assert_eq!(
            snap.splits,
            vec![SavedSplit {
                first: 2,
                ratio: 300
            }]
        );

        let mut restored = Session::new();
        let ids: Vec<TabId> = snap
            .tabs
            .iter()
            .map(|address| {
                let id = restored.open_tab();
                restored.tab_mut(id).unwrap().load_started(address.clone());
                id
            })
            .collect();
        restored.restore_layout(&ids, &snap);
        assert_eq!(restored.snapshot(), snap);
    }

    #[test]
    fn closing_a_tab_shown_from_its_opener_returns_to_the_opener() {
        let mut s = Session::new();
        let t = open(&mut s, 3);
        // An extension's window opened from t[0], shown, after t[0].
        let window = s.open_tab_from(t[0]).unwrap();
        s.activate(window);
        s.close_tab(window);
        assert_eq!(s.active_id(), Some(t[0]));
        // Its opener gone: the neighbour, as before.
        let link = s.open_tab_from(t[1]).unwrap();
        s.activate(link);
        s.close_tab(t[1]);
        s.close_tab(link);
        assert_eq!(s.active_id(), Some(t[2]));
    }

    #[test]
    fn an_extensions_window_is_not_saved() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        for (i, &id) in t.iter().enumerate() {
            let page = WebAddress::parse(&format!("https://x.com/{i}")).unwrap();
            s.tab_mut(id).unwrap().load_started(page);
        }
        s.set_transient(t[1]);
        let snap = s.snapshot();
        assert_eq!(snap.tabs.len(), 1);
        assert_eq!(snap.titles.len(), 1);
    }

    #[test]
    fn every_change_of_the_snapshot_changes_the_revision() {
        let mut s = Session::new();
        let t = open(&mut s, 4);
        for (i, &id) in t.iter().enumerate() {
            let page = WebAddress::parse(&format!("https://x.com/{i}")).unwrap();
            s.tab_mut(id).unwrap().load_started(page);
        }
        let mut revision = s.revision();
        let mut changes = |what: &str, s: &mut Session, change: &dyn Fn(&mut Session)| {
            let before = s.snapshot();
            change(s);
            assert_ne!(s.snapshot(), before, "{what}: the snapshot changed");
            assert_ne!(s.revision(), revision, "{what}: so did the revision");
            revision = s.revision();
        };
        let page = WebAddress::parse("https://x.com/new").unwrap();
        changes("open", &mut s, &|s| {
            let id = s.open_tab();
            s.tab_mut(id).unwrap().load_started(page.clone());
        });
        let new = s.active_id().unwrap();
        changes("title", &mut s, &|s| s.tab_mut(new).unwrap().set_title("T"));
        changes("activate", &mut s, &|s| {
            s.activate(t[0]);
        });
        changes("move", &mut s, &|s| {
            s.move_tab(t[0], 2);
        });
        changes("pin", &mut s, &|s| {
            s.set_pinned(t[3], true);
        });
        changes("unpin", &mut s, &|s| {
            s.set_pinned(t[3], false);
        });
        changes("new group", &mut s, &|s| {
            s.new_group(t[1]);
        });
        let group = s.tab(t[1]).unwrap().group().unwrap();
        changes("add to group", &mut s, &|s| {
            s.add_to_group(t[2], group);
        });
        changes("rename group", &mut s, &|s| {
            s.rename_group(group, "G");
        });
        changes("group colour", &mut s, &|s| {
            let other = GroupColor::next([s.group(group).unwrap().color]);
            s.set_group_color(group, other);
        });
        changes("collapse", &mut s, &|s| {
            s.set_group_collapsed(group, true);
        });
        changes("expand", &mut s, &|s| {
            s.set_group_collapsed(group, false);
        });
        changes("subgroup", &mut s, &|s| {
            s.new_subgroup(t[2]);
        });
        let inner = s.tab(t[2]).unwrap().group().unwrap();
        changes("out of the group around", &mut s, &|s| {
            s.unnest_group(inner);
        });
        changes("into a group", &mut s, &|s| {
            s.nest_group(inner, group);
        });
        changes("back in the group around", &mut s, &|s| {
            s.ungroup(inner);
        });
        changes("out of group", &mut s, &|s| {
            s.remove_from_group(t[2]);
        });
        changes("ungroup", &mut s, &|s| {
            s.ungroup(group);
        });
        changes("split", &mut s, &|s| {
            s.split(t[0], t[3]);
        });
        changes("split ratio", &mut s, &|s| {
            s.set_split_ratio(t[0], 300);
        });
        changes("unsplit", &mut s, &|s| {
            s.unsplit(t[0]);
        });
        changes("link", &mut s, &|s| {
            let id = s.open_tab_from(t[0]).unwrap();
            s.tab_mut(id).unwrap().load_started(page.clone());
        });
        changes("transient", &mut s, &|s| s.set_transient(new));
        changes("close", &mut s, &|s| {
            s.close_tab(t[1]);
        });
    }

    #[test]
    fn what_changes_nothing_keeps_the_revision() {
        let mut s = Session::new();
        let t = open(&mut s, 2);
        // The active tab, in a group: activated again, nothing changes.
        s.new_group(t[1]).unwrap();
        let revision = s.revision();
        s.set_split_ratio(t[0], SPLIT_RATIO.1);
        s.move_tab(t[1], 1);
        s.set_pinned(t[0], false);
        s.activate(t[1]);
        s.unsplit(t[0]);
        s.close_tab(TabId::new(42));
        let _ = s.snapshot();
        assert_eq!(s.revision(), revision);
    }
}
