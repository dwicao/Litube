//! Successful page cursors in one browse cycle; failed reads stay retryable.
//! Port of `core/ContinuationHistory.kt`.

use std::collections::HashSet;

#[derive(Default)]
pub struct ContinuationHistory {
    consumed: HashSet<String>,
}

impl ContinuationHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.consumed.clear();
    }

    /// Keep the returned page's rows, but stop before requesting a consumed
    /// cursor again.
    pub fn next_after(&mut self, requested: &str, returned: Option<&str>) -> Option<String> {
        self.consumed.insert(requested.to_string());
        returned.filter(|cursor| !self.consumed.contains(*cursor)).map(str::to_string)
    }

    pub fn is_consumed(&self, cursor: &str) -> bool {
        self.consumed.contains(cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consumed_cursor_stops_paging() {
        let mut history = ContinuationHistory::new();
        assert_eq!(history.next_after("a", Some("b")).unwrap(), "b");
        assert!(history.is_consumed("a"));
        assert_eq!(history.next_after("b", Some("b")), None);
        history.clear();
        assert!(!history.is_consumed("a"));
        assert_eq!(history.next_after("b", None), None);
    }
}
