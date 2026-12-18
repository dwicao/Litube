//! Batch counters. Port of `BatchStatsCalculator` in `DownloadModels.kt`;
//! skipped items count only as skipped, before any task-state rule.

use crate::model::{CompletionKind, DownloadPhase, DownloadStatus, TaskView};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub completed: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub skipped: usize,
    pub running: usize,
    pub queued: usize,
    pub paused: usize,
    pub total: usize,
}

pub struct BatchItemView<'a> {
    pub skipped: bool,
    pub task: &'a TaskView,
}

pub fn compute(items: &[BatchItemView]) -> BatchStats {
    let mut stats = BatchStats { total: items.len(), ..BatchStats::default() };
    for item in items {
        if item.skipped {
            stats.skipped += 1;
            continue;
        }
        let task = item.task;
        if task.user_cancelled || task.status == DownloadStatus::Cancelled {
            stats.cancelled += 1;
        } else if task.completion == CompletionKind::Full && task.phase == DownloadPhase::Complete {
            stats.completed += 1;
        } else if task.status == DownloadStatus::Failed {
            stats.failed += 1;
        } else if task.status == DownloadStatus::Paused
            || task.status == DownloadStatus::Pausing
            || task.user_paused
        {
            stats.paused += 1;
        } else if matches!(
            task.status,
            DownloadStatus::Running | DownloadStatus::WaitingNetwork | DownloadStatus::WaitingSystem
        ) {
            stats.running += 1;
        } else {
            stats.queued += 1;
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view<'a>(task: &'a TaskView, skipped: bool) -> BatchItemView<'a> {
        BatchItemView { skipped, task }
    }

    #[test]
    fn priority_order_matches_kotlin() {
        let done = TaskView {
            phase: DownloadPhase::Complete,
            completion: CompletionKind::Full,
            status: DownloadStatus::Running,
            ..TaskView::default()
        };
        let failed = TaskView { status: DownloadStatus::Failed, ..TaskView::default() };
        let cancelled = TaskView { user_cancelled: true, status: DownloadStatus::Failed, ..TaskView::default() };
        let paused = TaskView { status: DownloadStatus::Pausing, ..TaskView::default() };
        let user_paused = TaskView { user_paused: true, status: DownloadStatus::Running, ..TaskView::default() };
        let running = TaskView { status: DownloadStatus::WaitingNetwork, ..TaskView::default() };
        let queued = TaskView::default();

        let items = [
            view(&done, false),
            view(&failed, false),
            view(&cancelled, false),
            view(&paused, false),
            view(&user_paused, false),
            view(&running, false),
            view(&queued, false),
            view(&failed, true),
        ];
        let stats = compute(&items);
        assert_eq!(stats.total, 8);
        assert_eq!(stats.completed, 1);
        assert_eq!(stats.failed, 1);
        assert_eq!(stats.cancelled, 1);
        assert_eq!(stats.paused, 2);
        assert_eq!(stats.running, 1);
        assert_eq!(stats.queued, 1);
        assert_eq!(stats.skipped, 1);
    }

    #[test]
    fn empty_batch_is_zero() {
        assert_eq!(compute(&[]), BatchStats::default());
    }
}
