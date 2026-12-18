/// Current synchronization health. Search continues when lock is lost.
///
/// ```
/// use modlib::frame::{Tracking,SyncState};
/// assert_eq!(Tracking::default().state(),SyncState::Searching);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SyncState {
    /// No complete, accepted frame since reset.
    #[default]
    Searching,
    /// Last accepted frame is within the configured tolerance.
    Locked,
    /// Previously locked. Waiting to reacquire a frame.
    Lost,
}

/// Counts failed checks, malformed frames and missed frame periods.
/// A successful observation reacquires lock and clears consecutive misses.
///
/// ```
/// use modlib::frame::{Tracking,SyncState};
/// let mut t = Tracking::new(1);
/// t.record(true);
/// t.record(false);
/// assert_eq!(t.state(),SyncState::Locked);
/// t.record(false);
/// assert_eq!(t.state(),SyncState::Lost);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tracking {
    state: SyncState,
    tolerance: u32,
    missed: u64,
    failures: u64,
}
impl Tracking {
    /// Number of consecutive misses accepted before losing lock.
    pub fn new(tolerance: u32) -> Self {
        Self {
            tolerance,
            ..Default::default()
        }
    }
    /// Current lock state.
    pub fn state(&self) -> SyncState {
        self.state
    }
    /// Consecutive misses.
    pub fn missed(&self) -> u64 {
        self.missed
    }
    /// Total misses since the last reset.
    pub fn failures(&self) -> u64 {
        self.failures
    }
    /// Records a complete frame or a failed attempt.
    pub fn record(&mut self, accepted: bool) {
        if accepted {
            self.state = SyncState::Locked;
            self.missed = 0;
        } else {
            self.failures = self.failures.saturating_add(1);
            self.missed = self.missed.saturating_add(1);
            if self.state == SyncState::Locked && self.missed > u64::from(self.tolerance) {
                self.state = SyncState::Lost;
            }
        }
    }
    /// Clears counters and lock, retaining the tolerance.
    pub fn reset(&mut self) {
        *self = Self::new(self.tolerance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_loss_and_reacquisition() {
        let mut t = Tracking::new(1);
        t.record(false);
        assert_eq!(t.state(), SyncState::Searching);
        t.record(true);
        t.record(false);
        t.record(false);
        assert_eq!(
            (t.state(), t.missed(), t.failures()),
            (SyncState::Lost, 2, 3)
        );
        t.record(true);
        assert_eq!((t.state(), t.missed()), (SyncState::Locked, 0));
        t.reset();
        assert_eq!(t, Tracking::new(1));
    }
}
