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

pub use self::core::announce::{announcement, AnnounceFacts};
pub use self::core::display::{announced_settings, display_other, last_name, DisplayNames};
pub use self::core::edit_apply::{
    apply_edit, changes_between, edit_changes, key_values, parse_view, EditContext,
};
pub use self::core::edit_rule::{may_confirm, moves, reads, required_rights, writes, Requirement};
pub use self::core::invert::{
    announced_status, block_for_display, counts_for, failure_name, invert, invert_status, view_from,
};
pub use self::core::pair::{pair_key, place_digest, winner};
pub use self::core::sides::{counterpart_sides, locator, vault_on_share, ShareSide};
pub use self::core::types::{
    DeviceRef, KeyChange, OtherSide, PartnerAction, PartnerAnnouncement, PartnerCommand,
    PartnerRecord, PartnerResult, PartnerStatus, Relation, Rights, RunCauseWire, Side,
};
