//! Per-generation single flight. No process or session query under the
//! global mutex. A late initializer cannot overwrite a warm-up/replacement.
use super::{CodecOffer, OFFERS_FRESH};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

struct Entry {
    generation: String,
    value: OnceLock<(Instant, Vec<CodecOffer>)>,
}

pub(super) struct Offers(Mutex<Option<Arc<Entry>>>);

impl Offers {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub(super) fn replace(&self, generation: &str, offers: Vec<CodecOffer>) {
        let fresh = Arc::new(Entry {
            generation: generation.into(),
            value: OnceLock::from((Instant::now(), offers)),
        });
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(fresh);
    }

    pub(super) fn get(
        &self,
        generation: &str,
        query: impl FnOnce() -> Vec<CodecOffer>,
        current: impl Fn(&str) -> bool,
    ) -> Vec<CodecOffer> {
        let entry = {
            let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = slot.as_ref().filter(|entry| {
                entry.generation == generation
                    && entry.value.get().is_none_or(|(at, _)| at.elapsed() < OFFERS_FRESH)
            }) {
                entry.clone()
            } else {
                let fresh = Arc::new(Entry {
                    generation: generation.into(),
                    value: OnceLock::new(),
                });
                *slot = Some(fresh.clone());
                fresh
            }
        };
        let (_, offers) = entry.value.get_or_init(|| {
            let offers = query();
            (Instant::now(), offers)
        });
        if !current(generation) {
            let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if slot.as_ref().is_some_and(|active| Arc::ptr_eq(active, &entry)) {
                *slot = None;
            }
            return vec![CodecOffer::tiles()];
        }
        offers.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_task_codec_query_releases_cache_and_rejects_stale_results() {
        let offers = Offers::new();
        let result = offers.get("first", || {
            assert!(offers.0.try_lock().is_ok());
            offers.replace("second", vec![CodecOffer::tiles()]);
            Vec::new()
        }, |_| false);
        assert_eq!(result.len(), 1);
        let cached = offers.get("second", || unreachable!(), |_| true);
        assert_eq!(cached.len(), 1);
    }
}
