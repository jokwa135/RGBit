//! Lightweight USB HID hot-plug watcher with 1-cycle debounce and clean shutdown.
//! Enumerates HID descriptors without opening device handles so active drivers are never disturbed.

use anyhow::Result;
use hidapi::HidApi;
use parking_lot::{Condvar, Mutex};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(2500);
const MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UsbDeviceKey {
    pub vid: u16,
    pub pid: u16,
    pub serial: String,
}

#[cfg(test)]
impl UsbDeviceKey {
    pub fn new(vid: u16, pid: u16, serial: impl Into<String>) -> Self {
        Self {
            vid,
            pid,
            serial: serial.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotPlugDiff {
    pub added: Vec<UsbDeviceKey>,
    pub removed: Vec<UsbDeviceKey>,
}

impl HotPlugDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// Compute sorted additions and removals between two USB HID device snapshots.
pub fn diff_snapshots(
    prev: &BTreeSet<UsbDeviceKey>,
    next: &BTreeSet<UsbDeviceKey>,
) -> HotPlugDiff {
    let added = next.difference(prev).cloned().collect();
    let removed = prev.difference(next).cloned().collect();
    HotPlugDiff { added, removed }
}

/// Enumerate currently attached USB HID devices without opening any device handles.
/// Ignores virtual/zero VID or PID entries and collapses multi-interface descriptors into unique keys.
pub fn snapshot_hid_devices() -> Result<BTreeSet<UsbDeviceKey>> {
    let api = HidApi::new()?;
    let mut keys = BTreeSet::new();
    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        if vid == 0 || pid == 0 {
            continue;
        }
        let serial = info
            .serial_number()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        keys.insert(UsbDeviceKey { vid, pid, serial });
    }
    Ok(keys)
}

/// Pure 1-cycle debounce tracker so multi-interface USB enumeration settles before firing.
#[derive(Clone, Debug)]
pub struct DebounceTracker {
    committed: BTreeSet<UsbDeviceKey>,
    pending: Option<BTreeSet<UsbDeviceKey>>,
}

impl DebounceTracker {
    pub fn new(initial: BTreeSet<UsbDeviceKey>) -> Self {
        Self {
            committed: initial,
            pending: None,
        }
    }

    #[cfg(test)]
    pub fn committed(&self) -> &BTreeSet<UsbDeviceKey> {
        &self.committed
    }

    #[cfg(test)]
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Observe the latest snapshot. Emits `Some(diff)` only after a changed snapshot
    /// remains identical across two consecutive observations.
    pub fn observe(&mut self, next: BTreeSet<UsbDeviceKey>) -> Option<HotPlugDiff> {
        if next == self.committed {
            self.pending = None;
            return None;
        }
        if self.pending.as_ref() == Some(&next) {
            let diff = diff_snapshots(&self.committed, &next);
            self.committed = next;
            self.pending = None;
            if diff.is_empty() {
                None
            } else {
                Some(diff)
            }
        } else {
            self.pending = Some(next);
            None
        }
    }
}

/// Background USB HID hot-plug watcher running on a single named thread (`"rgbit-hotplug"`).
pub struct HotPlugWatcher {
    stop: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}

impl HotPlugWatcher {
    /// Spawn the background watcher polling `snapshot_hid_devices()` every `poll_interval`.
    pub fn start(
        poll_interval: Duration,
        on_change: Box<dyn Fn(HotPlugDiff) + Send + 'static>,
    ) -> Result<Self> {
        let interval = poll_interval.max(MIN_POLL_INTERVAL);
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));

        let thread_stop = Arc::clone(&stop);
        let thread_wake = Arc::clone(&wake);

        let handle = thread::Builder::new()
            .name("rgbit-hotplug".into())
            .spawn(move || {
                let initial = snapshot_hid_devices().unwrap_or_default();
                let mut tracker = DebounceTracker::new(initial);

                while wait_interval(&thread_stop, &thread_wake, interval) {
                    let Ok(snapshot) = snapshot_hid_devices() else {
                        continue;
                    };
                    if let Some(diff) = tracker.observe(snapshot) {
                        if thread_stop.load(Ordering::SeqCst) {
                            break;
                        }
                        on_change(diff);
                    }
                }
            })?;

        Ok(Self {
            stop,
            wake,
            handle: Some(handle),
        })
    }

    /// Spawn the background watcher with the default 2500ms poll interval.
    pub fn start_default(on_change: Box<dyn Fn(HotPlugDiff) + Send + 'static>) -> Result<Self> {
        Self::start(DEFAULT_POLL_INTERVAL, on_change)
    }

    #[allow(dead_code)]
    pub fn is_running(&self) -> bool {
        !self.stop.load(Ordering::SeqCst) && self.handle.is_some()
    }

    /// Signal the background thread to exit and wait for it to join.
    pub fn stop(&mut self) {
        {
            let _guard = self.wake.0.lock();
            self.stop.store(true, Ordering::SeqCst);
            self.wake.1.notify_all();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for HotPlugWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn wait_interval(stop: &AtomicBool, wake: &(Mutex<()>, Condvar), interval: Duration) -> bool {
    let deadline = Instant::now() + interval;
    let mut guard = wake.0.lock();
    while !stop.load(Ordering::SeqCst) {
        if wake.1.wait_until(&mut guard, deadline).timed_out() {
            break;
        }
    }
    !stop.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vid: u16, pid: u16, serial: &str) -> UsbDeviceKey {
        UsbDeviceKey::new(vid, pid, serial)
    }

    fn set(items: impl IntoIterator<Item = UsbDeviceKey>) -> BTreeSet<UsbDeviceKey> {
        items.into_iter().collect()
    }

    #[test]
    fn diff_snapshots_handles_add_remove_swap_and_unchanged() {
        let a = key(0x0B05, 0x1A64, "KB1");
        let b = key(0x0B05, 0x197F, "MS1");
        let c = key(0x1532, 0x0084, "RZ1");

        let s_ab = set([a.clone(), b.clone()]);
        let unchanged = diff_snapshots(&s_ab, &s_ab);
        assert!(unchanged.is_empty());

        let s_abc = set([a.clone(), b.clone(), c.clone()]);
        let added = diff_snapshots(&s_ab, &s_abc);
        assert_eq!(added.added, vec![c.clone()]);
        assert!(added.removed.is_empty());

        let removed = diff_snapshots(&s_abc, &s_ab);
        assert!(removed.added.is_empty());
        assert_eq!(removed.removed, vec![c.clone()]);

        let s_ac = set([a.clone(), c.clone()]);
        let swapped = diff_snapshots(&s_ab, &s_ac);
        assert_eq!(swapped.added, vec![c]);
        assert_eq!(swapped.removed, vec![b]);
    }

    #[test]
    fn debounce_tracker_requires_two_matching_polls_before_firing() {
        let a = key(0x0B05, 0x1A64, "KB1");
        let b = key(0x1038, 0x1234, "SS1");

        let mut tracker = DebounceTracker::new(set([a.clone()]));
        assert_eq!(tracker.observe(set([a.clone()])), None);
        assert!(!tracker.has_pending());

        // First observation of new device: enters pending state, does not fire yet.
        assert_eq!(tracker.observe(set([a.clone(), b.clone()])), None);
        assert!(tracker.has_pending());

        // Second consecutive identical observation: settles and emits diff.
        let diff = tracker
            .observe(set([a.clone(), b.clone()]))
            .expect("settled addition should emit diff");
        assert_eq!(diff.added, vec![b.clone()]);
        assert!(diff.removed.is_empty());
        assert!(!tracker.has_pending());
        assert_eq!(tracker.committed(), &set([a.clone(), b.clone()]));

        // Subsequent identical poll emits nothing.
        assert_eq!(tracker.observe(set([a, b])), None);
    }

    #[test]
    fn debounce_tracker_coalesces_multi_stage_enumeration_and_drops_transient_bounce() {
        let a = key(0x0B05, 0x1A64, "KB1");
        let b = key(0x0951, 0x16D3, "HX1");
        let c = key(0x0951, 0x16D4, "HX2");

        let mut tracker = DebounceTracker::new(set([a.clone()]));

        // Transient glitch bounces back to committed baseline -> no event emitted.
        assert_eq!(tracker.observe(set([a.clone(), b.clone()])), None);
        assert!(tracker.has_pending());
        assert_eq!(tracker.observe(set([a.clone()])), None);
        assert!(!tracker.has_pending());

        // Multi-stage enumeration: device B appears, then device C appears before settling.
        assert_eq!(tracker.observe(set([a.clone(), b.clone()])), None);
        assert_eq!(tracker.observe(set([a.clone(), b.clone(), c.clone()])), None);
        let settled = tracker
            .observe(set([a.clone(), b.clone(), c.clone()]))
            .expect("multi-stage enumeration should coalesce into one settled diff");
        assert_eq!(settled.added, vec![b.clone(), c.clone()]);
        assert!(settled.removed.is_empty());

        // Simultaneous removal of B and addition of nothing settles cleanly.
        assert_eq!(tracker.observe(set([a.clone(), c.clone()])), None);
        let removed = tracker
            .observe(set([a, c]))
            .expect("settled removal should emit diff");
        assert!(removed.added.is_empty());
        assert_eq!(removed.removed, vec![b]);
    }
}
