//! Opening, closing, ordering, grouping and splitting tabs.

use domain::{GroupColor, GroupId, TabId, WebAddress};

use super::Browser;
use super::tab_lifecycle::is_extension_page;
use crate::BrowserError;
use crate::ports::WebEngine;

/// How many closed tabs can be reopened.
const CLOSED_TABS: usize = 25;

impl<E: WebEngine> Browser<E> {
    /// Opens a tab for a link of `opener`'s page, next to it, shown if
    /// `shown` (else `opener` stays shown). Without `opener` (or when it is
    /// closed), a tab after the last one, shown.
    pub fn open_link_tab(
        &mut self,
        opener: Option<TabId>,
        address: WebAddress,
        shown: bool,
    ) -> Result<TabId, BrowserError> {
        let Some(id) = opener.and_then(|o| self.session.open_tab_from(o)) else {
            return self.open_tab_in(Some(address), self.active_is_private());
        };
        let opened = if self.session.tab(id).is_some_and(|t| t.is_private()) {
            self.engine.open_private_view(id, &address)
        } else {
            self.engine.open_view(id, &address)
        };
        if let Err(e) = opened {
            self.session.close_tab(id);
            return Err(e.into());
        }
        if shown {
            self.activate(id);
        }
        Ok(id)
    }

    /// Moves tab `id` to index `to` of the tab strip.
    pub fn move_tab(&mut self, id: TabId, to: usize) {
        self.session.move_tab(id, to);
    }

    /// Pins tab `id` (first, small, out of its group) or unpins it.
    pub fn set_pinned(&mut self, id: TabId, pinned: bool) {
        self.session.set_pinned(id, pinned);
    }

    /// Puts tab `id` in a new group of its own.
    pub fn new_group(&mut self, id: TabId) -> Option<GroupId> {
        self.session.new_group(id)
    }

    /// Puts tab `id` in a new group inside its own.
    pub fn new_subgroup(&mut self, id: TabId) -> Option<GroupId> {
        self.session.new_subgroup(id)
    }

    /// Moves `group` and all it has to the end of the group `into`.
    pub fn nest_group(&mut self, group: GroupId, into: GroupId) {
        self.session.nest_group(group, into);
    }

    /// Takes `group` out of the group it is in.
    pub fn unnest_group(&mut self, group: GroupId) {
        self.session.unnest_group(group);
    }

    /// Moves tab `id` to the end of `group`.
    pub fn add_to_group(&mut self, id: TabId, group: GroupId) {
        self.session.add_to_group(id, group);
    }

    /// Leaves tab `id` out of the saved session (an extension's window).
    pub fn keep_out_of_session(&mut self, id: TabId) {
        self.session.set_transient(id);
    }

    /// Takes tab `id` out of its group (into the one around it, if any).
    pub fn remove_from_group(&mut self, id: TabId) {
        self.session.remove_from_group(id);
    }

    /// Shows tab `id` beside the active one (a split view), and activates
    /// it. Nothing when the engine shows one page at a time.
    pub fn split_with_active(&mut self, id: TabId) {
        if !self.engine.can_split() {
            return;
        }
        if let Some(active) = self.session.active_id()
            && self.session.split(active, id)
        {
            self.activate(id);
        }
    }

    /// Opens a new tab beside the active one, in a split view with it.
    pub fn split_with_new_tab(&mut self) -> Result<(), BrowserError> {
        let Some(active) = self.session.active_id() else {
            return Ok(());
        };
        if !self.engine.can_split() || self.session.split_of(active).is_some() {
            return Ok(());
        }
        let private = self.session.tab(active).is_some_and(|t| t.is_private());
        let id = self.open_tab_in(None, private)?;
        self.session.split(active, id);
        Ok(())
    }

    /// Shows the tabs of `id`'s split one at a time again.
    pub fn unsplit(&mut self, id: TabId) {
        self.session.unsplit(id);
    }

    /// The first tab's share of the width of `id`'s split, per thousand.
    pub fn set_split_ratio(&mut self, id: TabId, ratio: u16) {
        self.session.set_split_ratio(id, ratio);
    }

    /// Whether the engine can show two pages side by side.
    pub fn can_split(&self) -> bool {
        self.engine.can_split()
    }

    /// Takes all the tabs of `group` out of it.
    pub fn ungroup(&mut self, group: GroupId) {
        self.session.ungroup(group);
    }

    pub fn rename_group(&mut self, group: GroupId, name: &str) {
        self.session.rename_group(group, name);
    }

    pub fn set_group_color(&mut self, group: GroupId, color: GroupColor) {
        self.session.set_group_color(group, color);
    }

    /// Collapses or expands `group`; collapsed with the active tab, another
    /// one is shown.
    pub fn set_group_collapsed(&mut self, group: GroupId, collapsed: bool) {
        let before = self.session.active_id();
        self.session.set_group_collapsed(group, collapsed);
        if self.session.active_id() != before {
            self.show(self.session.active_id());
        }
    }

    /// Closes every tab of `group`, and of the groups inside it.
    pub fn close_group(&mut self, group: GroupId) {
        let ids = self.session.group_tabs(group);
        self.close_tabs(&ids);
    }

    /// Opens a tab on `address` (the home page when `None`) and shows it.
    pub fn open_tab(&mut self, address: Option<WebAddress>) -> Result<TabId, BrowserError> {
        self.open_tab_in(address, false)
    }

    /// [`Self::open_tab`], private or not: a private tab's pages stay out of
    /// the history, the saved session and sync.
    pub fn open_tab_in(
        &mut self,
        address: Option<WebAddress>,
        private: bool,
    ) -> Result<TabId, BrowserError> {
        let address = address.unwrap_or_else(|| self.settings.home_page.clone());
        let id = if private {
            self.session.open_private_tab()
        } else {
            self.session.open_tab()
        };
        let opened = if private {
            self.engine.open_private_view(id, &address)
        } else {
            self.engine.open_view(id, &address)
        };
        if let Err(e) = opened {
            self.session.close_tab(id);
            return Err(e.into());
        }
        self.engine.show(Some(id));
        Ok(id)
    }

    pub fn close_tab(&mut self, id: TabId) {
        self.close_tabs(&[id]);
    }

    /// Moves tab `id`'s page to a window of its own, which `open` makes,
    /// and closes the tab. Not the last tab, nor one without a page.
    /// Whether it moved.
    pub fn detach_tab<Er>(
        &mut self,
        id: TabId,
        open: impl FnOnce(&WebAddress) -> Result<(), Er>,
    ) -> Result<bool, Er> {
        if self.session.len() < 2 {
            return Ok(false);
        }
        let Some(address) = self.session.tab(id).and_then(|t| t.address()).cloned() else {
            return Ok(false);
        };
        open(&address)?;
        self.close_tab(id);
        Ok(true)
    }

    /// Closes `ids`, then shows the tab active after them: once, so that a
    /// sleeping tab of the batch is not woken just before it closes.
    fn close_tabs(&mut self, ids: &[TabId]) {
        let mut closed = false;
        for &id in ids {
            closed |= self.close_without_showing(id);
        }
        if closed {
            self.show(self.session.active_id());
        }
    }

    /// Returns whether `id` was open.
    fn close_without_showing(&mut self, id: TabId) -> bool {
        // Not a private one (it would come back in the open), nor an
        // extension's window (it would come back as a tab).
        let index = self.session.tabs().iter().position(|t| t.id() == id);
        if let (Some(index), Some(tab)) = (index, self.session.tab(id))
            && !tab.is_private()
            && !tab.is_transient()
            && let Some(address) = tab.address()
            && !is_extension_page(address)
        {
            if self.closed.len() == CLOSED_TABS {
                self.closed.remove(0);
            }
            self.closed.push((address.clone(), index));
        }
        self.typed_usernames.remove(&id);
        self.crashed.remove(&id);
        self.last_seen.remove(&id);
        if self
            .pending_credential
            .as_ref()
            .is_some_and(|p| p.tab == id)
        {
            self.pending_credential = None;
        }
        if !self.session.close_tab(id) {
            return false;
        }
        self.engine.close_view(id);
        true
    }

    /// Whether a closed tab can be reopened.
    pub fn can_reopen_closed_tab(&self) -> bool {
        !self.closed.is_empty()
    }

    /// Reopens the last tab closed where it was, shown (Ctrl+Shift+T).
    pub fn reopen_closed_tab(&mut self) -> Result<Option<TabId>, BrowserError> {
        let Some((address, index)) = self.closed.pop() else {
            return Ok(None);
        };
        let id = self.open_tab(Some(address))?;
        self.session.move_tab(id, index);
        Ok(Some(id))
    }

    pub fn close_active_tab(&mut self) {
        if let Some(id) = self.session.active_id() {
            self.close_tab(id);
        }
    }

    /// Closes every private tab; returns their ids.
    pub fn close_private_tabs(&mut self) -> Vec<TabId> {
        let ids: Vec<TabId> = self
            .session
            .tabs()
            .iter()
            .filter(|t| t.is_private())
            .map(|t| t.id())
            .collect();
        self.close_tabs(&ids);
        ids
    }

    /// Whether the active tab is private: the tabs it opens are too.
    pub(super) fn active_is_private(&self) -> bool {
        self.session.active().is_some_and(|t| t.is_private())
    }

    pub fn activate(&mut self, id: TabId) {
        if self.session.activate(id) {
            self.show(Some(id));
        }
    }

    /// Activates the tab `offset` places away from the active one.
    pub fn cycle_tabs(&mut self, offset: isize) {
        if let Some(id) = self.session.neighbour(offset) {
            self.activate(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn open_tab_loads_the_home_page_and_shows_it() {
        let mut b = browser();
        let id = b.open_tab(None).unwrap();
        assert_eq!(
            take_calls(&mut b),
            vec![
                Call::Open(id.get(), "https://duckduckgo.com/".into()),
                Call::Show(Some(id.get())),
            ]
        );
        assert_eq!(b.session().active_id(), Some(id));
    }

    #[test]
    fn a_tab_is_detached_unless_it_is_the_last_one() {
        let mut b = browser();
        let first = b.open_tab(None).unwrap();
        finish(&mut b, first, "https://a.com/");
        let opened = std::cell::RefCell::new(Vec::new());
        let open = |a: &WebAddress| -> Result<(), ()> {
            opened.borrow_mut().push(a.to_string());
            Ok(())
        };
        assert_eq!(b.detach_tab(first, open), Ok(false), "the last tab");
        let second = b.open_tab(None).unwrap();
        finish(&mut b, second, "https://b.com/");
        assert_eq!(b.detach_tab(second, open), Ok(true));
        assert_eq!(*opened.borrow(), ["https://b.com/"]);
        assert!(b.session().tab(second).is_none(), "closed here");
        let third = b.open_tab(None).unwrap();
        assert_eq!(b.detach_tab(third, open), Ok(false), "no page yet");
        finish(&mut b, third, "https://c.com/");
        assert_eq!(b.detach_tab(third, |_| Err("no window")), Err("no window"));
        assert!(b.session().tab(third).is_some(), "kept when it failed");
    }

    #[test]
    fn a_failed_open_leaves_no_tab() {
        let mut b = browser();
        b.engine_mut().fail_open = true;
        assert!(b.open_tab(None).is_err());
        assert!(b.session().is_empty());
    }

    #[test]
    fn closing_shows_the_next_active_tab() {
        let mut b = browser();
        let first = b.open_tab(None).unwrap();
        let second = b.open_tab(None).unwrap();
        take_calls(&mut b);
        b.close_tab(second);
        assert_eq!(
            take_calls(&mut b),
            vec![Call::Close(second.get()), Call::Show(Some(first.get()))]
        );
        b.close_active_tab();
        assert!(b.session().is_empty());
    }

    #[test]
    fn links_open_in_a_tab_next_to_their_page_shown() {
        let mut b = browser();
        let page = b.open_tab(None).unwrap();
        let last = b.open_tab(None).unwrap();
        b.activate(page);
        take_calls(&mut b);
        b.handle(EngineEvent::NewTabRequested {
            opener: Some(page),
            address: addr("https://link.com/"),
            background: false,
        })
        .unwrap();
        let tabs: Vec<TabId> = b.session().tabs().iter().map(|t| t.id()).collect();
        assert_eq!(tabs.len(), 3);
        let link = tabs[1];
        assert_eq!(tabs, vec![page, link, last]);
        assert_eq!(b.session().active_id(), Some(link));
        assert_eq!(
            take_calls(&mut b),
            vec![
                Call::Open(link.get(), "https://link.com/".into()),
                Call::Show(Some(link.get())),
            ]
        );
    }

    #[test]
    fn links_middle_clicked_or_from_the_menu_open_behind() {
        let mut b = browser();
        let page = b.open_tab(None).unwrap();
        let other = b.open_tab(None).unwrap();
        b.activate(page);
        let report = |b: &mut Browser<_>, tab: TabId, link: Option<&str>| {
            b.handle(EngineEvent::PageReport {
                from: crate::ports::PageSource::Tab(tab),
                report: crate::ports::PageReport::BackgroundLink(link.map(addr)),
            })
            .unwrap();
        };
        let open = |b: &mut Browser<_>, url: &str| {
            b.handle(EngineEvent::NewTabRequested {
                opener: Some(page),
                address: addr(url),
                background: false,
            })
            .unwrap();
            b.session().active_id()
        };
        // The link asked behind: the page stays shown, once.
        report(&mut b, page, Some("https://a.com/"));
        assert_eq!(open(&mut b, "https://a.com/"), Some(page));
        assert_ne!(open(&mut b, "https://a.com/"), Some(page));
        b.activate(page);
        // Another address (a script's window), another tab's link, or
        // forgotten: shown.
        report(&mut b, page, Some("https://a.com/"));
        assert_ne!(open(&mut b, "https://b.com/"), Some(page));
        b.activate(page);
        report(&mut b, other, Some("https://a.com/"));
        assert_ne!(open(&mut b, "https://a.com/"), Some(page));
        b.activate(page);
        report(&mut b, page, Some("https://a.com/"));
        report(&mut b, page, None);
        assert_ne!(open(&mut b, "https://a.com/"), Some(page));
        b.activate(page);
        // The engine knows it is behind.
        b.handle(EngineEvent::NewTabRequested {
            opener: Some(page),
            address: addr("https://c.com/"),
            background: true,
        })
        .unwrap();
        assert_eq!(b.session().active_id(), Some(page));
    }

    #[test]
    fn closed_tabs_reopen_where_they_were_last_first() {
        let mut b = browser();
        let a = b.open_tab(None).unwrap();
        finish(&mut b, a, "https://a.com/");
        let m = b.open_tab(None).unwrap();
        finish(&mut b, m, "https://m.com/");
        let z = b.open_tab(None).unwrap();
        finish(&mut b, z, "https://z.com/");
        b.close_tab(m);
        b.close_tab(a);
        let private = b.open_tab_in(Some(addr("https://p.com/")), true).unwrap();
        finish(&mut b, private, "https://p.com/");
        b.close_tab(private);
        let addresses = |b: &Browser<_>| -> Vec<String> {
            b.session()
                .tabs()
                .iter()
                .map(|t| t.address().unwrap().to_string())
                .collect()
        };
        // The private one is not kept.
        let first = b.reopen_closed_tab().unwrap().unwrap();
        assert_eq!(b.session().active_id(), Some(first));
        finish(&mut b, first, "https://a.com/");
        assert_eq!(addresses(&b), ["https://a.com/", "https://z.com/"]);
        let second = b.reopen_closed_tab().unwrap().unwrap();
        finish(&mut b, second, "https://m.com/");
        assert_eq!(
            addresses(&b),
            ["https://a.com/", "https://m.com/", "https://z.com/"]
        );
        assert!(!b.can_reopen_closed_tab());
        assert_eq!(b.reopen_closed_tab().unwrap(), None);
    }

    #[test]
    fn closing_a_group_wakes_none_of_its_sleeping_tabs() {
        let mut b = browser();
        let kept = b.open_tab(None).unwrap();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        let group = b.new_group(t1).unwrap();
        b.add_to_group(t2, group);
        for (t, url) in [(t1, "https://a.com/"), (t2, "https://b.com/")] {
            finish(&mut b, t, url);
        }
        b.activate(kept);
        b.discard_idle(1, 0, &[]);
        assert!(b.session().tab(t2).unwrap().is_discarded());
        // Closing t1 first makes t2 (asleep) the active tab for a moment.
        b.activate(t1);
        take_calls(&mut b);
        b.close_group(group);
        let calls = take_calls(&mut b);
        assert!(
            !calls.iter().any(|c| matches!(c, Call::Open(..))),
            "{calls:?}"
        );
        assert_eq!(calls.last(), Some(&Call::Show(Some(kept.get()))));
        assert_eq!(b.session().len(), 1);
    }

    #[test]
    fn a_closed_tab_leaves_nothing_behind() {
        let (_, mut b, id) = signed_in_browser();
        b.offer_credential(id, "me", "pw");
        assert!(b.pending_credential().is_some());
        b.handle(EngineEvent::PageCrashed {
            tab: id,
            all: false,
        })
        .unwrap();
        b.close_tab(id);
        assert!(b.pending_credential().is_none());
        assert!(!b.is_crashed(id));

        // An extension's window does not come back as a tab.
        let popup = b.open_tab(Some(addr("https://x.com/"))).unwrap();
        finish(&mut b, popup, "https://x.com/");
        b.keep_out_of_session(popup);
        b.close_tab(popup);
        let ext = b.open_tab(None).unwrap();
        finish(&mut b, ext, "bu-ext://abc/popup.html");
        b.close_tab(ext);
        let reopened = b.reopen_closed_tab().unwrap().unwrap();
        finish(&mut b, reopened, "https://a.com/login");
        assert_eq!(
            b.session().tab(reopened).unwrap().address(),
            Some(&addr("https://a.com/login"))
        );
        assert!(!b.can_reopen_closed_tab());
    }

    #[test]
    fn new_window_requests_without_opener_open_a_shown_tab() {
        let mut b = browser();
        b.open_tab(None).unwrap();
        let id = b
            .open_link_tab(None, addr("https://popup.com/"), false)
            .unwrap();
        assert_eq!(b.session().len(), 2);
        assert_eq!(b.session().active_id(), Some(id));
    }

    #[test]
    fn tabs_are_moved_and_saved_in_their_new_order() {
        let store = Store::default();
        let mut b = browser_with(&store);
        let a = b.open_tab(None).unwrap();
        finish(&mut b, a, "https://a.com/");
        let c = b.open_tab(None).unwrap();
        finish(&mut b, c, "https://c.com/");
        b.move_tab(c, 0);
        b.persist().unwrap();
        let saved = store.session.lock().unwrap().clone().unwrap();
        assert_eq!(
            saved.tabs,
            vec![addr("https://c.com/"), addr("https://a.com/")]
        );
    }

    #[test]
    fn clicking_the_other_pane_of_a_split_activates_its_tab() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        let t3 = b.open_tab(None).unwrap();
        b.activate(t1);
        b.split_with_active(t2);
        assert_eq!(b.session().active_id(), Some(t2));
        assert_eq!(b.session().split_partner(t1), Some(t2));

        b.handle(EngineEvent::PageFocused { tab: t1 }).unwrap();
        assert_eq!(b.session().active_id(), Some(t1));
        // Not in the split: focusing it changes nothing.
        b.handle(EngineEvent::PageFocused { tab: t3 }).unwrap();
        assert_eq!(b.session().active_id(), Some(t1));
    }

    #[test]
    fn a_new_tab_opens_beside_the_active_one() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        b.open_tab(None).unwrap();
        b.activate(t1);
        b.split_with_new_tab().unwrap();
        let new = b.session().active_id().unwrap();
        assert_ne!(new, t1);
        assert_eq!(b.session().split_partner(t1), Some(new));
        assert_eq!(b.session().tabs()[1].id(), new);
        b.unsplit(new);
        assert!(b.session().split_of(t1).is_none());
    }
}
