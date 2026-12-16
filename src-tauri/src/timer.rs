//! The strict timer state machine. Pure: callers pass `now` from a monotonic
//! clock, so nothing here can drift and every rule is testable without waiting.
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Gap between the consequence sound and the restart chime. The fresh interval
/// begins with the chime.
pub const RESTART_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Focusing,
    Safeguard,
    Completed,
}

/// Something that has to be logged, heard or shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Started,
    Reset {
        target: u32,
        elapsed: u32,
    },
    /// `ago` is how late this was noticed, in seconds: the computer slept, or the phone froze the app.
    Completed {
        target: u32,
        resets: u32,
        ago: u32,
    },
    Abandoned {
        target: u32,
        elapsed: u32,
        resets: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    pub phase: Phase,
    pub target_minutes: u32,
    pub remaining_secs: u32,
    pub safeguard_secs: u32,
    pub resets: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum State {
    Idle,
    /// `pending` is the open safeguard window: (pressed at, commits at).
    Running {
        target: u32,
        start: Duration,
        resets: u32,
        pending: Option<(Duration, Duration)>,
    },
    Completed {
        target: u32,
        resets: u32,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Timer(State);

impl Timer {
    pub fn new() -> Self {
        Timer(State::Idle)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.0, State::Running { .. })
    }

    pub fn in_safeguard(&self) -> bool {
        matches!(self.0, State::Running { pending: Some(_), .. })
    }

    /// When the running block will be complete, if nothing interrupts it.
    #[cfg(any(mobile, test))]
    pub fn ends_at(&self) -> Option<Duration> {
        match self.0 {
            State::Running { target, start, .. } => Some(start + minutes(target)),
            _ => None,
        }
    }

    /// Starts from idle or completed; abandons a running block.
    pub fn toggle(&mut self, now: Duration, target: u32) -> Option<Event> {
        if let State::Running { target, start, resets, .. } = self.0 {
            self.0 = State::Idle;
            let elapsed = elapsed_secs(start, now, target);
            return Some(Event::Abandoned { target, elapsed, resets });
        }
        self.0 = State::Running { target, start: now, resets: 0, pending: None };
        Some(Event::Started)
    }

    /// The distraction hotkey: opens the safeguard window, cancels an open one,
    /// or resets at once when `safeguard` is `None`.
    pub fn restart(&mut self, now: Duration, safeguard: Option<Duration>) -> Option<Event> {
        let State::Running { start, pending, .. } = &mut self.0 else {
            return None;
        };
        if pending.take().is_some() {
            return None;
        }
        if now < *start {
            return None; // Still inside RESTART_DELAY: a bounced key is not a second slip.
        }
        match safeguard {
            Some(window) => {
                *pending = Some((now, now + window));
                None
            }
            None => self.commit_reset(now, now),
        }
    }

    pub fn cancel_safeguard(&mut self) {
        if let State::Running { pending, .. } = &mut self.0 {
            *pending = None;
        }
    }

    pub fn dismiss(&mut self) {
        if matches!(self.0, State::Completed { .. }) {
            self.0 = State::Idle;
        }
    }

    pub fn tick(&mut self, now: Duration) -> Option<Event> {
        match self.0 {
            // A pending slip outranks completion: a block that runs out during the
            // safeguard window only counts if the user cancels the reset.
            State::Running { pending: Some((pressed, commit)), .. } if now >= commit => self.commit_reset(pressed, commit),
            State::Running { target, start, resets, pending: None } if now.saturating_sub(start) >= minutes(target) => {
                self.0 = State::Completed { target, resets };
                let ago = (now - start - minutes(target)).as_secs() as u32;
                Some(Event::Completed { target, resets, ago })
            }
            _ => None,
        }
    }

    fn commit_reset(&mut self, slipped: Duration, now: Duration) -> Option<Event> {
        let State::Running { target, start, resets, pending } = &mut self.0 else {
            return None;
        };
        let elapsed = elapsed_secs(*start, slipped, *target);
        *start = now + RESTART_DELAY;
        *resets += 1;
        *pending = None;
        Some(Event::Reset { target: *target, elapsed })
    }

    /// `idle_target` is the selected duration, shown while no block is running.
    pub fn snapshot(&self, now: Duration, idle_target: u32) -> Snapshot {
        let mut s = Snapshot {
            phase: Phase::Idle,
            target_minutes: idle_target,
            remaining_secs: idle_target * 60,
            safeguard_secs: 0,
            resets: 0,
        };
        match self.0 {
            State::Idle => {}
            State::Running { target, start, resets, pending } => {
                s.phase = if pending.is_some() { Phase::Safeguard } else { Phase::Focusing };
                s.target_minutes = target;
                s.remaining_secs = ceil_secs(minutes(target).saturating_sub(now.saturating_sub(start)));
                s.safeguard_secs = pending.map_or(0, |(_, commit)| ceil_secs(commit.saturating_sub(now)));
                s.resets = resets;
            }
            State::Completed { target, resets } => {
                s.phase = Phase::Completed;
                s.target_minutes = target;
                s.remaining_secs = 0;
                s.resets = resets;
            }
        }
        s
    }
}

fn minutes(m: u32) -> Duration {
    Duration::from_secs(m as u64 * 60)
}

fn elapsed_secs(start: Duration, now: Duration, target: u32) -> u32 {
    now.saturating_sub(start).min(minutes(target)).as_secs() as u32
}

fn ceil_secs(d: Duration) -> u32 {
    d.as_millis().div_ceil(1000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUARD: Option<Duration> = Some(Duration::from_secs(5));

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn started(target: u32) -> Timer {
        let mut t = Timer::new();
        assert_eq!(t.toggle(at(0), target), Some(Event::Started));
        t
    }

    #[test]
    fn ninety_minutes_completes_exactly_on_time_whatever_the_tick_rate() {
        let mut t = started(90);
        // Irregular ticks, including a ten-minute stall.
        for ms in [100, 350, 7_000, 607_000, 5_399_000, 5_399_999] {
            assert_eq!(t.tick(at(ms)), None);
        }
        assert_eq!(t.snapshot(at(5_399_500), 5).remaining_secs, 1);
        assert_eq!(t.tick(at(5_400_000)), Some(Event::Completed { target: 90, resets: 0, ago: 0 }));
        assert_eq!(t.snapshot(at(5_401_000), 5).phase, Phase::Completed);
    }

    #[test]
    fn safeguard_cancel_loses_no_time_and_logs_nothing() {
        let mut t = started(20);
        assert_eq!(t.restart(at(60_000), GUARD), None);
        let s = t.snapshot(at(62_000), 5);
        assert_eq!((s.phase, s.safeguard_secs, s.remaining_secs), (Phase::Safeguard, 3, 1138));
        assert_eq!(t.restart(at(63_000), GUARD), None);
        assert_eq!(t.tick(at(70_000)), None);
        let s = t.snapshot(at(70_000), 5);
        assert_eq!((s.phase, s.remaining_secs, s.resets), (Phase::Focusing, 1130, 0));

        t.restart(at(80_000), GUARD);
        t.cancel_safeguard();
        assert_eq!(t.tick(at(90_000)), None);
    }

    #[test]
    fn safeguard_expiry_resets_to_full_and_records_when_the_slip_happened() {
        let mut t = started(20);
        t.restart(at(60_000), GUARD);
        assert_eq!(t.tick(at(64_900)), None);
        assert_eq!(t.tick(at(65_000)), Some(Event::Reset { target: 20, elapsed: 60 }));
        assert_eq!(t.snapshot(at(65_500), 5).remaining_secs, 1200);
        assert_eq!(t.tick(at(65_500 + 1_199_900)), None);
        assert_eq!(t.tick(at(65_500 + 1_200_000)), Some(Event::Completed { target: 20, resets: 1, ago: 0 }));
    }

    #[test]
    fn safeguard_off_resets_immediately_and_ignores_key_bounce() {
        let mut t = started(5);
        assert_eq!(t.restart(at(10_000), None), Some(Event::Reset { target: 5, elapsed: 10 }));
        assert_eq!(t.restart(at(10_200), None), None);
        assert_eq!(t.restart(at(20_500), None), Some(Event::Reset { target: 5, elapsed: 10 }));
    }

    #[test]
    fn block_running_out_during_safeguard_waits_for_the_decision() {
        let mut t = started(5);
        t.restart(at(298_000), GUARD);
        assert_eq!(t.tick(at(301_000)), None);
        t.cancel_safeguard();
        assert_eq!(t.tick(at(301_100)), Some(Event::Completed { target: 5, resets: 0, ago: 1 }));

        let mut t = started(5);
        t.restart(at(298_000), GUARD);
        assert_eq!(t.tick(at(303_000)), Some(Event::Reset { target: 5, elapsed: 298 }));
    }

    #[test]
    fn events_missed_while_frozen_count_from_when_they_happened() {
        let mut t = started(5);
        assert_eq!(t.ends_at(), Some(at(300_000)));
        assert_eq!(t.tick(at(420_000)), Some(Event::Completed { target: 5, resets: 0, ago: 120 }));
        assert_eq!(t.ends_at(), None);

        // Slipped, then frozen past both the reset and the end of the fresh block.
        let mut t = started(5);
        t.restart(at(60_000), GUARD);
        assert_eq!(t.tick(at(400_000)), Some(Event::Reset { target: 5, elapsed: 60 }));
        assert_eq!(t.tick(at(400_000)), Some(Event::Completed { target: 5, resets: 1, ago: 34 }));
    }

    #[test]
    fn a_saved_block_continues_where_it_was() {
        let mut t = started(5);
        t.restart(at(10_000), None);
        let mut t: Timer = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(t.snapshot(at(20_500), 25).remaining_secs, 290);
        assert_eq!(t.tick(at(310_500)), Some(Event::Completed { target: 5, resets: 1, ago: 0 }));
    }

    #[test]
    fn abandon_and_inactive_states() {
        let mut t = Timer::new();
        assert_eq!(t.restart(at(1_000), None), None);
        assert_eq!(t.snapshot(at(1_000), 25).remaining_secs, 1500);
        t.toggle(at(2_000), 25);
        assert_eq!(t.toggle(at(32_000), 25), Some(Event::Abandoned { target: 25, elapsed: 30, resets: 0 }));
        assert_eq!(t.snapshot(at(33_000), 25).phase, Phase::Idle);
        t.toggle(at(40_000), 5);
        t.tick(at(340_000));
        t.dismiss();
        assert_eq!(t.snapshot(at(341_000), 25).phase, Phase::Idle);
    }
}
