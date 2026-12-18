//! Phase/status/generation rules. Encoded here so tests can pin the matrix.
//! Port of `com.hhst.youtubelite.downloader.core.DownloadStateMachine`.

use crate::model::{
    AssetView, CompletionKind, DownloadPhase, DownloadStatus, FileAvailability, TaskView,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundDecision {
    Apply,
    StaleGeneration,
    UserPause,
    UserCancel,
    CompletedHolds,
    FailedHolds,
}

fn is_active(status: DownloadStatus) -> bool {
    matches!(
        status,
        DownloadStatus::Queued
            | DownloadStatus::Running
            | DownloadStatus::WaitingNetwork
            | DownloadStatus::WaitingSystem
            | DownloadStatus::Pausing
    )
}

pub fn accept_background(
    task: &TaskView,
    generation: i64,
    incoming: DownloadStatus,
) -> BackgroundDecision {
    if generation != task.execution_generation {
        return BackgroundDecision::StaleGeneration;
    }
    if task.user_cancelled || task.status == DownloadStatus::Cancelled {
        return BackgroundDecision::UserCancel;
    }
    let paused = task.user_paused
        || task.status == DownloadStatus::Paused
        || task.status == DownloadStatus::Pausing;
    if paused && is_active(incoming) {
        return BackgroundDecision::UserPause;
    }
    if task.status == DownloadStatus::Failed && is_active(incoming) {
        return BackgroundDecision::FailedHolds;
    }
    if task.phase == DownloadPhase::Complete
        && task.completion == CompletionKind::Full
        && is_active(incoming)
    {
        return BackgroundDecision::CompletedHolds;
    }
    BackgroundDecision::Apply
}

pub fn completion_of(assets: &[AssetView]) -> CompletionKind {
    if assets.is_empty() {
        return CompletionKind::None;
    }
    let published = assets.iter().filter(|a| a.published).count();
    if published == assets.len() {
        CompletionKind::Full
    } else if published > 0 {
        CompletionKind::Partial
    } else {
        CompletionKind::None
    }
}

pub fn fully_downloaded(assets: &[AssetView]) -> bool {
    !assets.is_empty() && assets.iter().all(|a| a.published)
}

pub fn file_availability(assets: &[AssetView]) -> FileAvailability {
    let published: Vec<&AssetView> = assets.iter().filter(|a| a.published).collect();
    if published.is_empty() {
        return FileAvailability::Missing;
    }
    if published.iter().any(|a| a.file_availability == FileAvailability::Inaccessible) {
        return FileAvailability::Inaccessible;
    }
    if published.iter().any(|a| a.file_availability == FileAvailability::Missing) {
        return FileAvailability::Missing;
    }
    FileAvailability::Exists
}

pub fn rollup_phase(assets: &[AssetView], current: DownloadPhase) -> DownloadPhase {
    if !assets.is_empty() && assets.iter().all(|a| a.published || a.failed) {
        DownloadPhase::Complete
    } else {
        current
    }
}

pub fn rollup_status(assets: &[AssetView], task: &TaskView) -> DownloadStatus {
    if task.user_cancelled {
        return DownloadStatus::Cancelled;
    }
    if task.user_paused {
        return DownloadStatus::Paused;
    }
    let all_terminal = assets.iter().all(|a| a.published || a.failed);
    let any_failed = assets.iter().any(|a| a.failed);
    if all_terminal && any_failed {
        DownloadStatus::Failed
    } else if all_terminal && assets.iter().all(|a| a.published) {
        DownloadStatus::Queued
    } else {
        task.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task() -> TaskView {
        TaskView { execution_generation: 7, ..TaskView::default() }
    }

    fn asset(published: bool, failed: bool) -> AssetView {
        AssetView { published, failed, file_availability: FileAvailability::Exists }
    }

    #[test]
    fn stale_generation_wins_first() {
        assert_eq!(
            accept_background(&task(), 8, DownloadStatus::Running),
            BackgroundDecision::StaleGeneration
        );
        let mut cancelled = task();
        cancelled.user_cancelled = true;
        assert_eq!(
            accept_background(&cancelled, 8, DownloadStatus::Running),
            BackgroundDecision::StaleGeneration
        );
    }

    #[test]
    fn user_cancel_beats_pause() {
        let mut t = task();
        t.user_cancelled = true;
        t.user_paused = true;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Running), BackgroundDecision::UserCancel);
        let mut t = task();
        t.status = DownloadStatus::Cancelled;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Running), BackgroundDecision::UserCancel);
    }

    #[test]
    fn paused_holds_active_but_applies_terminal() {
        let mut t = task();
        t.user_paused = true;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Running), BackgroundDecision::UserPause);
        assert_eq!(accept_background(&t, 7, DownloadStatus::Paused), BackgroundDecision::Apply);
        let mut t = task();
        t.status = DownloadStatus::Pausing;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Queued), BackgroundDecision::UserPause);
    }

    #[test]
    fn failed_and_completed_hold() {
        let mut t = task();
        t.status = DownloadStatus::Failed;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Running), BackgroundDecision::FailedHolds);
        let mut t = task();
        t.phase = DownloadPhase::Complete;
        t.completion = CompletionKind::Full;
        assert_eq!(accept_background(&t, 7, DownloadStatus::Running), BackgroundDecision::CompletedHolds);
        assert_eq!(accept_background(&t, 7, DownloadStatus::Failed), BackgroundDecision::Apply);
        assert_eq!(accept_background(&task(), 7, DownloadStatus::Running), BackgroundDecision::Apply);
    }

    #[test]
    fn completion_and_availability_rollups() {
        assert_eq!(completion_of(&[]), CompletionKind::None);
        assert_eq!(completion_of(&[asset(true, false), asset(true, false)]), CompletionKind::Full);
        assert_eq!(completion_of(&[asset(true, false), asset(false, true)]), CompletionKind::Partial);
        assert_eq!(completion_of(&[asset(false, true)]), CompletionKind::None);
        assert!(fully_downloaded(&[asset(true, false)]));
        assert!(!fully_downloaded(&[]));
        assert!(!fully_downloaded(&[asset(false, false)]));

        assert_eq!(file_availability(&[]), FileAvailability::Missing);
        assert_eq!(file_availability(&[asset(false, false)]), FileAvailability::Missing);
        let mut missing = asset(true, false);
        missing.file_availability = FileAvailability::Missing;
        assert_eq!(file_availability(&[missing]), FileAvailability::Missing);
        let mut inaccessible = asset(true, false);
        inaccessible.file_availability = FileAvailability::Inaccessible;
        assert_eq!(
            file_availability(&[missing, inaccessible]),
            FileAvailability::Inaccessible
        );
        assert_eq!(file_availability(&[asset(true, false)]), FileAvailability::Exists);
    }

    #[test]
    fn phase_and_status_rollups() {
        assert_eq!(
            rollup_phase(&[asset(true, false), asset(false, true)], DownloadPhase::Transfer),
            DownloadPhase::Complete
        );
        assert_eq!(
            rollup_phase(&[asset(true, false)], DownloadPhase::Transfer),
            DownloadPhase::Complete
        );
        assert_eq!(
            rollup_phase(&[asset(false, false)], DownloadPhase::Transfer),
            DownloadPhase::Transfer
        );
        assert_eq!(rollup_phase(&[], DownloadPhase::Save), DownloadPhase::Save);

        let mut t = task();
        t.status = DownloadStatus::Running;
        assert_eq!(
            rollup_status(&[asset(true, false), asset(false, true)], &t),
            DownloadStatus::Failed
        );
        assert_eq!(rollup_status(&[asset(true, false)], &t), DownloadStatus::Queued);
        assert_eq!(rollup_status(&[asset(false, false)], &t), DownloadStatus::Running);
        t.user_paused = true;
        assert_eq!(rollup_status(&[asset(false, true)], &t), DownloadStatus::Paused);
        t.user_cancelled = true;
        t.user_paused = false;
        assert_eq!(rollup_status(&[asset(true, false)], &t), DownloadStatus::Cancelled);
    }
}
