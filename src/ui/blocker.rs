//! The built-in ad blocker's lists: loaded from the cache at start, checked
//! once a day (at start and when the window gets the focus back), off the
//! UI thread; and its policy, kept in step with the settings.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use application::blocker::{follow_settings, update_filters};
use application::ports::AdBlocker;
use domain::Settings;

pub struct BlockerRunner {
    blocker: Arc<dyn AdBlocker>,
    /// A load or download is running.
    busy: Arc<AtomicBool>,
    waker: Arc<dyn Fn() + Send + Sync>,
    /// The window had the focus at the last frame.
    focused: bool,
    /// The lists may be downloaded and the cache written (not in a private
    /// window, which only reads them).
    refresh: bool,
}

impl BlockerRunner {
    /// Loads the cached filters, then downloads the lists if due and
    /// `refresh` allows it, on a thread.
    pub fn start(
        blocker: Arc<dyn AdBlocker>,
        refresh: bool,
        waker: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let runner = Self {
            blocker,
            busy: Arc::default(),
            waker: Arc::new(waker),
            focused: true,
            refresh,
        };
        runner.spawn(true);
        runner
    }

    fn spawn(&self, load_cache: bool) {
        if self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let (blocker, busy, waker) = (self.blocker.clone(), self.busy.clone(), self.waker.clone());
        let refresh = self.refresh;
        std::thread::spawn(move || {
            update_filters(blocker.as_ref(), load_cache, refresh, &|| waker());
            busy.store(false, Ordering::Release);
        });
    }

    /// When the lists of the filters in use were downloaded.
    pub fn filters_updated(&self) -> Option<SystemTime> {
        self.blocker.filters_updated()
    }

    /// Call each frame: checks the lists when the window gets the focus
    /// back, hands the settings' changes (here or synced) to the hooks.
    pub fn follow(&mut self, ctx: &egui::Context, settings: &Settings) {
        let focused = ctx.input(|i| i.focused);
        if self.refresh && focused && !self.focused && self.blocker.lists_due() {
            self.spawn(false);
        }
        self.focused = focused;
        self.follow_settings(settings);
    }

    /// Hands the settings' changes to the hooks.
    pub fn follow_settings(&self, settings: &Settings) {
        follow_settings(self.blocker.as_ref(), settings);
    }
}
