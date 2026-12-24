//! Platforms where a worker never follows a separate user session.
pub mod spawn {
    pub struct ActiveSession;
    impl ActiveSession {
        pub fn generation(&self) -> &str {
            ""
        }
    }
    pub fn for_worker() -> Option<ActiveSession> {
        None
    }
    pub fn apply(_: &ActiveSession, _: &mut std::process::Command) {}
    pub fn still_current(_: &str) -> bool {
        true
    }
    pub fn mark_host(_: Option<&ActiveSession>, _: &mut std::process::Command) {}
    pub fn tiles_only_without_session() -> bool {
        false
    }
    pub fn account_name(_: &ActiveSession) -> Option<&str> {
        None
    }
}
pub use spawn as process;
pub use spawn::ActiveSession;
