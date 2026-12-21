//! Namespaced gallery tags.
//!
//! The canonical namespaces follow the JHenTai gallery metadata model
//! (artist / group / parody / character / language / category / tag),
//! which the adaptation map (A2) adopts as the census record schema for
//! E-Hentai-class sources: screening layers consume structured fields,
//! never scraped text.

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A canonical tag namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagNamespace {
    /// The work's artist(s).
    Artist,
    /// The circle/group that produced the work.
    Group,
    /// The series/franchise the work derives from, if any.
    Parody,
    /// A depicted character.
    Character,
    /// The work's language.
    Language,
    /// The source's top-level category for the work.
    Category,
    /// A general content tag.
    Tag,
}

/// One tag value inside one namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamespacedTag {
    /// The namespace this value belongs to.
    pub namespace: TagNamespace,
    /// The tag value as the source records it (trimmed, non-empty).
    pub value: String,
}

impl NamespacedTag {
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
            "artist" => TagNamespace::Artist,
            "group" => TagNamespace::Group,
            "parody" => TagNamespace::Parody,
            "character" => TagNamespace::Character,
            "language" => TagNamespace::Language,
            "category" => TagNamespace::Category,
            "tag" => TagNamespace::Tag,
            other => return Err(Error::parse(&format!("unknown tag namespace: {other}"))),
        };
        let value = value.trim();
        if value.is_empty() {
            return Err(Error::parse("tag value is empty"));
        }
        Ok(NamespacedTag {
            namespace,
            value: value.to_string(),
        })
    }
}
