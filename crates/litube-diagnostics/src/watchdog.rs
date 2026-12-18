//! Diagnostic deadlines never cancel or retry business work. Only measured
//! progress recovers a stall.
//! Port of `com.hhst.youtubelite.diagnostics.DiagnosticProgressWatchdog`:
//! Kotlin callbacks become returned outcomes so the shell can log/act.

#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub reason: String,
    pub duration_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleOutcome {
    pub transitions: Vec<Transition>,
    /// True exactly on the sample where the stack-dump deadline fires.
    pub stack_due: bool,
}

pub struct ProgressWatchdog {
    threshold_ms: i64,
    stack_after_ms: Option<i64>,
    last_value: Option<i64>,
    last_progress_at: Option<i64>,
    stalled: bool,
    stacked: bool,
}

impl ProgressWatchdog {
    pub fn new(threshold_ms: i64, stack_after_ms: Option<i64>) -> Self {
        Self {
            threshold_ms,
            stack_after_ms,
            last_value: None,
            last_progress_at: None,
            stalled: false,
            stacked: false,
        }
    }

    pub fn is_stalled(&self) -> bool {
        self.stalled
    }

    pub fn is_stacked(&self) -> bool {
        self.stacked
    }

    pub fn sample(&mut self, now: i64, value: Option<i64>, eligible: bool) -> SampleOutcome {
        let mut outcome = SampleOutcome::default();
        if !eligible {
            outcome.transitions = self.reset("deferred");
            return outcome;
        }
        let progressed = self.last_progress_at.is_none()
            || (value.is_some() && value != self.last_value);
        if progressed {
            if self.stalled {
                let duration = now - self.last_progress_at.unwrap_or(now);
                outcome.transitions.push(Transition { reason: "recovered".to_string(), duration_ms: duration });
            }
            self.last_value = value;
            self.last_progress_at = Some(now);
            self.stalled = false;
            self.stacked = false;
            return outcome;
        }
        let duration = now - self.last_progress_at.unwrap_or(now);
        if !self.stalled && duration >= self.threshold_ms {
            self.stalled = true;
            outcome.transitions.push(Transition { reason: "stalled".to_string(), duration_ms: duration });
        }
        if self.stalled
            && !self.stacked
            && self.stack_after_ms.map_or(false, |after| duration >= after)
        {
            self.stacked = true;
            outcome.stack_due = true;
        }
        outcome
    }

    pub fn reset(&mut self, reason: &str) -> Vec<Transition> {
        let mut transitions = Vec::new();
        if self.stalled {
            transitions.push(Transition { reason: reason.to_string(), duration_ms: 0 });
        }
        self.last_value = None;
        self.last_progress_at = None;
        self.stalled = false;
        self.stacked = false;
        transitions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_and_progress_reset_the_clock() {
        let mut watchdog = ProgressWatchdog::new(1_000, None);
        assert!(watchdog.sample(0, Some(10), true).transitions.is_empty());
        assert!(watchdog.sample(500, Some(11), true).transitions.is_empty());
        assert!(watchdog.sample(1_400, Some(11), true).transitions.is_empty());
        let outcome = watchdog.sample(1_500, Some(11), true);
        assert_eq!(outcome.transitions.len(), 1);
        assert_eq!(outcome.transitions[0].reason, "stalled");
        assert_eq!(outcome.transitions[0].duration_ms, 1_000);
        assert!(watchdog.is_stalled());
    }

    #[test]
    fn recovery_reports_stall_duration_once() {
        let mut watchdog = ProgressWatchdog::new(100, None);
        watchdog.sample(0, Some(1), true);
        watchdog.sample(200, Some(1), true);
        let outcome = watchdog.sample(350, Some(2), true);
        assert_eq!(outcome.transitions.len(), 1);
        assert_eq!(outcome.transitions[0].reason, "recovered");
        assert_eq!(outcome.transitions[0].duration_ms, 350);
        assert!(!watchdog.is_stalled());
        assert!(watchdog.sample(400, Some(2), true).transitions.is_empty());
    }

    #[test]
    fn none_value_never_counts_as_progress() {
        let mut watchdog = ProgressWatchdog::new(100, None);
        watchdog.sample(0, None, true);
        let outcome = watchdog.sample(150, None, true);
        assert_eq!(outcome.transitions[0].reason, "stalled");
        // A later Some still recovers.
        let outcome = watchdog.sample(200, Some(5), true);
        assert_eq!(outcome.transitions[0].reason, "recovered");
    }

    #[test]
    fn stack_dump_fires_once_after_deadline() {
        let mut watchdog = ProgressWatchdog::new(100, Some(300));
        watchdog.sample(0, Some(1), true);
        assert!(!watchdog.sample(100, Some(1), true).stack_due);
        assert!(!watchdog.sample(200, Some(1), true).stack_due);
        let outcome = watchdog.sample(300, Some(1), true);
        assert!(outcome.stack_due);
        assert!(watchdog.is_stacked());
        assert!(!watchdog.sample(400, Some(1), true).stack_due);
        // Progress re-arms the stack dump.
        watchdog.sample(500, Some(2), true);
        assert!(!watchdog.is_stacked());
        watchdog.sample(600, Some(2), true);
        watchdog.sample(700, Some(2), true);
        assert!(watchdog.sample(800, Some(2), true).stack_due);
    }

    #[test]
    fn ineligible_and_reset_report_deferred_reason() {
        let mut watchdog = ProgressWatchdog::new(100, None);
        let outcome = watchdog.sample(0, Some(1), false);
        assert!(outcome.transitions.is_empty());
        watchdog.sample(10, Some(1), true);
        watchdog.sample(200, Some(1), true);
        let outcome = watchdog.sample(300, Some(1), false);
        assert_eq!(outcome.transitions.len(), 1);
        assert_eq!(outcome.transitions[0].reason, "deferred");
        assert_eq!(outcome.transitions[0].duration_ms, 0);
        assert!(!watchdog.is_stalled());
        assert!(watchdog.reset("superseded").is_empty());
    }
}
