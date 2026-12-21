//! Identify descriptors: fingerprint-based remote identification,
//! **written but not enabled** (Organizer Phase 3, activation
//! withheld).
//!
//! A stash-box-class identify service takes fingerprints of held
//! files (hash-out) and returns crowd-sourced scene metadata
//! (metadata-in); the files themselves never move. This module
//! defines the *descriptor* for such a box, the *query document*
//! that would be sent, the *response document* shape, and the
//! provenance record an identification would produce.
//!
//! **There is no executor.** Nothing in this crate — and nothing in
//! this module — transmits a query, opens a socket, or holds a code
//! path that could. The crate's dependency set (serde +
//! serde_json, nothing else) contains no HTTP client, and the only
//! response entry point is [`IdentifyDescriptor::
//! parse_recorded_response`], which consumes a response document
//! recorded to a local fixture. Identification behaviour is proven
//! against those fixtures only. Enabling a live query path is a
//! separate Owner ruling and a separate build; it is not a flag in
//! this code. The activation boundary is specified in
//! `SPEC-VIDEO.md` §5.
//!
//! Consequently the only status an [`IdentificationRecord`] can
//! carry in this build is
//! [`IdentificationStatus::NotExecuted`] — the type has no other
//! variant, so a record claiming an executed identification cannot
//! be represented, let alone produced.

use serde::{Deserialize, Serialize};

use crate::descriptor::{
    check_template_host, reject_executable_markers, validate_rate_limit, KnownSource, RateLimit,
    DESCRIPTOR_BYTES_MAX,
};
use crate::error::Error;

/// The `kind` value every identify descriptor must carry.
pub const IDENTIFY_DESCRIPTOR_KIND: &str = "identify_box";

/// The only identify descriptor schema version this build accepts.
pub const IDENTIFY_SCHEMA_VERSION: u32 = 1;

/// The only identify query document version this build emits.
pub const QUERY_SCHEMA_VERSION: u32 = 1;

/// Maximum accepted recorded-response size, in bytes.
pub const RESPONSE_BYTES_MAX: usize = 256 * 1024;

/// Hard cap on matches accepted in one response, whatever a
/// descriptor declares.
pub const MATCHES_MAX: u32 = 64;

/// Maximum length, in bytes, of any one string inside a match.
pub const MATCH_STRING_BYTES_MAX: usize = 512;

/// Maximum performers accepted in one match.
pub const MATCH_PERFORMERS_MAX: usize = 64;

/// Maximum duration, in seconds, a query may declare (one week).
pub const DURATION_SECONDS_MAX: u64 = 604_800;

/// Fingerprint kinds an identify box may accept.
pub const FINGERPRINT_KINDS: &[&str] = &["oshash", "phash", "sha256"];

/// The identify-box registry. Adding a box to the estate means
/// adding its registry row here, in code review — never in a
/// descriptor file. Registration records that a box *could* be
/// described; it enables nothing.
pub const IDENTIFY_KNOWN_BOXES: &[KnownSource] = &[
    KnownSource {
        id: "stashdb",
        hosts: &["stashdb.org"],
    },
    KnownSource {
        id: "tpdb",
        hosts: &["api.theporndb.net"],
    },
];

/// Look up an identify box in the registry by id.
pub fn known_identify_box(id: &str) -> Option<&'static KnownSource> {
    IDENTIFY_KNOWN_BOXES.iter().find(|s| s.id == id)
}

/// A set of Phase 1 fingerprints for one held file, in the shapes
/// the corpus-fingerprint crate emits: OSHash and phash as 16
/// lowercase hex digits (64-bit values), SHA-256 as 64 hex digits.
/// Values are data at this boundary — validated for shape, never
/// recomputed here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FingerprintSet {
    /// OSHash value (16 hex digits), if computed.
    pub oshash: Option<String>,
    /// Perceptual hash value (16 hex digits), if computed.
    pub phash: Option<String>,
    /// SHA-256 checksum (64 hex digits), if computed.
    pub sha256: Option<String>,
}

impl FingerprintSet {
    /// Validate the set: at least one identifying hash (OSHash or
    /// phash — a checksum alone is an exact-identity value, not an
    /// identify key) and every present value in shape.
    ///
    /// # Errors
    /// Returns [`Error`] with code `fingerprint_missing` or
    /// `fingerprint_shape`.
    pub fn validate(&self) -> Result<(), Error> {
        if self.oshash.is_none() && self.phash.is_none() {
            return Err(Error::descriptor(
                "fingerprint_missing",
                "an identify query needs an oshash or a phash; a checksum alone does not identify",
            ));
        }
        for (value, len) in [
            (self.oshash.as_deref(), 16),
            (self.phash.as_deref(), 16),
            (self.sha256.as_deref(), 64),
        ] {
            if let Some(v) = value
                && (v.len() != len || !v.chars().all(|c| c.is_ascii_hexdigit()))
            {
                return Err(Error::descriptor(
                    "fingerprint_shape",
                    "fingerprint value is not hex of the expected length",
                ));
            }
        }
        Ok(())
    }

    /// The kinds present in this set, in registry order.
    #[must_use]
    pub fn kinds_present(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.oshash.is_some() {
            out.push("oshash");
        }
        if self.phash.is_some() {
            out.push("phash");
        }
        if self.sha256.is_some() {
            out.push("sha256");
        }
        out
    }
}

/// Endpoint template for an identify box. The query endpoint is
/// *recorded* by the descriptor; this crate never dereferences it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifyEndpoints {
    /// The endpoint a query document would be posted to, if
    /// identification were ever activated.
    pub query: String,
}

/// A complete identify descriptor. Construct via
/// [`IdentifyDescriptor::parse`] so validation always runs; the
/// fields are public for inspection only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifyDescriptor {
    /// Schema version; must equal [`IDENTIFY_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Descriptor family discriminator; must be `identify_box`.
    pub kind: String,
    /// Canonical box id; must exist in [`IDENTIFY_KNOWN_BOXES`].
    pub box_id: String,
    /// Human-readable box name.
    pub display_name: String,
    /// Endpoint template (recorded, never dereferenced).
    pub endpoints: IdentifyEndpoints,
    /// Fingerprint kinds this box accepts (subset of
    /// [`FINGERPRINT_KINDS`], non-empty, no duplicates).
    pub fingerprint_kinds: Vec<String>,
    /// Whether the box requires an API key. Keys are an Owner-hands
    /// prerequisite: this crate never requests, stores, or handles
    /// one.
    pub requires_api_key: bool,
    /// Rate-limit posture a future executor would have to honour.
    pub rate_limit: RateLimit,
    /// Maximum matches accepted in one response (1..=[`MATCHES_MAX`]).
    pub max_matches: u32,
}

impl IdentifyDescriptor {
    /// Parse and validate an identify descriptor from its JSON text
    /// form.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed JSON, on a wrong `kind`, on
    /// any executable payload (unknown field or marker string), on
    /// an unknown or misdescribed box, and on any shape violation.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > DESCRIPTOR_BYTES_MAX {
            return Err(Error::descriptor(
                "descriptor_too_large",
                "descriptor exceeds the size bound",
            ));
        }
        let descriptor: IdentifyDescriptor =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        descriptor.validate()?;
        Ok(descriptor)
    }

    /// Validate a parsed identify descriptor.
    ///
    /// # Errors
    /// Returns [`Error`] naming the first violated rule.
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != IDENTIFY_SCHEMA_VERSION {
            return Err(Error::descriptor(
                "schema_version",
                "unsupported identify descriptor schema version",
            ));
        }
        if self.kind != IDENTIFY_DESCRIPTOR_KIND {
            return Err(Error::descriptor(
                "descriptor_kind",
                "descriptor kind is not identify_box",
            ));
        }
        let source = known_identify_box(&self.box_id).ok_or_else(|| {
            Error::descriptor("unknown_source", "box_id is not in the identify registry")
        })?;

        // Data-only enforcement: no string in the descriptor may
        // carry an executable marker.
        reject_executable_markers(&self.all_strings())?;

        // The descriptor must describe the box it claims: the query
        // endpoint's host must belong to that box's registry row.
        check_template_host(&self.endpoints.query, source, false)?;

        if self.fingerprint_kinds.is_empty() {
            return Err(Error::descriptor(
                "fingerprint_kinds",
                "fingerprint_kinds must not be empty",
            ));
        }
        let mut seen: Vec<&str> = Vec::new();
        for kind in &self.fingerprint_kinds {
            if !FINGERPRINT_KINDS.contains(&kind.as_str()) {
                return Err(Error::descriptor(
                    "fingerprint_kinds",
                    "unknown fingerprint kind",
                ));
            }
            if seen.contains(&kind.as_str()) {
                return Err(Error::descriptor(
                    "fingerprint_kinds",
                    "duplicate fingerprint kind",
                ));
            }
            seen.push(kind.as_str());
        }

        if self.max_matches == 0 || self.max_matches > MATCHES_MAX {
            return Err(Error::descriptor(
                "matches_bound",
                "max_matches is zero or beyond the hard cap",
            ));
        }

        validate_rate_limit(&self.rate_limit)?;

        Ok(())
    }

    /// Build the query document for one held file's fingerprints.
    /// This is a pure data transformation: the document is the exact
    /// JSON that *would* be sent if identification were activated.
    /// Building it sends nothing.
    ///
    /// # Errors
    /// Returns [`Error`] when the fingerprint set is invalid, when
    /// it carries a kind this box does not accept, or when the
    /// duration is beyond the bound.
    pub fn build_query(
        &self,
        fingerprints: FingerprintSet,
        duration_seconds: Option<u64>,
    ) -> Result<IdentifyQuery, Error> {
        fingerprints.validate()?;
        for kind in fingerprints.kinds_present() {
            if !self.fingerprint_kinds.iter().any(|k| k == kind) {
                return Err(Error::descriptor(
                    "fingerprint_kind",
                    "fingerprint set carries a kind this box does not accept",
                ));
            }
        }
        if let Some(d) = duration_seconds
            && (d == 0 || d > DURATION_SECONDS_MAX)
        {
            return Err(Error::descriptor(
                "duration_bound",
                "duration_seconds is zero or beyond the bound",
            ));
        }
        Ok(IdentifyQuery {
            schema_version: QUERY_SCHEMA_VERSION,
            box_id: self.box_id.clone(),
            fingerprints,
            duration_seconds,
        })
    }

    /// Parse a *recorded* response document — a response captured
    /// to a local fixture — into its typed shape, enforcing the
    /// size and shape bounds. This is the only response entry point
    /// in the crate; it consumes local data and performs no I/O.
    ///
    /// # Errors
    /// Returns [`Error`] on an oversized document, on malformed
    /// JSON, on unknown fields anywhere in the document, and on
    /// bound violations (match count, string lengths, performer
    /// count).
    pub fn parse_recorded_response(&self, text: &str) -> Result<IdentifyResponse, Error> {
        if text.len() > RESPONSE_BYTES_MAX {
            return Err(Error::descriptor(
                "response_too_large",
                "recorded response exceeds the size bound",
            ));
        }
        let response: IdentifyResponse =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        if response.matches.len() > self.max_matches as usize {
            return Err(Error::descriptor(
                "response_matches_bound",
                "recorded response carries more matches than the descriptor accepts",
            ));
        }
        for m in &response.matches {
            let strings = [
                Some(m.stash_id.as_str()),
                Some(m.title.as_str()),
                m.studio.as_deref(),
                m.release_date.as_deref(),
            ];
            for s in strings.into_iter().flatten() {
                if s.len() > MATCH_STRING_BYTES_MAX {
                    return Err(Error::descriptor(
                        "response_shape",
                        "a match string exceeds the length bound",
                    ));
                }
            }
            if m.performers.len() > MATCH_PERFORMERS_MAX {
                return Err(Error::descriptor(
                    "response_shape",
                    "a match carries more performers than the bound",
                ));
            }
            for p in &m.performers {
                if p.len() > MATCH_STRING_BYTES_MAX {
                    return Err(Error::descriptor(
                        "response_shape",
                        "a performer name exceeds the length bound",
                    ));
                }
            }
        }
        Ok(response)
    }

    fn all_strings(&self) -> Vec<&str> {
        let mut out = vec![
            self.kind.as_str(),
            self.box_id.as_str(),
            self.display_name.as_str(),
            self.endpoints.query.as_str(),
        ];
        for kind in &self.fingerprint_kinds {
            out.push(kind.as_str());
        }
        out
    }
}

/// The query document: the exact JSON an executor *would* post to
/// the box's query endpoint, if one existed and activation had been
/// ruled. In this build it is produced for inspection and fixture
/// testing only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifyQuery {
    /// Query document version; [`QUERY_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The box the query is addressed to.
    pub box_id: String,
    /// The held file's fingerprints (hash-out; the file never
    /// moves).
    pub fingerprints: FingerprintSet,
    /// The held file's duration in seconds, where known (boxes use
    /// it to disambiguate fingerprint collisions).
    pub duration_seconds: Option<u64>,
}

impl IdentifyQuery {
    /// Parse a query document and re-validate it (version, box,
    /// fingerprint shape, duration bound). Parsing a document
    /// transmits nothing.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed JSON, unknown fields, or any
    /// validation failure.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let query: IdentifyQuery =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        if query.schema_version != QUERY_SCHEMA_VERSION {
            return Err(Error::descriptor(
                "schema_version",
                "unsupported identify query version",
            ));
        }
        if known_identify_box(&query.box_id).is_none() {
            return Err(Error::descriptor(
                "unknown_source",
                "query box_id is not in the identify registry",
            ));
        }
        query.fingerprints.validate()?;
        if let Some(d) = query.duration_seconds
            && (d == 0 || d > DURATION_SECONDS_MAX)
        {
            return Err(Error::descriptor(
                "duration_bound",
                "duration_seconds is zero or beyond the bound",
            ));
        }
        Ok(query)
    }

    /// The exact JSON document, as it would be sent if activated.
    #[must_use]
    pub fn to_document(&self) -> String {
        serde_json::to_string(self).expect("IdentifyQuery always serializes")
    }
}

/// One match in an identify response: the crowd-sourced scene
/// record a box returns for a fingerprint query (metadata-in).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifyMatch {
    /// The scene's stable ID at the box.
    pub stash_id: String,
    /// The scene's title at the box.
    pub title: String,
    /// The studio name, where the box records one.
    pub studio: Option<String>,
    /// Performer names.
    pub performers: Vec<String>,
    /// Release date as the box records it.
    pub release_date: Option<String>,
    /// Fingerprint distance the box reports for this match, where
    /// it reports one (lower is closer; phash distances are
    /// proposals, never proof — PLAN §1).
    pub distance: Option<u32>,
}

/// A recorded identify response document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentifyResponse {
    /// The matches the box returned, in the box's order.
    pub matches: Vec<IdentifyMatch>,
}

/// The execution status of an identification. This build has
/// exactly one variant: no executor exists, so no identification
/// has been or can be executed through this crate. A future
/// activation build would extend this type in its own lane; until
/// then, a record claiming execution is unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentificationStatus {
    /// The identification was designed and fixture-proven only;
    /// no query was transmitted.
    NotExecuted,
}

/// The provenance record an identification *would* produce if
/// activated: which box, which fingerprints went out, which scene
/// record came back. In this build every record is minted from a
/// recorded fixture response and carries
/// [`IdentificationStatus::NotExecuted`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IdentificationRecord {
    /// The box the query was addressed to.
    pub box_id: String,
    /// The fingerprints the query carried (the egress, if it ever
    /// happens, is exactly this and nothing more).
    pub fingerprints: FingerprintSet,
    /// The matched scene record.
    pub matched: IdentifyMatch,
    /// The execution status — always `NotExecuted` in this build.
    pub status: IdentificationStatus,
}

impl IdentificationRecord {
    /// Mint provenance records from a recorded fixture response:
    /// one record per match, each marked not executed. This is the
    /// dry-run form of the record an activated identification would
    /// produce.
    ///
    /// # Errors
    /// Returns [`Error`] when the query is addressed to a different
    /// box than the descriptor describes.
    pub fn from_recorded_response(
        descriptor: &IdentifyDescriptor,
        query: &IdentifyQuery,
        response: &IdentifyResponse,
    ) -> Result<Vec<IdentificationRecord>, Error> {
        if query.box_id != descriptor.box_id {
            return Err(Error::descriptor(
                "box_mismatch",
                "query is addressed to a different box than the descriptor describes",
            ));
        }
        Ok(response
            .matches
            .iter()
            .map(|m| IdentificationRecord {
                box_id: descriptor.box_id.clone(),
                fingerprints: query.fingerprints.clone(),
                matched: m.clone(),
                status: IdentificationStatus::NotExecuted,
            })
            .collect())
    }
}
