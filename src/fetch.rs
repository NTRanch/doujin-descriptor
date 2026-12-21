//! Fetch planning: the only consumer of a screen clearance.
//!
//! [`FetchPlan::for_item`] takes a [`ClearedItem`] — the capability the
//! screen issues — and nothing else. There is no constructor, function,
//! or verb in this crate that turns an unscreened census row into a
//! fetch plan; the type system refuses it at compile time.
//!
//! A plan is still not a download: executing plans against cleared
//! works belongs to the estate's acquisition transport (Seahawk's
//! `seahawk_acquire` lane, per the corpus skill), which re-verifies
//! provenance and hashes on arrival. This crate performs no network
//! I/O at all.

use serde::Serialize;

use crate::descriptor::SourceDescriptor;
use crate::error::Error;
use crate::formatter;
use crate::screen::ClearedItem;

/// A fetch plan for one cleared work: where its content lives at the
/// source and what it will be named on arrival. Producible only from a
/// [`ClearedItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FetchPlan {
    /// The source the plan runs against.
    pub source_id: String,
    /// The work's ID.
    pub item_id: String,
    /// The gallery endpoint rendered for this work.
    pub endpoint: String,
    /// The arrival name rendered from the descriptor's naming template
    /// against the *screened* metadata.
    pub naming: String,
    /// The screen record reference the plan rests on.
    pub screen_reason: String,
}

impl FetchPlan {
    /// Plan a fetch for a cleared item under a descriptor.
    ///
    /// # Errors
    /// Returns [`Error`] when the descriptor has no gallery endpoint
    /// or when the naming template fails to render.
    pub fn for_item(descriptor: &SourceDescriptor, item: ClearedItem) -> Result<Self, Error> {
        let row = item.row();
        let gallery = descriptor.endpoints.gallery.as_deref().ok_or_else(|| {
            Error::descriptor(
                "no_gallery_endpoint",
                "descriptor records no gallery endpoint; planning refused",
            )
        })?;
        let naming = formatter::format_name(&descriptor.naming_template, row)?;
        Ok(FetchPlan {
            source_id: descriptor.source_id.clone(),
            item_id: row.id.clone(),
            endpoint: gallery.replace("{id}", &row.id),
            naming,
            screen_reason: item.record().reason.clone(),
        })
    }
}
