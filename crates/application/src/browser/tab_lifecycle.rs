//! Tabs going to sleep, waking, crashing and reloading.

use domain::{TabId, Timestamp, WebAddress};

use super::Browser;
use crate::BrowserError;
use crate::ports::{Viewport, WebEngine};

impl<E: WebEngine> Browser<E> {
    /// See [`WebEngine::show_panes`]: the active tab has the keyboard.
    pub fn show_panes(&mut self, panes: &[(TabId, Viewport)]) {
        for &(id, _) in panes {
            if let Err(e) = self.wake(id) {
                log::warn!("waking tab {id}: {e}");
            }
        }
        if let Some(active) = self.session.active_id() {
            self.engine.show_panes(panes, active);
        }
    }

    /// Loads `address` in `tab` (an extension's `tabs.update`, the address
    /// bar), waking it first if it sleeps or crashed.
    pub fn load_in_tab(&mut self, tab: TabId, address: &WebAddress) -> Result<(), BrowserError> {
        // Asked for a page: a crashed one gets another go.
        self.crashed.remove(&tab);
        if self.session.tab(tab).is_some_and(|t| t.is_discarded()) {
            if let Some(t) = self.session.tab_mut(tab) {
                t.restore(address.clone(), "");
            }
            return self.wake(tab);
        }
        Ok(self.engine.navigate(tab, address)?)
    }

    /// Whether a tab shown still sleeps (its waking waits on the engine):
    /// [`Self::show_panes`] wakes it on a later frame.
    pub fn waking(&self) -> bool {
        let active = self.session.active_id();
        let partner = active.and_then(|a| self.session.split_partner(a));
        [active, partner].into_iter().flatten().any(|id| {
            !self.crashed.contains(&id) && self.session.tab(id).is_some_and(|t| t.is_discarded())
        })
    }

    /// Whether `tab`'s page crashed (it has none until reloaded).
    pub fn is_crashed(&self, tab: TabId) -> bool {
        self.crashed.contains(&tab)
    }

    /// Reloads `tab` (an extension's `tabs.reload`); asleep or crashed, it
    /// wakes.
    pub fn reload_tab(&mut self, tab: TabId) {
        self.crashed.remove(&tab);
        if self.session.tab(tab).is_some_and(|t| t.is_discarded()) {
            if let Err(e) = self.wake(tab) {
                log::warn!("waking tab {tab}: {e}");
            }
        } else {
            self.engine.reload(tab);
        }
    }

    /// Shows `tab`, waking it first if it sleeps.
    pub(super) fn show(&mut self, tab: Option<TabId>) {
        if let Some(id) = tab {
            // Seen now: its idle time counts again from the next look.
            self.last_seen.remove(&id);
            // Shown again by the user: a crashed page gets another go.
            self.crashed.remove(&id);
            if let Err(e) = self.wake(id) {
                log::warn!("waking tab {id}: {e}");
            }
        }
        self.engine.show(tab);
    }

    /// Loads the page of `id` again if it sleeps (a new view). Not while
    /// the engine can't make one: it stays asleep, see [`Self::waking`].
    pub(super) fn wake(&mut self, id: TabId) -> Result<(), BrowserError> {
        let Some(tab) = self
            .session
            .tab(id)
            .filter(|t| t.is_discarded() && !self.crashed.contains(&id))
        else {
            return Ok(());
        };
        if !self.engine.can_open_view() {
            log::debug!("tab {id} wakes later: the engine is busy");
            return Ok(());
        }
        let private = tab.is_private();
        let address = tab
            .address()
            .cloned()
            .unwrap_or_else(|| self.settings.home_page.clone());
        if private {
            self.engine.open_private_view(id, &address)?;
        } else {
            self.engine.open_view(id, &address)?;
        }
        if let Some(tab) = self.session.tab_mut(id) {
            tab.wake();
        }
        Ok(())
    }

    /// The video of `tab`'s page, at `address`, is at `seconds`.
    pub fn media_position(&mut self, tab: TabId, address: WebAddress, seconds: u32) {
        self.media_positions.insert(tab, (address, seconds));
    }

    /// Puts to sleep the tabs not seen for `idle` seconds at `now`: their
    /// views close, their address and title stay, they load again once
    /// shown. The tabs shown (the active one, its split partner), those
    /// loading, without a page, of an extension, and those in `keep` (playing
    /// sound) stay awake. Returns the tabs put to sleep.
    pub fn discard_idle(&mut self, now: Timestamp, idle: u64, keep: &[TabId]) -> Vec<TabId> {
        let active = self.session.active_id();
        let partner = active.and_then(|a| self.session.split_partner(a));
        let open: Vec<TabId> = self.session.tabs().iter().map(domain::Tab::id).collect();
        self.last_seen.retain(|id, _| open.contains(id));
        self.media_positions.retain(|id, _| open.contains(id));
        let mut asleep = Vec::new();
        for tab in self.session.tabs() {
            let id = tab.id();
            let seen = self.last_seen.entry(id).or_insert(now);
            if Some(id) == active || Some(id) == partner {
                *seen = now;
                continue;
            }
            if tab.is_discarded()
                || tab.is_loading()
                || tab.address().is_none()
                || tab.address().is_some_and(is_extension_page)
                || keep.contains(&id)
                || now.saturating_sub(*seen) < idle
            {
                continue;
            }
            asleep.push(id);
        }
        for &id in &asleep {
            self.engine.close_view(id);
            let position = self.media_positions.remove(&id);
            if let Some(tab) = self.session.tab_mut(id) {
                // A video starts again where it was.
                match position.and_then(|(at, s)| resume_at(tab.address()?, &at, s)) {
                    Some(address) => tab.discard_at(address),
                    None => tab.discard(),
                }
            }
        }
        asleep
    }
}

/// `address` (a YouTube video) at `seconds`, if `reported` is the same
/// video.
fn resume_at(address: &WebAddress, reported: &WebAddress, seconds: u32) -> Option<WebAddress> {
    let video = youtube_video(address)?;
    (youtube_video(reported)? == video && seconds > 0)
        .then(|| address.with_query_value("t", &format!("{seconds}s")))
}

/// The video a YouTube watch page plays.
fn youtube_video(address: &WebAddress) -> Option<String> {
    let host = address.host()?;
    let youtube = host == "youtube.com" || host.ends_with(".youtube.com");
    (youtube && address.path() == "/watch")
        .then(|| address.query_value("v"))
        .flatten()
}

/// An extension's own page (its window: a passkey prompt...).
pub(super) fn is_extension_page(address: &WebAddress) -> bool {
    address.as_str().starts_with("bu-ext:")
        || address
            .host()
            .is_some_and(|h| h.starts_with("bu-ext.") || h.ends_with(".bu-ext.invalid"))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn tabs_left_unseen_a_while_go_to_sleep() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        let t3 = b.open_tab(None).unwrap();
        let t4 = b.open_tab(None).unwrap();
        for (t, url) in [
            (t1, "https://a.com/"),
            (t2, "https://b.com/"),
            (t3, "https://c.com/"),
            (t4, "https://d.com/"),
        ] {
            finish(&mut b, t, url);
        }
        b.activate(t1);
        b.split_with_active(t2);
        b.activate(t1);
        take_calls(&mut b);
        // The first look starts counting.
        assert!(b.discard_idle(1_000, 60, &[]).is_empty());
        // Not long enough.
        assert!(b.discard_idle(1_030, 60, &[]).is_empty());
        // The active tab and its split partner stay; t4 plays sound.
        assert_eq!(b.discard_idle(1_100, 60, &[t4]), vec![t3]);
        assert_eq!(take_calls(&mut b), vec![Call::Close(t3.get())]);
        assert!(b.session().tab(t3).unwrap().is_discarded());
        // Shown again: it wakes, and counts from then on.
        b.activate(t3);
        assert!(take_calls(&mut b).contains(&Call::Open(t3.get(), "https://c.com/".into())));
        b.activate(t1);
        assert!(b.discard_idle(1_120, 60, &[t4]).is_empty());
    }

    #[test]
    fn a_tab_shown_while_the_engine_is_busy_wakes_on_a_later_frame() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        finish(&mut b, t1, "https://a.com/");
        finish(&mut b, t2, "https://b.com/");
        b.activate(t1);
        b.session.tab_mut(t2).unwrap().discard();
        b.engine.close_view(t2);
        take_calls(&mut b);
        // Shown from inside a wait of the engine's: no view made there.
        b.engine.busy = true;
        b.activate(t2);
        assert!(
            !take_calls(&mut b)
                .iter()
                .any(|c| matches!(c, Call::Open(..)))
        );
        assert!(b.waking());
        // The next frame, out of it: it wakes.
        b.engine.busy = false;
        b.show_panes(&[(t2, Viewport::default())]);
        assert!(take_calls(&mut b).contains(&Call::Open(t2.get(), "https://b.com/".into())));
        assert!(!b.waking());
    }

    #[test]
    fn a_video_put_to_sleep_starts_again_where_it_was() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        let t3 = b.open_tab(None).unwrap();
        finish(&mut b, t1, "https://a.com/");
        finish(&mut b, t2, "https://www.youtube.com/watch?v=abc&t=10s");
        finish(&mut b, t3, "https://www.youtube.com/watch?v=xyz");
        b.activate(t1);
        let at = |s: &str| WebAddress::parse(s).unwrap();
        b.media_position(t2, at("https://www.youtube.com/watch?v=abc"), 754);
        // Another video than the one shown now: not applied.
        b.media_position(t3, at("https://www.youtube.com/watch?v=old"), 30);
        b.discard_idle(1_000, 60, &[]);
        b.discard_idle(1_100, 60, &[]);
        assert_eq!(
            b.session().tab(t2).unwrap().address().unwrap().as_str(),
            "https://www.youtube.com/watch?v=abc&t=754s"
        );
        assert_eq!(b.session().tab(t2).unwrap().history().len(), 1);
        assert_eq!(
            b.session().tab(t3).unwrap().address().unwrap().as_str(),
            "https://www.youtube.com/watch?v=xyz"
        );
        take_calls(&mut b);
        b.activate(t2);
        assert!(take_calls(&mut b).contains(&Call::Open(
            t2.get(),
            "https://www.youtube.com/watch?v=abc&t=754s".into()
        )));
    }

    #[test]
    fn a_crashed_page_waits_to_be_reloaded() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        finish(&mut b, t1, "https://a.com/");
        take_calls(&mut b);
        b.handle(EngineEvent::PageCrashed {
            tab: t1,
            all: false,
        })
        .unwrap();
        assert!(b.is_crashed(t1));
        assert_eq!(take_calls(&mut b), vec![Call::Close(t1.get())]);
        // Not loaded again behind the user's back (it could crash again).
        let viewport = Viewport::default();
        b.show_panes(&[(t1, viewport)]);
        assert!(
            !take_calls(&mut b)
                .iter()
                .any(|c| matches!(c, Call::Open(..)))
        );
        // Reloaded: a new view.
        b.reload();
        assert!(!b.is_crashed(t1));
        assert!(take_calls(&mut b).contains(&Call::Open(t1.get(), "https://a.com/".into())));
    }

    #[test]
    fn typing_an_address_in_a_crashed_or_sleeping_tab_loads_it() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        finish(&mut b, t1, "https://a.com/");
        b.handle(EngineEvent::PageCrashed {
            tab: t1,
            all: false,
        })
        .unwrap();
        take_calls(&mut b);
        b.submit_omnibox("https://b.com/").unwrap();
        assert!(!b.is_crashed(t1));
        assert_eq!(
            take_calls(&mut b),
            vec![Call::Open(t1.get(), "https://b.com/".into())]
        );
        assert!(!b.session().tab(t1).unwrap().is_discarded());

        // Asleep: woken on the new address.
        b.session.tab_mut(t1).unwrap().discard();
        b.engine.close_view(t1);
        take_calls(&mut b);
        b.submit_omnibox("https://c.com/").unwrap();
        assert_eq!(
            take_calls(&mut b),
            vec![Call::Open(t1.get(), "https://c.com/".into())]
        );
    }

    #[test]
    fn the_engine_crashing_restarts_the_page_shown_only() {
        let mut b = browser();
        let t1 = b.open_tab(None).unwrap();
        let t2 = b.open_tab(None).unwrap();
        finish(&mut b, t1, "https://a.com/");
        finish(&mut b, t2, "https://b.com/");
        take_calls(&mut b);
        b.handle(EngineEvent::PageCrashed { tab: t1, all: true })
            .unwrap();
        let calls = take_calls(&mut b);
        assert!(calls.contains(&Call::Close(t1.get())));
        assert!(calls.contains(&Call::Close(t2.get())));
        assert!(calls.contains(&Call::Open(t2.get(), "https://b.com/".into())));
        assert!(!calls.iter().any(|c| matches!(c, Call::Open(1, _))));
        assert!(b.session().tab(t1).unwrap().is_discarded());
    }
}
