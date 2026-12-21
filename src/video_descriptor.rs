//! Video source descriptors: pure data, validated before use.
//!
//! The video generalization of the A2 descriptor contract (Organizer
//! Phase 3): the same declarative, non-executable format, widened
//! with video source classes — scene-metadata APIs in the
//! stash-box/TPDB shape. A video descriptor *describes* a source; it
//! cannot fetch, execute, or load anything. Every struct denies
//! unknown fields, validation scans every string for executable
//! markers, and endpoint hosts are checked against the registry row
//! for the claimed source — a descriptor that claims a source it
//! does not describe does not parse into a usable value.
//!
//! The descriptor families are kept distinct by the `kind` field:
//! a doujin descriptor fed to this parser (or a video descriptor fed
//! to [`crate::SourceDescriptor::parse`]) is rejected, never silently
//! reinterpreted.

use serde::{Deserialize, Serialize};

use crate::descriptor::{
    check_template_host, reject_executable_markers, validate_batch_manifest, validate_pagination,
    validate_rate_limit, BatchManifestShape, KnownSource, Pagination, RateLimit,
    DESCRIPTOR_BYTES_MAX,
};
use crate::error::Error;
use crate::video_formatter;
use crate::video_tags::VideoTagNamespace;

/// The `kind` value every video source descriptor must carry.
pub const VIDEO_DESCRIPTOR_KIND: &str = "video_source";

/// The only video descriptor schema version this build accepts.
pub const VIDEO_SCHEMA_VERSION: u32 = 1;

/// The video source registry: scene-metadata APIs in the
/// stash-box/TPDB shape. Adding a source to the estate means adding
/// its registry row here, in code review — never in a descriptor
/// file.
pub const VIDEO_KNOWN_SOURCES: &[KnownSource] = &[
    KnownSource {
        id: "tpdb",
        hosts: &["api.theporndb.net", "theporndb.net"],
    },
    KnownSource {
        id: "stashdb",
        hosts: &["stashdb.org"],
    },
];

/// Look up a video source in the registry by id.
pub fn known_video_source(id: &str) -> Option<&'static KnownSource> {
    VIDEO_KNOWN_SOURCES.iter().find(|s| s.id == id)
}

/// Endpoint URL templates for a video source. `{id}` is the only
/// substitution the census performs; templates are data, never
/// evaluated as code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoEndpoints {
    /// Metadata endpoint template; must contain `{id}`.
    pub metadata: String,
    /// Item endpoint template (recorded for the acquisition lane;
    /// this crate never dereferences it).
    pub item: Option<String>,
}

/// Mapping from the source's scene metadata fields onto video census
/// record fields. Values are field-path strings in the source's own
/// metadata shape; they select data, they are not expressions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoMetadataMapping {
    /// Source field for the scene title.
    pub title: String,
    /// Source field for the performer list.
    pub performers: String,
    /// Source field for the studio name.
    pub studio: String,
    /// Source field for the release date, if the source records one.
    pub release_date: Option<String>,
    /// Source field for the duration in seconds, if recorded.
    pub duration: Option<String>,
    /// Source field for the tag list.
    pub tags: String,
}

/// One row of the video tag-schema mapping: a namespace name as the
/// source spells it, mapped onto a canonical video namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoNamespaceMapEntry {
    /// The namespace name in the source's own metadata.
    pub source: String,
    /// The canonical video namespace it maps onto.
    pub canonical: VideoTagNamespace,
}

/// How the source's tag namespaces map onto the canonical video
/// schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoTagSchemaMapping {
    /// The per-namespace mapping rows.
    pub namespaces: Vec<VideoNamespaceMapEntry>,
}

/// A complete video source descriptor. Construct via
/// [`VideoSourceDescriptor::parse`] so validation always runs; the
/// fields are public for inspection only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoSourceDescriptor {
    /// Schema version; must equal [`VIDEO_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Descriptor family discriminator; must be `video_source`.
    pub kind: String,
    /// Canonical video source id; must exist in [`VIDEO_KNOWN_SOURCES`].
    pub source_id: String,
    /// Human-readable source name.
    pub display_name: String,
    /// Endpoint templates.
    pub endpoints: VideoEndpoints,
    /// Scene metadata field mapping.
    pub metadata_mapping: VideoMetadataMapping,
    /// Tag-schema mapping.
    pub tag_schema: VideoTagSchemaMapping,
    /// Pagination shape.
    pub pagination: Pagination,
    /// Batch manifest shape.
    pub batch_manifest: BatchManifestShape,
    /// Rate-limit posture.
    pub rate_limit: RateLimit,
    /// Declarative naming template using the video formatter tokens
    /// (`%i %t %p %s %d`, `%%` for a literal percent).
    pub naming_template: String,
    /// Whether the source's metadata API requires an account token.
    /// Tokens are an Owner-hands prerequisite: this crate never
    /// requests, stores, or handles one.
    pub requires_account_token: bool,
}

impl VideoSourceDescriptor {
    /// Parse and validate a video descriptor from its JSON text form.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed JSON, on a wrong `kind`, on any
    /// executable payload (unknown field or marker string), on an
    /// unknown or misdescribed source, and on any shape violation.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > DESCRIPTOR_BYTES_MAX {
            return Err(Error::descriptor(
                "descriptor_too_large",
                "descriptor exceeds the size bound",
            ));
        }
        let descriptor: VideoSourceDescriptor =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        descriptor.validate()?;
        Ok(descriptor)
    }

    /// Validate a parsed video descriptor.
    /// [`VideoSourceDescriptor::parse`] runs this; it is public so
    /// staged descriptors can be re-checked.
    ///
    /// # Errors
    /// Returns [`Error`] naming the first violated rule.
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != VIDEO_SCHEMA_VERSION {
            return Err(Error::descriptor(
                "schema_version",
                "unsupported video descriptor schema version",
            ));
        }
        if self.kind != VIDEO_DESCRIPTOR_KIND {
            return Err(Error::descriptor(
                "descriptor_kind",
                "descriptor kind is not video_source",
            ));
        }
        let source = known_video_source(&self.source_id).ok_or_else(|| {
            Error::descriptor("unknown_source", "source_id is not in the video registry")
        })?;

        // Data-only enforcement: no string in the descriptor may carry
        // an executable marker.
        reject_executable_markers(&self.all_strings())?;

        // The descriptor must describe the source it claims: every
        // endpoint host must belong to that source's registry row.
        check_template_host(&self.endpoints.metadata, source, true)?;
        if let Some(item) = &self.endpoints.item {
            check_template_host(item, source, false)?;
        }

        // The tag-schema mapping must cover the namespaces the
        // Phase 2 graph mapping depends on.
        for required in [VideoTagNamespace::Performer, VideoTagNamespace::Studio] {
            if !self
                .tag_schema
                .namespaces
                .iter()
                .any(|e| e.canonical == required)
            {
                return Err(Error::descriptor(
                    "tag_schema_incomplete",
                    "video tag-schema mapping misses a required namespace",
                ));
            }
        }

        validate_pagination(&self.pagination)?;
        validate_batch_manifest(&self.batch_manifest)?;
        validate_rate_limit(&self.rate_limit)?;

        // The naming template must be syntactically valid formatter
        // data.
        video_formatter::check_video_template(&self.naming_template)?;

        Ok(())
    }

    /// Render the metadata endpoint for one scene ID (census only).
    #[must_use]
    pub fn metadata_endpoint_for(&self, id: &str) -> String {
        self.endpoints.metadata.replace("{id}", id)
    }

    fn all_strings(&self) -> Vec<&str> {
        let mut out = vec![
            self.kind.as_str(),
            self.source_id.as_str(),
            self.display_name.as_str(),
            self.endpoints.metadata.as_str(),
            self.metadata_mapping.title.as_str(),
            self.metadata_mapping.performers.as_str(),
            self.metadata_mapping.studio.as_str(),
            self.metadata_mapping.tags.as_str(),
            self.pagination.style.as_str(),
            self.pagination.param.as_str(),
            self.batch_manifest.style.as_str(),
            self.naming_template.as_str(),
        ];
        if let Some(i) = &self.endpoints.item {
            out.push(i.as_str());
        }
        if let Some(d) = &self.metadata_mapping.release_date {
            out.push(d.as_str());
        }
        if let Some(d) = &self.metadata_mapping.duration {
            out.push(d.as_str());
        }
        for entry in &self.tag_schema.namespaces {
            out.push(entry.source.as_str());
        }
        out
    }
}
