//! Video census: metadata only.
//!
//! A video census row is the complete evidentiary basis the screen
//! is allowed to see for a scene: identity, title, credits
//! (performers, studio), release facts, namespaced tags, and the
//! cast coding read from the scene's own metadata. Census never
//! touches scene content; in this build the only provider is a
//! fixture provider, and the trait is the seam where a
//! metadata-API provider would land — behind the same screen,
//! never ahead of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::census::CastCoding;
use crate::error::Error;
use crate::video_descriptor::VideoSourceDescriptor;
use crate::video_tags::NamespacedVideoTag;

/// One scene's census record: metadata only, no content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoCensusRow {
    /// The scene's ID at the source.
    pub id: String,
    /// The scene's title.
    pub title: String,
    /// Performer names.
    pub performers: Vec<String>,
    /// Studio name, where the source records one.
    pub studio: Option<String>,
    /// Release date as the source records it (ISO date text).
    pub release_date: Option<String>,
    /// Duration in seconds, where the source records it.
    pub duration_seconds: Option<u64>,
    /// Namespaced tags (the screening evidence).
    pub tags: Vec<NamespacedVideoTag>,
    /// Cast coding read from the metadata (an input to the screen,
    /// never its conclusion).
    pub cast_coding: CastCoding,
}

/// A source of video census metadata. Implementations answer
/// metadata questions only; there is deliberately no content method
/// on this trait.
pub trait VideoMetadataProvider {
    /// Return the census row for `id`, or `None` when the source has
    /// no such scene.
    ///
    /// # Errors
    /// Returns [`Error`] when the provider cannot answer.
    fn metadata_for(
        &self,
        descriptor: &VideoSourceDescriptor,
        id: &str,
    ) -> Result<Option<VideoCensusRow>, Error>;
}

/// A provider backed by fixture metadata, for dry runs and tests.
/// This is the only provider in this build: where a real source's
/// metadata API requires an account token, the census dry-run stops
/// here, on fixtures, and the token stays an Owner-hands
/// prerequisite.
#[derive(Debug, Clone, Default)]
pub struct VideoFixtureProvider {
    rows: BTreeMap<String, VideoCensusRow>,
}

impl VideoFixtureProvider {
    /// Build a fixture provider from its JSON form: an array of
    /// video census rows.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed fixture data.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let rows: Vec<VideoCensusRow> =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        let mut map = BTreeMap::new();
        for row in rows {
            map.insert(row.id.clone(), row);
        }
        Ok(VideoFixtureProvider { rows: map })
    }
}

impl VideoMetadataProvider for VideoFixtureProvider {
    fn metadata_for(
        &self,
        _descriptor: &VideoSourceDescriptor,
        id: &str,
    ) -> Result<Option<VideoCensusRow>, Error> {
        Ok(self.rows.get(id).cloned())
    }
}

/// The result of a video census run: the descriptor it ran under
/// and one row per found ID, in request order. Metadata only, by
/// construction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VideoCensusManifest {
    /// The source id the census ran under.
    pub source_id: String,
    /// The census rows, in ID-list order.
    pub rows: Vec<VideoCensusRow>,
    /// IDs the provider had no metadata for, in request order.
    pub missing: Vec<String>,
}

/// Run a video census: for each ID, ask the provider for metadata.
/// Nothing else happens in a census — no screening, no fetching.
/// ID lists are parsed by the shared [`crate::census::parse_id_list`]
/// under the descriptor's batch bound.
///
/// # Errors
/// Returns [`Error`] when the provider fails.
pub fn run_video_census<P: VideoMetadataProvider>(
    provider: &P,
    descriptor: &VideoSourceDescriptor,
    ids: &[String],
) -> Result<VideoCensusManifest, Error> {
    let mut rows = Vec::new();
    let mut missing = Vec::new();
    for id in ids {
        match provider.metadata_for(descriptor, id)? {
            Some(row) => rows.push(row),
            None => missing.push(id.clone()),
        }
    }
    Ok(VideoCensusManifest {
        source_id: descriptor.source_id.clone(),
        rows,
        missing,
    })
}
