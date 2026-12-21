//! # doujin-descriptor
//!
//! Declarative, non-executable source descriptors for the estate
//! doujin corpus pipeline, plus the pipeline stages that consume them.
//!
//! ## The invariant
//!
//! The pipeline order — descriptor → metadata census → fail-closed
//! age screen → fetch — is encoded in the types, not in convention:
//!
//! - A [`SourceDescriptor`] is pure data. It cannot fetch or execute
//!   anything, and validation rejects descriptors carrying executable
//!   payloads or claiming a source they do not describe.
//! - A census produces [`CensusRow`]s: metadata only.
//! - The [`Screen`] is the only producer of [`ClearedItem`], and only
//!   for rows it determined `Cleared`. Indeterminate rows fail closed.
//! - [`FetchPlan::for_item`] accepts a [`ClearedItem`] and nothing
//!   else. There is no path from an unscreened row to a fetch plan:
//!
//! ```compile_fail
//! use doujin_descriptor::census::CensusRow;
//! use doujin_descriptor::fetch::FetchPlan;
//! use doujin_descriptor::descriptor::SourceDescriptor;
//!
//! fn plan(descriptor: &SourceDescriptor, row: CensusRow) {
//!     // A census row is not a clearance; this does not compile.
//!     let _ = FetchPlan::for_item(descriptor, row);
//! }
//! ```
//!
//! This crate performs no network I/O. Executing a fetch plan belongs
//! to the estate's acquisition transport for already-cleared works.
//!
//! ## Organizer Phase 3: video sources + identify descriptors
//!
//! The `video_*` modules generalize the same contract sideways to
//! video sources: a [`VideoSourceDescriptor`] is pure data, a video
//! census produces [`VideoCensusRow`]s, the [`VideoScreen`] runs the
//! *same* two determination layers as the doujin screen (one shared
//! implementation, [`Screen::evaluate_fields`]), and
//! [`VideoFetchPlan::for_item`] accepts a [`ClearedVideoItem`] and
//! nothing else:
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
//! The [`identify`] module holds the stash-box-class identify
//! descriptors: **written but not enabled**. It defines the query
//! document, the response shape, and the provenance record an
//! identification would produce — and contains no executor. No code
//! path in this crate can transmit a query; identification behaviour
//! is proven only against recorded fixture responses, and every
//! [`IdentificationRecord`] this build can mint is marked
//! `NotExecuted`, the only variant of its status type.

#![forbid(unsafe_code)]

pub mod census;
pub mod descriptor;
pub mod error;
pub mod fetch;
pub mod formatter;
pub mod identify;
pub mod screen;
pub mod tags;
pub mod video_census;
pub mod video_descriptor;
pub mod video_fetch;
pub mod video_formatter;
pub mod video_screen;
pub mod video_tags;

pub use census::{CensusManifest, CensusRow};
pub use descriptor::SourceDescriptor;
pub use error::Error;
pub use fetch::FetchPlan;
pub use identify::{
    FingerprintSet, IdentificationRecord, IdentificationStatus, IdentifyDescriptor, IdentifyQuery,
    IdentifyResponse,
};
pub use screen::{Blocklist, ClearedItem, Determination, Screen, ScreenRecord};
pub use video_census::{VideoCensusManifest, VideoCensusRow};
pub use video_descriptor::VideoSourceDescriptor;
pub use video_fetch::VideoFetchPlan;
pub use video_screen::{ClearedVideoItem, VideoScreen};
