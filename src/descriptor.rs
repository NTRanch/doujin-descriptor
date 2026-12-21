//! Source descriptors: pure data, validated before use.
//!
//! A descriptor *describes* a source; it cannot fetch, execute, or load
//! anything. The format is deliberately inexpressive: every struct denies
//! unknown fields, so a descriptor carrying a script, plugin, command, or
//! any other executable payload is rejected at parse time, and validation
//! additionally scans every string for executable markers and checks the
//! endpoint hosts against the registry entry for the claimed source — a
//! descriptor that claims a source it does not describe does not parse
//! into a usable value.

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::formatter;
use crate::tags::TagNamespace;

/// The only descriptor schema version this build accepts.
pub const SCHEMA_VERSION: u32 = 1;

/// Maximum accepted descriptor size, in bytes.
pub const DESCRIPTOR_BYTES_MAX: usize = 64 * 1024;

/// Maximum accepted minimum request interval, in milliseconds.
pub const RATE_INTERVAL_MS_MAX: u64 = 3_600_000;

/// Substrings that mark a value as executable content. A descriptor is
/// data; none of these may appear in any of its strings.
const EXECUTABLE_MARKERS: &[&str] = &[
    "javascript:",
    "data:text",
    "<script",
    "#!",
    "file://",
    "subprocess",
    "os.system",
    "entry_point",
    "eval(",
];

/// A known source: the registry a descriptor's claims are checked
/// against. Adding a source to the estate means adding its registry row
/// here, in code review — never in a descriptor file.
#[derive(Debug, Clone, Copy)]
pub struct KnownSource {
    /// The canonical source id descriptors must use.
    pub id: &'static str,
    /// Hosts this source's endpoints may legitimately name.
    pub hosts: &'static [&'static str],
}

/// The source registry.
pub const KNOWN_SOURCES: &[KnownSource] = &[
    KnownSource {
        id: "nhentai",
        hosts: &["nhentai.net"],
    },
    KnownSource {
        id: "ehentai",
        hosts: &["e-hentai.org", "exhentai.org"],
    },
];

/// Look up a source in the registry by id.
pub fn known_source(id: &str) -> Option<&'static KnownSource> {
    KNOWN_SOURCES.iter().find(|s| s.id == id)
}

/// Endpoint URL templates. `{id}` is the only substitution the census
/// performs; templates are data, never evaluated as code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoints {
    /// Metadata endpoint template; must contain `{id}`.
    pub metadata: String,
    /// Gallery endpoint template (recorded for the acquisition lane;
    /// this crate never dereferences it).
    pub gallery: Option<String>,
}

/// Mapping from the source's metadata fields onto census record fields.
/// Values are field-path strings in the source's own metadata shape;
/// they select data, they are not expressions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetadataMapping {
    /// Source field for the work title.
    pub title: String,
    /// Source field for the translated title, if the source has one.
    pub translated_title: Option<String>,
    /// Source field for the artist list.
    pub artists: String,
    /// Source field for the group list.
    pub groups: String,
    /// Source field for the favourite count, if the source exposes one.
    pub favourites: Option<String>,
    /// Source field for the tag list.
    pub tags: String,
}

/// One row of the tag-schema mapping: a namespace name as the source
/// spells it, mapped onto a canonical namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamespaceMapEntry {
    /// The namespace name in the source's own metadata.
    pub source: String,
    /// The canonical namespace it maps onto.
    pub canonical: TagNamespace,
}

/// How the source's tag namespaces map onto the canonical schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagSchemaMapping {
    /// The per-namespace mapping rows.
    pub namespaces: Vec<NamespaceMapEntry>,
}

/// How listing pages are walked during census. Data only: a style name
/// and the parameter that carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pagination {
    /// One of `page_param`, `offset_param`, `cursor_param`.
    pub style: String,
    /// The request parameter carrying the page position.
    pub param: String,
    /// Hard cap on pages walked in one census run.
    pub pages_max: u32,
}

/// The shape of a batch manifest for this source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchManifestShape {
    /// One of `id_list_lines`, `id_list_json`.
    pub style: String,
    /// Hard cap on IDs in one batch.
    pub ids_max: u32,
}

/// The source's rate-limit posture, recorded so census honours it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateLimit {
    /// Minimum interval between requests, in milliseconds.
    pub min_interval_ms: u64,
}

/// A complete source descriptor. Construct via [`SourceDescriptor::parse`]
/// so validation always runs; the fields are public for inspection only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDescriptor {
    /// Schema version; must equal [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Canonical source id; must exist in [`KNOWN_SOURCES`].
    pub source_id: String,
    /// Human-readable source name.
    pub display_name: String,
    /// Endpoint templates.
    pub endpoints: Endpoints,
    /// Metadata field mapping.
    pub metadata_mapping: MetadataMapping,
    /// Tag-schema mapping.
    pub tag_schema: TagSchemaMapping,
    /// Pagination shape.
    pub pagination: Pagination,
    /// Batch manifest shape.
    pub batch_manifest: BatchManifestShape,
    /// Rate-limit posture.
    pub rate_limit: RateLimit,
    /// Declarative naming template using the formatter tokens
    /// (`%i %t %s %a %g %f`, `%%` for a literal percent).
    pub naming_template: String,
    /// Whether the source's metadata API requires an account token.
    /// Tokens are an Owner-hands prerequisite: this crate never requests,
    /// stores, or handles one.
    pub requires_account_token: bool,
}

impl SourceDescriptor {
    /// Parse and validate a descriptor from its JSON text form.
    ///
    /// # Errors
    /// Returns [`Error`] on malformed JSON, on any executable payload
    /// (unknown field or marker string), on an unknown or misdescribed
    /// source, and on any shape violation.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > DESCRIPTOR_BYTES_MAX {
            return Err(Error::descriptor(
                "descriptor_too_large",
                "descriptor exceeds the size bound",
            ));
        }
        let descriptor: SourceDescriptor =
            serde_json::from_str(text).map_err(|e| Error::parse(&e.to_string()))?;
        descriptor.validate()?;
        Ok(descriptor)
    }

    /// Validate a parsed descriptor. [`SourceDescriptor::parse`] runs
    /// this; it is public so staged descriptors can be re-checked.
    ///
    /// # Errors
    /// Returns [`Error`] naming the first violated rule.
    pub fn validate(&self) -> Result<(), Error> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::descriptor(
                "schema_version",
                "unsupported descriptor schema version",
            ));
        }
        let source = known_source(&self.source_id).ok_or_else(|| {
            Error::descriptor("unknown_source", "source_id is not in the registry")
        })?;

        // Data-only enforcement: no string in the descriptor may carry an
        // executable marker.
        reject_executable_markers(&self.all_strings())?;

        // The descriptor must describe the source it claims: every
        // endpoint host must belong to that source's registry row.
        check_template_host(&self.endpoints.metadata, source, true)?;
        if let Some(gallery) = &self.endpoints.gallery {
            check_template_host(gallery, source, false)?;
        }

        // The tag-schema mapping must cover the namespaces screening
        // depends on.
        for required in [
            TagNamespace::Artist,
            TagNamespace::Group,
            TagNamespace::Character,
            TagNamespace::Language,
        ] {
            if !self
                .tag_schema
                .namespaces
                .iter()
                .any(|e| e.canonical == required)
            {
                return Err(Error::descriptor(
                    "tag_schema_incomplete",
                    "tag-schema mapping misses a required namespace",
                ));
            }
        }

        validate_pagination(&self.pagination)?;
        validate_batch_manifest(&self.batch_manifest)?;
        validate_rate_limit(&self.rate_limit)?;

        // The naming template must be syntactically valid formatter data.
        formatter::check_template(&self.naming_template)?;

        Ok(())
    }

    /// Render the metadata endpoint for one work ID (census only).
    #[must_use]
    pub fn metadata_endpoint_for(&self, id: &str) -> String {
        self.endpoints.metadata.replace("{id}", id)
    }

    fn all_strings(&self) -> Vec<&str> {
        let mut out = vec![
            self.source_id.as_str(),
            self.display_name.as_str(),
            self.endpoints.metadata.as_str(),
            self.metadata_mapping.title.as_str(),
            self.metadata_mapping.artists.as_str(),
            self.metadata_mapping.groups.as_str(),
            self.metadata_mapping.tags.as_str(),
            self.pagination.style.as_str(),
            self.pagination.param.as_str(),
            self.batch_manifest.style.as_str(),
            self.naming_template.as_str(),
        ];
        if let Some(g) = &self.endpoints.gallery {
            out.push(g.as_str());
        }
        if let Some(t) = &self.metadata_mapping.translated_title {
            out.push(t.as_str());
        }
        if let Some(f) = &self.metadata_mapping.favourites {
            out.push(f.as_str());
        }
        for entry in &self.tag_schema.namespaces {
            out.push(entry.source.as_str());
        }
        out
    }
}

/// Reject when any value carries an executable marker. Shared by every
/// descriptor family in this crate: descriptors are data, and no string
/// in any of them may carry code-shaped content.
///
/// # Errors
/// Returns [`Error`] with code `executable_content` on the first hit.
pub(crate) fn reject_executable_markers(values: &[&str]) -> Result<(), Error> {
    for value in values {
        let lowered = value.to_lowercase();
        for marker in EXECUTABLE_MARKERS {
            if lowered.contains(marker) {
                return Err(Error::descriptor(
                    "executable_content",
                    "descriptor string carries an executable marker",
                ));
            }
        }
    }
    Ok(())
}

/// Validate the pagination shape shared by all descriptor families.
///
/// # Errors
/// Returns [`Error`] on an unknown style or a non-positive page cap.
pub(crate) fn validate_pagination(pagination: &Pagination) -> Result<(), Error> {
    match pagination.style.as_str() {
        "page_param" | "offset_param" | "cursor_param" => {}
        _ => {
            return Err(Error::descriptor(
                "pagination_style",
                "unknown pagination style",
            ))
        }
    }
    if pagination.pages_max == 0 {
        return Err(Error::descriptor(
            "pagination_bound",
            "pages_max must be positive",
        ));
    }
    Ok(())
}

/// Validate the batch-manifest shape shared by all descriptor families.
///
/// # Errors
/// Returns [`Error`] on an unknown style or a non-positive ID cap.
pub(crate) fn validate_batch_manifest(batch: &BatchManifestShape) -> Result<(), Error> {
    match batch.style.as_str() {
        "id_list_lines" | "id_list_json" => {}
        _ => {
            return Err(Error::descriptor(
                "batch_style",
                "unknown batch manifest style",
            ))
        }
    }
    if batch.ids_max == 0 {
        return Err(Error::descriptor("batch_bound", "ids_max must be positive"));
    }
    Ok(())
}

/// Validate the rate-limit posture shared by all descriptor families.
///
/// # Errors
/// Returns [`Error`] when the interval is zero or beyond the bound.
pub(crate) fn validate_rate_limit(rate_limit: &RateLimit) -> Result<(), Error> {
    if rate_limit.min_interval_ms == 0 || rate_limit.min_interval_ms > RATE_INTERVAL_MS_MAX {
        return Err(Error::descriptor(
            "rate_limit",
            "min_interval_ms is zero or beyond the bound",
        ));
    }
    Ok(())
}

pub(crate) fn check_template_host(
    template: &str,
    source: &KnownSource,
    require_id: bool,
) -> Result<(), Error> {
    if require_id && !template.contains("{id}") {
        return Err(Error::descriptor(
            "endpoint_template",
            "metadata endpoint template must contain {id}",
        ));
    }
    let after_scheme = template
        .strip_prefix("https://")
        .ok_or_else(|| Error::descriptor("endpoint_scheme", "endpoint must be https"))?;
    let host = after_scheme.split('/').next().unwrap_or("");
    if !source.hosts.contains(&host) {
        return Err(Error::descriptor(
            "source_mismatch",
            "endpoint host does not belong to the claimed source",
        ));
    }
    Ok(())
}
