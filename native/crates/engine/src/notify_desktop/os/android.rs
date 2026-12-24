//! Android delivers notices through daemon::set_problem_notifier.
pub(super) fn run_worker(receiver: crossbeam_channel::Receiver<crate::syncjobs::ProblemNotice>) {
    for _ in receiver {
        crate::daemon::log_worker("system notification failed: Android-Benachrichtigungshaken fehlt");
    }
}
