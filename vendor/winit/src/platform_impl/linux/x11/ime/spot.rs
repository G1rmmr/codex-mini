// Added by Codex Mini contributors for deferred XIM cursor updates. Apache-2.0.
use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// XSetICValues is synchronous: do not call it inside an input method's reply
/// burst, where Xlib can re-filter and reorder forwarded keys (winit#4777).
#[derive(Default)]
pub(crate) struct ImeSpotQueue<W> {
    latest: HashMap<W, (i16, i16)>,
    busy_until: Option<Instant>,
}

impl<W: Eq + Hash> ImeSpotQueue<W> {
    pub(crate) fn push(&mut self, window: W, x: i16, y: i16) {
        self.latest.insert(window, (x, y));
    }

    pub(crate) fn input(&mut self, now: Instant) {
        self.busy_until = Some(now + Duration::from_millis(100));
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        (!self.latest.is_empty()).then(|| self.busy_until.unwrap_or_else(Instant::now))
    }

    pub(crate) fn take_ready(
        &mut self,
        now: Instant,
        x_events_pending: bool,
    ) -> Option<HashMap<W, (i16, i16)>> {
        if self.latest.is_empty()
            || x_events_pending
            || self.busy_until.is_some_and(|until| now < until)
        {
            return None;
        }
        self.busy_until = None;
        Some(std::mem::take(&mut self.latest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_are_drained_before_a_coalesced_spot_update() {
        let now = Instant::now();
        let mut spots = ImeSpotQueue::default();
        spots.input(now);
        spots.push(1u64, 10, 20);
        spots.push(1, 30, 40);
        spots.push(2, 50, 60);
        assert_eq!(spots.deadline(), Some(now + Duration::from_millis(100)));
        assert!(
            spots
                .take_ready(now + Duration::from_millis(99), false)
                .is_none()
        );
        assert!(
            spots
                .take_ready(now + Duration::from_millis(100), true)
                .is_none()
        );
        let ready = spots
            .take_ready(now + Duration::from_millis(100), false)
            .unwrap();
        assert_eq!(ready.len(), 2);
        assert_eq!(ready[&1], (30, 40));
        assert_eq!(ready[&2], (50, 60));
        assert!(
            spots.deadline().is_none(),
            "idle must not schedule periodic wakeups"
        );
    }

    #[test]
    fn another_key_extends_the_settle_time_but_does_not_drop_the_spot() {
        let now = Instant::now();
        let mut spots = ImeSpotQueue::default();
        spots.push(1u64, 10, 20);
        spots.input(now);
        spots.input(now + Duration::from_millis(90));
        assert!(
            spots
                .take_ready(now + Duration::from_millis(150), false)
                .is_none()
        );
        assert_eq!(
            spots
                .take_ready(now + Duration::from_millis(190), false)
                .unwrap()[&1],
            (10, 20)
        );
    }
}
