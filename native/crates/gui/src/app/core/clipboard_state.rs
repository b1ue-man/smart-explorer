//! Pure admission state shared by both asynchronous clipboard preparations.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(test)]
#[path = "copy_paste_state_task_tests.rs"]
mod copy_paste_task_tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct PreparationStamp {
    generation: u64,
    pub sequence: u32,
}

pub(in crate::app) struct PreparationResult<T> {
    pub stamp: PreparationStamp,
    pub result: Result<T, String>,
}

#[derive(Default)]
pub(in crate::app) struct ClipboardPreparation {
    generation: u64,
    pending: Option<PreparationStamp>,
    cancel: Option<Arc<AtomicBool>>,
}

impl ClipboardPreparation {
    pub fn begin(&mut self, sequence: u32) -> Result<PreparationStamp, String> {
        if let Some(prev) = self.cancel.take() {
            prev.store(true, Ordering::Release);
        }
        self.generation = self.generation.checked_add(1).ok_or_else(|| {
            "Zwischenablage: Vorgangskennungen erschöpft; bitte die Anwendung neu starten."
                .to_string()
        })?;
        let stamp = PreparationStamp {
            generation: self.generation,
            sequence,
        };
        self.pending = Some(stamp);
        self.cancel = Some(Arc::new(AtomicBool::new(false)));
        Ok(stamp)
    }

    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        self.cancel
            .clone()
            .unwrap_or_else(|| Arc::new(AtomicBool::new(true)))
    }

    pub fn pending(&self) -> Option<PreparationStamp> {
        self.pending
    }

    pub fn accepts(&self, stamp: PreparationStamp, sequence: Option<u32>) -> bool {
        self.pending == Some(stamp) && sequence == Some(stamp.sequence)
    }

    pub fn clear(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        self.pending = None;
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;

    #[test]
    fn clipboard_preparation_cancels_previous_and_cleared_workers() {
        let mut prep = ClipboardPreparation::default();
        assert!(prep.cancel_token().load(Ordering::Acquire));

        let first = prep.begin(11).unwrap();
        let first_cancel = prep.cancel_token();
        assert!(!first_cancel.load(Ordering::Acquire));
        assert!(prep.accepts(first, Some(11)));

        let second = prep.begin(12).unwrap();
        let second_cancel = prep.cancel_token();
        assert!(first_cancel.load(Ordering::Acquire));
        assert!(!second_cancel.load(Ordering::Acquire));
        assert!(!prep.accepts(first, Some(11)));
        assert!(prep.accepts(second, Some(12)));

        prep.clear();
        assert!(second_cancel.load(Ordering::Acquire));
        assert!(prep.pending().is_none());
    }
}
