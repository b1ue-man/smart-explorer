//! Two-sided sync setups (plan `docs/plaene/2026-12-12-zweiseitige-syncs`;
//! user 2026-12-12: „wenn ein sync mit einem direct share oder eben via
//! gruppe einem gerät besteht, müssen die syncs auch auf dem gegengeräd
//! automatisch angelegt werden und verwaltbar sein“).
//!
//! - The device that stores a setup coordinates it (C1); every device a
//!   Share side of it names holds a counterpart: the setup from its own
//!   view, outside `sync/jobs/`, so it never runs there (C3).
//! - The coordinator announces counterparts and receives their commands
//!   through the Share host of the counterpart device (C4); commands obey
//!   the field rule R-SEC with the device's rights on the other side (C5).
//! - Two setups of one folder pair do not both run (C6).

mod core;
mod os;

pub use self::core::announce::{announcement, AnnounceFacts};
pub use self::core::display::{announced_settings, display_other, last_name, DisplayNames};
pub use self::core::edit_apply::{
    apply_edit, changes_between, edit_changes, key_values, parse_view, EditContext,
};
pub use self::core::edit_rule::{may_confirm, moves, reads, required_rights, writes, Requirement};
pub use self::core::invert::{
    announced_status, block_for_display, counts_for, failure_name, invert, invert_status, view_from,
};
pub use self::core::pair::{holder, known_pair, pair_key, place_digest, winner};
pub use self::core::recent::{RecentIds, RECENT_IDS};
pub use self::core::sides::{counterpart_sides, locator, vault_on_share, ShareSide};
pub use self::core::types::{
    DeviceRef, KeyChange, OtherSide, PartnerAction, PartnerAnnouncement, PartnerCommand,
    PartnerRecord, PartnerResult, PartnerStatus, Relation, Rights, RunCauseWire, Side,
};
pub use self::os::commands::{can_forget, forget_local, send_action};
pub(crate) use self::os::coordinator::Coordinator;
pub use self::os::link_store::{held_reason, own_notes, record_hold};
pub(crate) use self::os::outbox::enqueue_at;
pub use self::os::outbox::{
    enqueue, pending, pending_values, results, settle, valid_request_id, MAX_PENDING, MAX_RESULTS,
};
pub use self::os::places::{local_digest, normal_form};
pub use self::os::rights::is_current_peer;
/// Run and cancel requests (C7): `run_requests::write`, `take_all`, ….
pub use self::os::run_requests;
pub use self::os::run_requests::{
    RequestOutcome, RunAction, RunRequest, LOCAL as RUN_LOCAL, RUN_REQUESTS_DIR,
};
pub use self::os::store::{
    coordinator_key, valid_epoch, valid_job_id, Applied, Limits, PartnerLoad, PartnerStore,
    Refusal, Update, PARTNER_DIR, STALE_AFTER_MS,
};
pub use crate::daemon::request_local;
