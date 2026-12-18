//! Diagnostic context/event value types.
//! Port of the pure parts of `diagnostics/DiagnosticEvent.kt` (serialization
//! and coroutine-context plumbing stay in the shell; the shell supplies ids).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl DiagnosticLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            DiagnosticLevel::Debug => "DEBUG",
            DiagnosticLevel::Info => "INFO",
            DiagnosticLevel::Warn => "WARN",
            DiagnosticLevel::Error => "ERROR",
            DiagnosticLevel::Fatal => "FATAL",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticOutcome {
    Success,
    Failure,
    Cancelled,
    Deferred,
    Superseded,
}

impl DiagnosticOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            DiagnosticOutcome::Success => "SUCCESS",
            DiagnosticOutcome::Failure => "FAILURE",
            DiagnosticOutcome::Cancelled => "CANCELLED",
            DiagnosticOutcome::Deferred => "DEFERRED",
            DiagnosticOutcome::Superseded => "SUPERSEDED",
        }
    }
}

/// Capture this at the operation boundary, then pass it through callbacks.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagnosticContext {
    pub operation_id: String,
    pub trace_id: String,
    pub parent_operation_id: Option<String>,
    pub video_id: Option<String>,
    pub task_id: Option<String>,
    pub generation: Option<i64>,
    pub tab_id: Option<i64>,
    pub document_generation: Option<i64>,
    pub cast_session_id: Option<String>,
    pub request_id: Option<String>,
}

impl DiagnosticContext {
    pub fn new(operation_id: String) -> Self {
        Self {
            trace_id: operation_id.clone(),
            operation_id,
            parent_operation_id: None,
            video_id: None,
            task_id: None,
            generation: None,
            tab_id: None,
            document_generation: None,
            cast_session_id: None,
            request_id: None,
        }
    }

    /// Child context: fresh operation id (supplied by the shell's UUID
    /// source), parented to this operation.
    pub fn child(&self, new_operation_id: String, request_id: Option<String>) -> Self {
        Self {
            operation_id: new_operation_id,
            parent_operation_id: Some(self.operation_id.clone()),
            request_id,
            ..self.clone()
        }
    }
}

/// Finish-once guard mirroring `DiagnosticOperation.finish`: only the first
/// finish wins; later calls are dropped.
#[derive(Default)]
pub struct FinishOnce {
    ended: bool,
}

impl FinishOnce {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true exactly once, on the winning finish call.
    pub fn try_finish(&mut self) -> bool {
        if self.ended {
            return false;
        }
        self.ended = true;
        true
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_and_outcome_names() {
        assert_eq!(DiagnosticLevel::Warn.as_str(), "WARN");
        assert_eq!(DiagnosticLevel::Fatal.as_str(), "FATAL");
        assert_eq!(DiagnosticOutcome::Superseded.as_str(), "SUPERSEDED");
        assert_eq!(DiagnosticOutcome::Success.as_str(), "SUCCESS");
    }

    #[test]
    fn context_child_parenting() {
        let mut context = DiagnosticContext::new("op-1".to_string());
        assert_eq!(context.trace_id, "op-1");
        context.video_id = Some("vid".to_string());
        let child = context.child("op-2".to_string(), Some("req-9".to_string()));
        assert_eq!(child.operation_id, "op-2");
        assert_eq!(child.parent_operation_id.as_deref(), Some("op-1"));
        assert_eq!(child.trace_id, "op-1");
        assert_eq!(child.video_id.as_deref(), Some("vid"));
        assert_eq!(child.request_id.as_deref(), Some("req-9"));
        let grandchild = child.child("op-3".to_string(), None);
        assert_eq!(grandchild.parent_operation_id.as_deref(), Some("op-2"));
        assert_eq!(grandchild.request_id, None);
    }

    #[test]
    fn finish_once_wins_single_time() {
        let mut operation = FinishOnce::new();
        assert!(!operation.is_ended());
        assert!(operation.try_finish());
        assert!(operation.is_ended());
        assert!(!operation.try_finish());
    }
}
