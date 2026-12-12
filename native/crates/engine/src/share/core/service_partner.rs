//! Coordinator-side access. Both calls use the live pinned job backend,
//! independently of the peer's ability to initiate a session back to us.
use super::{
    peer_partner,
    service::ShareService,
    types::{PeerOpenTarget, ShareScope},
    wire::{FsPartnerUpdate, PartnerEvent, PartnerReply},
};
use crate::partner::Relation;
use crate::vfs::ChangeSubscription;

impl ShareService {
    pub fn partner_update_for_target(
        &self,
        target: &PeerOpenTarget,
        device_id: &str,
        public_key: &str,
        mut update: FsPartnerUpdate,
    ) -> Result<PartnerReply, String> {
        let endpoint = self.endpoint_for_target(target)?;
        if endpoint.presence.device_id != device_id || endpoint.presence.public_key != public_key {
            return Err("Gegengerät hat sich inzwischen geändert".into());
        }
        if let Some(record) = &mut update.record {
            // A persisted locator may name the local room profile. Only
            // its actual room ID identifies the session at the other end.
            match (&mut record.relation, target, &endpoint.scope) {
                (Relation::Direct, PeerOpenTarget::Direct { .. }, ShareScope::Direct { .. }) => {}
                (
                    Relation::Room { room_id },
                    PeerOpenTarget::RoomDevice { room_id: local, .. },
                    ShareScope::Room { room_id: actual },
                ) if room_id.as_str() == local || room_id.as_str() == actual => {
                    room_id.clone_from(actual);
                }
                _ => return Err("Gegenstück und Share-Beziehung stimmen nicht überein".into()),
            }
        }
        peer_partner::update(&self.live_backend(endpoint, target), update)
            .map_err(|error| error.to_string())
    }

    /// Keep the subscription for the lifetime of the link. A disconnected
    /// receiver signals a lost stream; the next subscription replays all
    /// commands the peer has not yet received results for.
    pub fn partner_watch_for_target(
        &self,
        target: &PeerOpenTarget,
        device_id: &str,
        public_key: &str,
        tx: crossbeam_channel::Sender<PartnerEvent>,
    ) -> Result<ChangeSubscription, String> {
        let endpoint = self.endpoint_for_target(target)?;
        if endpoint.presence.device_id != device_id || endpoint.presence.public_key != public_key {
            return Err("Gegengerät hat sich inzwischen geändert".into());
        }
        peer_partner::watch(self.live_backend(endpoint, target), tx)
            .map_err(|error| error.to_string())
    }
}
