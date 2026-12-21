//! Census: metadata only.
//!
//! A census row is the complete evidentiary basis the screen is allowed
//! to see: identity, titles, credits, namespaced tags, and the cast
//! coding read from the work's own metadata. Census never touches work
//! content; in this build the only provider is a fixture provider, and
//! the trait is the seam where a metadata-API provider would land —
//! behind the same screen, never ahead of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::descriptor::SourceDescriptor;
use crate::error::Error;
use crate::tags::NamespacedTag;

/// Hard cap on IDs accepted in one batch.
pub const IDS_MAX: u32 = 10_000;

/// How the work's cast reads on the work's own metadata evidence.
/// This is an input to the screen, never its conclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastCoding {
    /// Unambiguously adult-coded on the metadata evidence.
    Adult,
    /// Reads both ways; the screen must fail closed.
    Ambiguous,
    /// The metadata carries no usable cast evidence.
    Unknown,
}

/// One work's census record: metadata only, no content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CensusRow {
    /// The work's ID at the source.
    pub id: String,
    /// The work's title.
    pub title: String,
    /// The translated title, if the source records one.
    pub translated_title: Option<String>,
    /// Artist names.
    pub artists: Vec<String>,
    /// Group/circle names.
    pub groups: Vec<String>,
    /// Favourite count where the source exposes one.
    pub favourites: u64,
    /// Namespaced tags (the screening evidence).
    pub tags: Vec<NamespacedTag>,
    /// Cast coding read from the metadata.
    pub cast_coding: CastCoding,
}

/// A source of census metadata. Implementations answer metadata
/// questions only; there is deliberately no content method on this
/// trait.
pub trait MetadataProvider {
    /// Return the census row for `id`, or `None` when the source has
    /// no such work.
    ///
    /// # Errors
    /// Returns [`Error`] when the provider cannot answer.
    fn metadata_for(
        &self,
        descriptor: &SourceDescriptor,
        id: &str,
    ) -> Result<Option<CensusRow>, Error>;
}

/// A provider backed by fixture metadata, for dry runs and tests.
/// This is the only provider in the v0.1 build: where a real source's
/// metadata API requires an account token, the census dry-run stops
/// here, on fixtures, and the token stays an Owner-hands prerequisite.
#[derive(Debug, Clone, Default)]
pub struct FixtureProvider {
    rows: BTreeMap<String, CensusRow>,
}

impl FixtureProvider {
    /// Build a fixture provider from its JSON form: an array of census
    /// rows.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed fixture data.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let rows: Vec<CensusRow> =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        let mut map = BTreeMap::new();
        for row in rows {
            map.insert(row.id.clone(), row);
        }
        Ok(FixtureProvider { rows: map })
    }
}

impl MetadataProvider for FixtureProvider {
    fn metadata_for(
        &self,
        _descriptor: &SourceDescriptor,
        id: &str,
    ) -> Result<Option<CensusRow>, Error> {
        Ok(self.rows.get(id).cloned())
    }
}

/// The result of a census run: the descriptor it ran under and one row
/// per found ID, in request order. Metadata only, by construction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CensusManifest {
    /// The source id the census ran under.
    pub source_id: String,
    /// The census rows, in ID-list order.
    pub rows: Vec<CensusRow>,
    /// IDs the provider had no metadata for, in request order.
    pub missing: Vec<String>,
}

/// Parse an ID-list batch manifest (one ID per line).
///
/// # Errors
/// Returns [`Error`] when the list exceeds the descriptor's batch bound
/// or an ID is malformed. Duplicate IDs are collapsed, order preserved.
pub fn parse_id_list(text: &str, ids_max: u32) -> Result<Vec<String>, Error> {
    assert!(
        ids_max > 0,
        "ids_max is validated positive at descriptor load"
    );
    let cap = ids_max.min(IDS_MAX);
    let mut ids: Vec<String> = Vec::new();
    for line in text.lines() {
        let id = line.trim();
        if id.is_empty() {
            continue;
        }
        if id.len() > 64
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(Error::batch(&format!("malformed id in batch: {id}")));
        }
        if !ids.iter().any(|seen| seen == id) {
            ids.push(id.to_string());
        }
        if ids.len() > cap as usize {
            return Err(Error::batch("batch exceeds the descriptor's ids_max bound"));
        }
    }
    Ok(ids)
}

/// Run a census: for each ID, ask the provider for metadata. Nothing
/// else happens in a census — no screening, no fetching.
///
/// # Errors
/// Returns [`Error`] when the provider fails.
pub fn run_census<P: MetadataProvider>(
    provider: &P,
    descriptor: &SourceDescriptor,
    ids: &[String],
) -> Result<CensusManifest, Error> {
    let mut rows = Vec::new();
    let mut missing = Vec::new();
    for id in ids {
        match provider.metadata_for(descriptor, id)? {
            Some(row) => rows.push(row),
            None => missing.push(id.clone()),
        }
    }
    Ok(CensusManifest {
        source_id: descriptor.source_id.clone(),
        rows,
        missing,
    })
}
