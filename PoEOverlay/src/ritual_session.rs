use std::time::{Duration, Instant};

const DEFER_SETTLE: Duration = Duration::from_millis(250);
const DEFER_RETRY_WINDOW: Duration = Duration::from_secs(5);
const HOVER_SETTLE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanKind {
    Manual,
    Defer { deadline: Instant },
}

#[derive(Default)]
pub struct RitualSession {
    pending: Option<(Instant, ScanKind)>,
    hover_rescan: Option<Instant>,
    defer_pressed: bool,
    panel_hidden: bool,
}

impl RitualSession {
    pub fn has_pending_scan(&self) -> bool {
        self.pending.is_some()
    }

    pub fn panel_hidden(&self) -> bool {
        self.panel_hidden
    }

    pub fn request_scan(&mut self, now: Instant) {
        self.pending = Some((now, ScanKind::Manual));
    }

    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    pub fn update_focus(&mut self, focused: bool) {
        if !focused {
            self.cancel();
        }
    }

    pub fn clear_hover(&mut self) {
        self.hover_rescan = None;
    }

    pub fn update_defer_click(
        &mut self,
        pressed_over_button: bool,
        released: bool,
        has_panel: bool,
        now: Instant,
    ) -> bool {
        if !has_panel {
            self.defer_pressed = false;
            return false;
        }
        self.defer_pressed |= pressed_over_button;
        if !released || !self.defer_pressed {
            return false;
        }
        self.defer_pressed = false;
        self.clear_hover();
        self.panel_hidden = true;
        self.pending = Some((
            now + DEFER_SETTLE,
            ScanKind::Defer { deadline: now + DEFER_RETRY_WINDOW },
        ));
        true
    }

    pub fn take_scan(&mut self, now: Instant, mouse_down: bool) -> Option<ScanKind> {
        let (at, _) = self.pending?;
        if mouse_down || now < at {
            return None;
        }
        self.pending.take().map(|(_, kind)| kind)
    }

    pub fn take_hover_rescan(&mut self, now: Instant, over_rewards: bool, ready: bool) -> bool {
        let Some(at) = &mut self.hover_rescan else {
            return false;
        };
        if over_rewards {
            *at = now + HOVER_SETTLE;
        }
        if ready && now >= *at {
            self.clear_hover();
            return true;
        }
        false
    }

    pub fn scan_finished(&mut self, now: Instant, has_unresolved: bool) {
        self.panel_hidden = false;
        self.hover_rescan = has_unresolved.then_some(now + HOVER_SETTLE);
    }

    pub fn scan_failed(&mut self, now: Instant, kind: ScanKind) -> bool {
        if let ScanKind::Defer { deadline } = kind
            && now < deadline
        {
            self.pending = Some(((now + DEFER_SETTLE).min(deadline), kind));
            return false;
        }
        std::mem::take(&mut self.panel_hidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hourglass_click_cannot_open_a_closed_ritual_overlay() {
        let now = Instant::now();
        let mut session = RitualSession::default();
        assert!(!session.update_defer_click(true, false, false, now));
        assert!(!session.update_defer_click(false, true, false, now));
        assert!(!session.has_pending_scan());
        assert!(!session.panel_hidden());
        assert_eq!(session.take_scan(now + DEFER_SETTLE, false), None);

        session.update_defer_click(true, false, true, now);
        assert!(!session.update_defer_click(false, true, false, now));
        assert!(!session.update_defer_click(false, true, true, now));
        assert!(!session.has_pending_scan());
    }

    #[test]
    fn defer_waits_for_release_and_retries_until_the_deadline() {
        let start = Instant::now();
        let mut session = RitualSession::default();
        assert!(!session.update_defer_click(true, false, true, start));
        assert!(!session.has_pending_scan());
        assert!(session.update_defer_click(false, true, true, start));
        assert!(session.panel_hidden());
        assert_eq!(session.take_scan(start, false), None);
        assert_eq!(session.take_scan(start + DEFER_SETTLE, true), None);

        let deadline = start + DEFER_RETRY_WINDOW;
        let last_attempt = deadline - Duration::from_millis(1);
        let kind = ScanKind::Defer { deadline };
        assert_eq!(session.take_scan(last_attempt, false), Some(kind));
        assert!(!session.scan_failed(last_attempt, kind));
        assert_eq!(session.take_scan(deadline, false), Some(kind));
        assert!(session.scan_failed(deadline, kind));
        assert!(!session.has_pending_scan());
        assert!(!session.panel_hidden());
    }

    #[test]
    fn cancellation_discards_an_armed_click_and_pending_work() {
        let now = Instant::now();
        let mut session = RitualSession::default();
        session.update_defer_click(true, false, true, now);
        session.cancel();
        assert!(!session.update_defer_click(false, true, true, now));
        session.request_scan(now);
        session.scan_finished(now, true);
        session.cancel();
        assert_eq!(session.take_scan(now, false), None);
        assert!(!session.take_hover_rescan(now + HOVER_SETTLE, false, true));
    }

    #[test]
    fn losing_focus_discards_a_defer_scan_before_it_can_run() {
        let start = Instant::now();
        let mut session = RitualSession::default();
        session.update_defer_click(true, false, true, start);
        assert!(session.update_defer_click(false, true, true, start));
        assert!(session.has_pending_scan());
        assert!(session.panel_hidden());

        session.update_focus(false);
        assert_eq!(session.take_scan(start + DEFER_SETTLE, false), None);
        assert!(!session.panel_hidden());

        session.update_focus(true);
        assert_eq!(session.take_scan(start + DEFER_SETTLE, false), None);
    }

    #[test]
    fn unresolved_rewards_get_one_rescan_after_hover_and_manual_failure_does_not_retry() {
        let start = Instant::now();
        let mut session = RitualSession::default();
        session.request_scan(start);
        assert_eq!(session.take_scan(start, false), Some(ScanKind::Manual));
        assert!(!session.scan_failed(start, ScanKind::Manual));
        assert!(!session.has_pending_scan());

        session.scan_finished(start, true);
        let hover = start + HOVER_SETTLE;
        assert!(!session.take_hover_rescan(hover, true, true));
        let due = hover + HOVER_SETTLE;
        assert!(!session.take_hover_rescan(due, false, false));
        assert!(session.take_hover_rescan(due, false, true));
        assert!(!session.take_hover_rescan(due, false, true));
    }
}
