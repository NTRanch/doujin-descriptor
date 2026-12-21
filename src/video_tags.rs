//! Namespaced scene tags for video sources.
//!
//! The canonical namespaces follow the metadata-graph shape the
//! organizer plan (Phase 2) adopts from the Stash model — scene ↔
//! performer ↔ studio ↔ tag — so a video census row's tags map onto
//! graph nodes without a second translation layer. Screening layers
//! consume these structured fields, never scraped text, exactly as
//! with the doujin namespaces in [`crate::tags`].

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A canonical video tag namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTagNamespace {
    /// A depicted performer.
    Performer,
    /// The studio/label that produced the scene.
    Studio,
    /// The series/franchise the scene belongs to, if any.
    Series,
    /// The source's top-level category for the scene.
    Category,
    /// A general content tag.
    Tag,
}

/// One tag value inside one video namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamespacedVideoTag {
    /// The namespace this value belongs to.
    pub namespace: VideoTagNamespace,
    /// The tag value as the source records it (trimmed, non-empty).
    pub value: String,
}

impl NamespacedVideoTag {
    /// Parse the `namespace:value` text form used by source listings.
    ///
    /// # Errors
    /// Returns [`Error`] when the namespace is unknown or the value is
    /// empty.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (ns, value) = text
            .split_once(':')
            .ok_or_else(|| Error::parse("tag is missing its namespace separator"))?;
        let namespace = match ns.trim() {
            "performer" => VideoTagNamespace::Performer,
            "studio" => VideoTagNamespace::Studio,
            "series" => VideoTagNamespace::Series,
            "category" => VideoTagNamespace::Category,
            "tag" => VideoTagNamespace::Tag,
            other => {
                return Err(Error::parse(&format!(
                    "unknown video tag namespace: {other}"
                )))
            }
        };
        let value = value.trim();
        if value.is_empty() {
            return Err(Error::parse("tag value is empty"));
        }
        Ok(NamespacedVideoTag {
            namespace,
            value: value.to_string(),
        })
    }
}
