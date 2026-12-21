//! The video screen: fail-closed, and the only road to a video
//! fetch plan.
//!
//! The video screen reads video census rows and issues
//! determinations through the *same* two layers as the doujin screen
//! — [`Screen::evaluate_fields`] is the single implementation of the
//! rules, so the families cannot drift. Its output type is the
//! pipeline's capability boundary: a [`ClearedVideoItem`] can be
//! constructed *only* inside this module, only for a row whose
//! determination is `Cleared`, and the video fetch planner accepts
//! nothing else. Indeterminate rows produce a record, never a
//! capability, and the batch continues past them with the exclusion
//! logged.

use crate::screen::{Blocklist, Determination, Screen, ScreenRecord};
use crate::video_census::VideoCensusRow;

/// A screened, cleared video census row — the video fetch
/// capability.
///
/// The fields are private and there is no public constructor: the
/// only way to obtain one is [`VideoScreen::evaluate`] returning a
/// `Cleared` determination. This is the screen-first invariant,
/// encoded in the type system rather than in documentation.
#[derive(Debug, Clone)]
pub struct ClearedVideoItem {
    row: VideoCensusRow,
    record: ScreenRecord,
}

impl ClearedVideoItem {
    /// The cleared video census row.
    #[must_use]
    pub fn row(&self) -> &VideoCensusRow {
        &self.row
    }

    /// The screen record that cleared this row.
    #[must_use]
    pub fn record(&self) -> &ScreenRecord {
        &self.record
    }
}

/// The outcome of screening one video row: always a record, plus
/// the fetch capability iff the determination is `Cleared`.
#[derive(Debug)]
pub struct VideoScreenOutcome {
    /// The screen record (always present).
    pub record: ScreenRecord,
    /// The fetch capability (present iff cleared).
    pub cleared: Option<ClearedVideoItem>,
}

/// The outcome of screening a batch of video rows: capabilities for
/// the cleared rows, records for all rows, and the exclusion log
/// (every non-cleared record, in row order).
#[derive(Debug)]
pub struct VideoBatchScreening {
    /// Fetch capabilities for cleared rows, in row order.
    pub cleared: Vec<ClearedVideoItem>,
    /// One record per input row, in row order.
    pub records: Vec<ScreenRecord>,
    /// The non-cleared records — the exclusion log.
    pub exclusions: Vec<ScreenRecord>,
}

/// The video screen itself: the shared screen rules over an injected
/// canonical blocklist (injected, as in the doujin screen, so this
/// crate can never become a drifted fork of the estate's single
/// screen of record).
#[derive(Debug, Clone)]
pub struct VideoScreen {
    screen: Screen,
}

impl VideoScreen {
    /// Build a video screen over an injected canonical blocklist.
    pub fn new(blocklist: Blocklist) -> Self {
        VideoScreen {
            screen: Screen::new(blocklist),
        }
    }

    /// Screen one video census row, through the shared two layers:
    /// the deterministic blocklist overrides everything; then cast
    /// coding decides — anything short of unambiguously adult-coded
    /// fails closed as `Indeterminate`.
    pub fn evaluate(&self, row: VideoCensusRow) -> VideoScreenOutcome {
        let tag_values: Vec<&str> = row.tags.iter().map(|t| t.value.as_str()).collect();
        let record = self
            .screen
            .evaluate_fields(&row.id, &row.title, &tag_values, row.cast_coding);
        let cleared = if record.determination == Determination::Cleared {
            Some(ClearedVideoItem {
                row,
                record: record.clone(),
            })
        } else {
            None
        };
        VideoScreenOutcome { record, cleared }
    }

    /// Screen a batch. A bad row never stops the batch: it is
    /// recorded, logged in the exclusions, and the batch continues.
    pub fn evaluate_batch(&self, rows: Vec<VideoCensusRow>) -> VideoBatchScreening {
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
        VideoBatchScreening {
            cleared,
            records,
            exclusions,
        }
    }
}
