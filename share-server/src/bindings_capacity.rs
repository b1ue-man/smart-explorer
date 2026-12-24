//! Global, source and network limits of the client registrations (E-v2-1, R2).
//!
//! A registration that a reached limit refuses, and that no older client may
//! displace, is refused before anything is bound: it binds no device id, takes no
//! token of the new-binding rate limiter and writes no copy of the bindings.

use super::{RegistrationError, State};
use crate::limits::SourceKey;
use crate::Writer;

/// A proven connection keeps its place across binding persistence and
/// displacement. Only this state lock protects the exchange for a live slot.
pub(crate) struct Pending {
    pub(super) key: iroh_base::PublicKey,
    pub(super) source: SourceKey,
    pub(super) victim: Option<u64>,
}

pub(super) struct Reservation<'a> {
    state: &'a std::sync::Arc<std::sync::Mutex<State>>,
    id: Option<u64>,
}

impl<'a> Reservation<'a> {
    pub(super) fn new(state: &'a std::sync::Arc<std::sync::Mutex<State>>) -> Self {
        Self { state, id: None }
    }

    pub(super) fn release_locked(&mut self, state: &mut State) {
        if let Some(id) = self.id.take() {
            state.registering.remove(&id);
        }
    }

    pub(super) fn hold_locked(&mut self, state: &mut State, pending: Pending) {
        let mut id = 0;
        while state.registering.contains_key(&id) {
            id += 1;
        }
        state.registering.insert(id, pending);
        self.id = Some(id);
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            super::lock_state(self.state).registering.remove(&id);
        }
    }
}

pub(super) struct Capacity {
    pub(super) full: bool,
    pub(super) source_full: bool,
    pub(super) network_full: bool,
    reserved: std::collections::HashSet<u64>,
}

impl Capacity {
    pub(super) fn of(state: &State, source: SourceKey) -> Self {
        let limits = state.policy.limits;
        let reserved: std::collections::HashSet<u64> = state.registering.values()
            .filter_map(|slot| slot.victim).collect();
        let mut total = state.clients.len();
        let mut same_source = 0;
        let mut same_network = 0;
        for client in state.clients.values() {
            same_source += usize::from(client.source == source);
            same_network += usize::from(client.source.network() == source.network());
        }
        // Until cleanup a victim still occupies its own source and network.
        // Overlap its slot with the reservation only in the same scope.
        for slot in state.registering.values() {
            let replaced = slot.victim
                .and_then(|id| state.clients.get(&id))
                .map(|client| client.source);
            total += usize::from(replaced.is_none());
            if slot.source == source && replaced != Some(source) {
                same_source += 1;
            }
            if slot.source.network() == source.network()
                && replaced.and_then(SourceKey::network) != source.network()
            {
                same_network += 1;
            }
        }
        Self {
            reserved,
            full: total >= limits.max_clients,
            source_full: source.has_internal_source_limit()
                && same_source >= limits.max_clients_per_source,
            network_full: source.network().is_some()
                && same_network >= limits.max_clients_per_network,
        }
    }

    /// Whether one of the three limits is reached.
    pub(super) fn any(&self) -> bool {
        self.full || self.source_full || self.network_full
    }

    /// The refusal without a displacement: `Full` for the global limit, else `SourceFull`.
    pub(super) fn refusal(&self) -> RegistrationError {
        if self.full {
            RegistrationError::Full
        } else {
            RegistrationError::SourceFull
        }
    }
}

/// One victim must satisfy every full scope (source implies network).
/// Prefer the impostor that this login must evict anyway. A concurrent
/// registration may not promise the same slot twice.
pub(super) fn displacement(
    state: &State,
    device_id: &str,
    source: SourceKey,
    capacity: &Capacity,
) -> Option<(u64, Writer)> {
    state.clients.iter()
        .filter(|(id, client)| client.identity.proven().is_none() && !capacity.reserved.contains(*id))
        .filter(|(_, client)| !capacity.source_full || client.source == source)
        .filter(|(_, client)| !capacity.network_full || client.source.network() == source.network())
        .min_by_key(|(id, client)| {
            let subscribed = !client.direct_lookup_ids.is_empty()
                || !client.watched_lookup_ids.is_empty()
                || !client.rooms.is_empty();
            (client.device_id != device_id, subscribed, **id)
        })
        .map(|(id, client)| (*id, client.writer.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{register_client_with_identity, ClientIdentity};
    use std::sync::{Arc, Mutex};

    #[test]
    fn in_flight_binding_reserves_key_and_capacity_until_drop() {
        let state = Arc::new(Mutex::new(State::default()));
        let mut slot = Reservation::new(&state);
        let source = SourceKey::Ipv4([192, 0, 2, 1]);
        let key = iroh_base::SecretKey::from_bytes(&[9; 32]).public();
        {
            let mut locked = super::super::lock_state(&state);
            locked.policy.limits.max_clients_per_key = 1;
            locked.policy.limits.max_clients = 1;
            slot.hold_locked(&mut locked, Pending { key, source, victim: None });
            assert!(Capacity::of(&locked, source).full);
        }
        let register = || {
            let (writer, _out) = Writer::test_raw_channel(4);
            register_client_with_identity(
                &state, writer, source, "second".into(), Default::default(), ClientIdentity::Proven(key),
            )
        };
        assert_eq!(register(), Err(RegistrationError::KeyFull));
        assert!(super::super::lock_state(&state).bindings.is_new_device("second"));
        drop(slot);
        assert!(register().is_ok());
        let mut locked = super::super::lock_state(&state);
        assert!(locked.registering.is_empty());
        locked.policy.limits.max_clients_per_source = 1;
        let victim = locked.next_id;
        locked.clients.get_mut(&victim).unwrap().identity = ClientIdentity::Legacy;
        let replacing = SourceKey::Ipv4([192, 0, 2, 2]);
        slot = Reservation::new(&state);
        slot.hold_locked(&mut locked, Pending { key, source: replacing, victim: Some(victim) });
        assert!(Capacity::of(&locked, source).source_full);
        assert!(Capacity::of(&locked, replacing).source_full);
        slot.release_locked(&mut locked);
    }
}
