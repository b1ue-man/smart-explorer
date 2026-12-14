//! Source identity and bounded proof that a current-reference frame reached presentation.
#[cfg(test)]
#[path = "batches_reference_task_tests.rs"]
mod batches_task_tests;

use super::*;
use std::collections::VecDeque;

/// Metadata only, bounded by the existing 64-frame control inbox. Evicted
/// presentation reports cannot unlock input; a subsequent current report can.
const PRESENTATION_HISTORY: usize = 64;
pub(super) struct ReferencePresentation {
    floor: u64,
    gop: Option<u64>,
    sent: VecDeque<u64>,
    /// Pre-unlock `(gop, frame)` pairs of the current reference (`floor`) kept
    /// across same-reference group restarts (carrier switch or UDP loss) until
    /// the first presentation receipt unlocks input or `invalidate` advances
    /// the reference.
    unlock_candidates: VecDeque<(u64, u64)>,
    ready: bool,
}
impl ReferencePresentation {
    pub(super) fn new() -> Self {
        Self {
            floor: 1,
            gop: None,
            sent: VecDeque::new(),
            unlock_candidates: VecDeque::new(),
            ready: false,
        }
    }
    /// The reference input binds to changed (source, capture generation,
    /// size, visibility, contract: `Pipeline::drop_encoder`): input waits
    /// for a presented picture from `floor` on.
    pub(super) fn invalidate(&mut self, floor: u64) {
        self.floor = floor;
        self.gop = None;
        self.sent.clear();
        self.unlock_candidates.clear();
        self.ready = false;
    }
    /// A new picture group of the same reference (a key frame of the
    /// running encoder, a continuation, a snapshot): the receipts of the old
    /// group end, the binding of input stays (review 2026-11-19, E1). Input
    /// positions are fractions of the source as it lies now
    /// (`input_send::absolute`), which a new group does not move.
    pub(super) fn restart_group(&mut self) {
        self.gop = None;
        self.sent.clear();
    }
    pub(super) fn sent(&mut self, gop: u64, frame: u64, keyframe: bool) {
        if self.gop != Some(gop) {
            if !keyframe {
                return;
            }
            self.gop = Some(gop);
            self.sent.clear();
        }
        if frame < self.floor {
            return;
        }
        if self.sent.len() == PRESENTATION_HISTORY {
            self.sent.pop_front();
        }
        self.sent.push_back(frame);
        if !self.ready {
            if self.unlock_candidates.len() == PRESENTATION_HISTORY {
                self.unlock_candidates.pop_front();
            }
            self.unlock_candidates.push_back((gop, frame));
        }
    }
    fn presented(&mut self, gop: u64, frame: u64) -> bool {
        let current = self.gop == Some(gop) && self.sent.contains(&frame);
        let pending_unlock = !self.ready && self.unlock_candidates.contains(&(gop, frame));
        if !current && !pending_unlock {
            return false;
        }
        self.ready = true;
        self.unlock_candidates.clear();
        true
    }
}
impl Pipeline {
    pub fn presentation_supported(&self) -> bool {
        self.negotiated_contract
            .is_some_and(|c| c.version == crate::screen::core::frame_budget::FRAME_PROTOCOL)
    }
    fn source_reference_current(&self) -> bool {
        self.capture_active
            && self.capture_transition.is_none()
            && self.stage.as_ref().is_some_and(|stage| {
                stage.source.reference_generation() == self.source_generation
                    && stage.source.size() == self.source_size
                    && (!self.frame_contract.is_some_and(|c| c.hybrid_regions)
                        || stage.source.supports_frame_regions())
            })
    }
    pub fn input_reference_ready(&self) -> bool {
        !self.presentation_supported()
            || (self.presentation.ready && self.source_reference_current())
    }
    pub fn input_reference_generation(&self) -> u64 {
        self.source_generation
    }
    pub fn reference_floor(&self) -> u64 {
        self.presentation.floor
    }
    pub fn on_presented(&mut self, gop: u64, frame: u64) -> bool {
        self.presentation_supported()
            && self.source_reference_current()
            && self.presentation.presented(gop, frame)
    }
    /// Also called after paused/unchanged capture and snapshots, before consuming their result.
    pub(super) fn sync_source_reference(&mut self) -> bool {
        let Some(stage) = self.stage.as_ref() else {
            return false;
        };
        let (size, generation) = (stage.source.size(), stage.source.reference_generation());
        let contract = self.negotiated_contract.map(|mut c| {
            c.hybrid_regions &= stage.source.supports_frame_regions();
            c
        });
        if size == self.source_size
            && generation == self.source_generation
            && contract == self.frame_contract
        {
            return false;
        }
        self.note_restart(&format!(
            "the source changed (size {}x{} -> {}x{}, capture generation {} -> {generation}, \
             frame contract {}): new encoder",
            self.source_size.width,
            self.source_size.height,
            size.width,
            size.height,
            self.source_generation,
            if contract == self.frame_contract {
                "same"
            } else {
                "changed"
            }
        ));
        self.frame_contract = contract;
        self.source_size = size;
        self.source_generation = generation;
        self.visible_rects = None;
        self.quality.size = self.fitted_size();
        self.invalidate_reference();
        self.rebind_input();
        true
    }
    /// The input reference moved (round 7, M1): input positions are
    /// fractions of the source as it lies now (`input_send::absolute`), so
    /// only another source, its size or capture generation
    /// (`sync_source_reference`), a capture that stopped and resumed, or a
    /// family layout change it; a new encoder or picture group does not.
    /// Input waits for a presented picture of the new reference.
    pub(super) fn rebind_input(&mut self) {
        self.work.invalidate_reference();
        self.presentation.invalidate(self.next_frame_id);
    }
}
