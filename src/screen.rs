//! The screen: fail-closed, and the only road to a fetch.
//!
//! The screen reads census rows and issues determinations. Its output
//! type is the pipeline's capability boundary: a [`ClearedItem`] can be
//! constructed *only* inside this module, only for a row whose
//! determination is `Cleared`, and the fetch planner accepts nothing
//! else. Indeterminate rows — ambiguous cast coding, missing evidence,
//! any doubt at all — produce a record, never a capability, and the
//! batch continues past them with the exclusion logged.

use serde::Serialize;

use crate::census::{CastCoding, CensusRow};

/// The estate's canonical blocklist, injected at construction.
///
/// The terms live with the legal NSFW scraper (the estate's single
/// screen of record); this crate takes them as input so it can never
/// become a forked copy with drifted terms.
#[derive(Debug, Clone)]
pub struct Blocklist {
    terms: Vec<String>,
}

impl Blocklist {
    /// Build a blocklist from terms (matched case-insensitively as
    /// substrings of titles and tag values).
    pub fn new(terms: &[&str]) -> Self {
        Blocklist {
            terms: terms.iter().map(|t| t.to_lowercase()).collect(),
        }
    }

    /// The first term matching `haystack`, if any.
    fn first_hit(&self, haystack: &str) -> Option<&str> {
        let lowered = haystack.to_lowercase();
        self.terms
            .iter()
            .find(|t| !t.is_empty() && lowered.contains(t.as_str()))
            .map(String::as_str)
    }
}

/// The screen's determination for one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Determination {
    /// Unambiguously adult-coded and blocklist-clean: fetch may be
    /// planned for this row.
    Cleared,
    /// Definitively excluded (a blocklist term hit).
    Excluded,
    /// Not determinable on the evidence: fail-closed. Recorded, logged,
    /// and never fetchable — the same practical effect as exclusion,
    /// kept distinct so the census record stays honest about *why*.
    Indeterminate,
}

/// The screen's record for one row: the determination and its evidence.
/// Every row screened produces exactly one record; rejections are never
/// silent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenRecord {
    /// The work's ID.
    pub item_id: String,
    /// The determination.
    pub determination: Determination,
    /// The evidence the determination rests on.
    pub reason: String,
}

/// A screened, cleared census row — the fetch capability.
///
/// The fields are private and there is no public constructor: the only
/// way to obtain one is [`Screen::evaluate`] returning a `Cleared`
/// determination. This is the screen-first invariant, encoded in the
/// type system rather than in documentation.
#[derive(Debug, Clone)]
pub struct ClearedItem {
    row: CensusRow,
    record: ScreenRecord,
}

impl ClearedItem {
    /// The cleared census row.
    #[must_use]
    pub fn row(&self) -> &CensusRow {
        &self.row
    }

    /// The screen record that cleared this row.
    #[must_use]
    pub fn record(&self) -> &ScreenRecord {
        &self.record
    }
}

/// The outcome of screening one row: always a record, plus the fetch
/// capability iff the determination is `Cleared`.
#[derive(Debug)]
pub struct ScreenOutcome {
    /// The screen record (always present).
    pub record: ScreenRecord,
    /// The fetch capability (present iff cleared).
    pub cleared: Option<ClearedItem>,
}

/// The outcome of screening a batch: capabilities for the cleared rows,
/// records for all rows, and the exclusion log (every non-cleared
/// record, in row order).
#[derive(Debug)]
pub struct BatchScreening {
    /// Fetch capabilities for cleared rows, in row order.
    pub cleared: Vec<ClearedItem>,
    /// One record per input row, in row order.
    pub records: Vec<ScreenRecord>,
    /// The non-cleared records — the exclusion log.
    pub exclusions: Vec<ScreenRecord>,
}

/// The screen itself: a blocklist plus the determination rules.
#[derive(Debug, Clone)]
pub struct Screen {
    blocklist: Blocklist,
}

impl Screen {
    /// Build a screen over an injected canonical blocklist.
    pub fn new(blocklist: Blocklist) -> Self {
        Screen { blocklist }
    }

    /// Screen one census row.
    ///
    /// Order of checks is the estate's: the deterministic blocklist
    /// overrides everything; then cast coding decides — anything short
    /// of unambiguously adult-coded fails closed as `Indeterminate`.
    pub fn evaluate(&self, row: CensusRow) -> ScreenOutcome {
        let tag_values: Vec<&str> = row.tags.iter().map(|t| t.value.as_str()).collect();
        let record = self.evaluate_fields(&row.id, &row.title, &tag_values, row.cast_coding);
        let cleared = if record.determination == Determination::Cleared {
            Some(ClearedItem {
                row,
                record: record.clone(),
            })
        } else {
            None
        };
        ScreenOutcome { record, cleared }
    }

    /// Screen one item from its screening-relevant fields: the two
    /// layers (blocklist, then cast coding) over an item id, a title,
    /// and tag values. This is the single implementation of the
    /// determination rules; the doujin screen above and the video
    /// screen (`crate::video_screen`) both run through it, so the
    /// rules cannot drift between descriptor families.
    pub fn evaluate_fields(
        &self,
        item_id: &str,
        title: &str,
        tag_values: &[&str],
        cast_coding: CastCoding,
    ) -> ScreenRecord {
        // Layer 1: blocklist over title and every tag value.
        let mut haystacks = vec![title];
        haystacks.extend_from_slice(tag_values);
        for haystack in haystacks {
            if let Some(term) = self.blocklist.first_hit(haystack) {
                return ScreenRecord {
                    item_id: item_id.to_string(),
                    determination: Determination::Excluded,
                    reason: format!("blocklist term hit: {term}"),
                };
            }
        }

        // Layer 2: cast coding. Only Adult clears; the rest fail closed.
        match cast_coding {
            CastCoding::Adult => ScreenRecord {
                item_id: item_id.to_string(),
                determination: Determination::Cleared,
                reason: "cast unambiguously adult-coded on metadata evidence; \
                         blocklist clean"
                    .to_string(),
            },
            CastCoding::Ambiguous => ScreenRecord {
                item_id: item_id.to_string(),
                determination: Determination::Indeterminate,
                reason: "cast coding ambiguous on metadata evidence; fail-closed".to_string(),
            },
            CastCoding::Unknown => ScreenRecord {
                item_id: item_id.to_string(),
                determination: Determination::Indeterminate,
                reason: "no cast evidence in metadata; fail-closed".to_string(),
            },
        }
    }

    /// Screen a batch. A bad row never stops the batch: it is recorded,
    /// logged in the exclusions, and the batch continues.
    pub fn evaluate_batch(&self, rows: Vec<CensusRow>) -> BatchScreening {
        let mut cleared = Vec::new();
        let mut records = Vec::new();
        let mut exclusions = Vec::new();
        for row in rows {
            let outcome = self.evaluate(row);
            if outcome.record.determination != Determination::Cleared {
                exclusions.push(outcome.record.clone());
            }
            records.push(outcome.record);
            if let Some(item) = outcome.cleared {
                cleared.push(item);
            }
        }
        BatchScreening {
            cleared,
            records,
            exclusions,
        }
    }
}
