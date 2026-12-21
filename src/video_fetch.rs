//! Video fetch planning: the only consumer of a video screen
//! clearance.
//!
//! [`VideoFetchPlan::for_item`] takes a [`ClearedVideoItem`] — the
//! capability the video screen issues — and nothing else. There is
//! no constructor, function, or verb in this crate that turns an
//! unscreened video census row into a fetch plan; the type system
//! refuses it at compile time:
//!
//! ```compile_fail
//! use doujin_descriptor::video_census::VideoCensusRow;
//! use doujin_descriptor::video_descriptor::VideoSourceDescriptor;
//! use doujin_descriptor::video_fetch::VideoFetchPlan;
//!
//! fn plan(descriptor: &VideoSourceDescriptor, row: VideoCensusRow) {
//!     // A census row is not a clearance; this does not compile.
//!     let _ = VideoFetchPlan::for_item(descriptor, row);
//! }
//! ```
//!
//! A plan is still not a download: executing plans against cleared
//! scenes belongs to the estate's acquisition transport (Seahawk's
//! `seahawk_acquire` lane), which re-verifies provenance and hashes
//! on arrival. This crate performs no network I/O at all.

use serde::Serialize;

use crate::error::Error;
use crate::video_descriptor::VideoSourceDescriptor;
use crate::video_formatter;
use crate::video_screen::ClearedVideoItem;

/// A fetch plan for one cleared scene: where its content lives at
/// the source and what it will be named on arrival. Producible only
/// from a [`ClearedVideoItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VideoFetchPlan {
    /// The source the plan runs against.
    pub source_id: String,
    /// The scene's ID.
    pub item_id: String,
    /// The item endpoint rendered for this scene.
    pub endpoint: String,
    /// The arrival name rendered from the descriptor's naming
    /// template against the *screened* metadata.
    pub naming: String,
    /// The screen record reference the plan rests on.
    pub screen_reason: String,
}

impl VideoFetchPlan {
    /// Plan a fetch for a cleared scene under a video descriptor.
    ///
    /// # Errors
    /// Returns [`Error`] when the descriptor has no item endpoint or
    /// when the naming template fails to render.
    pub fn for_item(
        descriptor: &VideoSourceDescriptor,
        item: ClearedVideoItem,
    ) -> Result<Self, Error> {
        let row = item.row();
        let item_endpoint = descriptor.endpoints.item.as_deref().ok_or_else(|| {
            Error::descriptor(
                "no_item_endpoint",
                "descriptor records no item endpoint; planning refused",
            )
        })?;
        let naming = video_formatter::format_video_name(&descriptor.naming_template, row)?;
        Ok(VideoFetchPlan {
            source_id: descriptor.source_id.clone(),
            item_id: row.id.clone(),
            endpoint: item_endpoint.replace("{id}", &row.id),
            naming,
            screen_reason: item.record().reason.clone(),
        })
    }
}
