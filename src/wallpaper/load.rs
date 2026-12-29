//! Step aside while the PC is busy. Opening a file rests the scene for a few
//! seconds, and sustained CPU load pauses it until the load drops again.
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};

const REST: Duration = Duration::from_secs(4);
const SHOW: Duration = Duration::from_secs(8);
const HIGH: f64 = 0.85;
const LOW: f64 = 0.65;

#[derive(Default)]
pub(super) struct Load {
    last: Option<(u64, u64)>,
    level: f64,
    high: bool,
    rest: Option<Instant>,
    show: Option<Instant>,
}

impl Load {
    pub fn opened(&mut self, now: Instant) {
        self.rest = Some(now + REST);
    }
    /// A scene the user just changed plays briefly even under load.
    pub fn show(&mut self, now: Instant) {
        self.show = Some(now + SHOW);
    }
    pub fn busy(&self, now: Instant) -> bool {
        self.rest.is_some_and(|until| now < until)
            || (self.high && self.show.is_none_or(|until| now >= until))
    }
    pub fn sample(&mut self) {
        let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
        // Kernel time already includes idle time.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
            self.update(ticks(idle), ticks(kernel) + ticks(user));
        }
    }
    fn update(&mut self, idle: u64, total: u64) {
        if let Some((was_idle, was_total)) = self.last
            && total > was_total
        {
            let used = 1. - idle.saturating_sub(was_idle) as f64 / (total - was_total) as f64;
            self.level = (self.level + used) / 2.;
            self.high = self.level > if self.high { LOW } else { HIGH };
        }
        self.last = Some((idle, total));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_short_spike_is_ignored_and_a_pause_needs_a_clear_drop_to_end() {
        let mut load = Load::default();
        let now = Instant::now();
        let (mut idle, mut total) = (0, 0);
        let mut run = |load: &mut Load, used: u64| {
            idle += 100 - used;
            total += 100;
            load.update(idle, total);
            load.busy(now)
        };
        run(&mut load, 0);
        assert!(!run(&mut load, 100));
        assert!(!run(&mut load, 100));
        assert!(run(&mut load, 100));
        assert!(run(&mut load, 70));
        load.show(now);
        assert!(!load.busy(now));
        assert!(load.busy(now + SHOW));
        assert!(!run(&mut load, 20));
        load.opened(now);
        assert!(load.busy(now));
        assert!(!load.busy(now + REST));
    }
}
