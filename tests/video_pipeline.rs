//! Pipeline tests for Organizer Phase 3: the worked video
//! descriptor, a video census dry run over fixture metadata,
//! screening, fetch planning for the one cleared specimen, and the
//! identify dry run — descriptor validated, query document built,
//! recorded fixture response parsed, provenance record minted and
//! marked NOT EXECUTED.

use doujin_descriptor::census::parse_id_list;
use doujin_descriptor::identify::{
    FingerprintSet, IdentificationRecord, IdentificationStatus, IdentifyQuery,
};
use doujin_descriptor::screen::{Blocklist, Determination};
use doujin_descriptor::video_census::{run_video_census, VideoFixtureProvider};
use doujin_descriptor::video_fetch::VideoFetchPlan;
use doujin_descriptor::video_formatter::format_video_name;
use doujin_descriptor::video_screen::VideoScreen;
use doujin_descriptor::{IdentifyDescriptor, VideoSourceDescriptor};

fn read(path: &str) -> String {
    let full = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(full).expect("worked file is readable")
}

fn video_descriptor() -> VideoSourceDescriptor {
    VideoSourceDescriptor::parse(&read("examples/tpdb-video.descriptor.json"))
        .expect("worked video descriptor validates")
}

fn video_fixtures() -> VideoFixtureProvider {
    VideoFixtureProvider::from_json(&read("fixtures/video-metadata.json"))
        .expect("video fixtures parse")
}

fn identify_descriptor() -> IdentifyDescriptor {
    IdentifyDescriptor::parse(&read("examples/stashdb.identify.json"))
        .expect("worked identify descriptor validates")
}

#[test]
fn worked_video_descriptor_validates_and_renders_metadata_endpoint() {
    let d = video_descriptor();
    assert_eq!(d.source_id, "tpdb");
    assert!(d.requires_account_token);
    assert_eq!(
        d.metadata_endpoint_for("V900001"),
        "https://api.theporndb.net/scenes/V900001"
    );
}

#[test]
fn video_census_dry_run_stops_at_metadata() {
    let d = video_descriptor();
    let ids = parse_id_list(
        "V900001\nV900002\nV900003\nV999999\n",
        d.batch_manifest.ids_max,
    )
    .expect("id list parses");
    let manifest = run_video_census(&video_fixtures(), &d, &ids).expect("census runs");
    assert_eq!(manifest.rows.len(), 3);
    assert_eq!(manifest.missing, vec!["V999999".to_string()]);
}

#[test]
fn video_screen_clears_only_the_unambiguous_adult_specimen() {
    let d = video_descriptor();
    let ids = parse_id_list("V900001\nV900002\nV900003\n", d.batch_manifest.ids_max)
        .expect("id list parses");
    let manifest = run_video_census(&video_fixtures(), &d, &ids).expect("census runs");
    let screen = VideoScreen::new(Blocklist::new(&["school uniform"]));
    let batch = screen.evaluate_batch(manifest.rows);

    assert_eq!(batch.records.len(), 3);
    assert_eq!(batch.cleared.len(), 1);
    assert_eq!(batch.cleared[0].row().id, "V900001");
    assert_eq!(batch.exclusions.len(), 2);
    assert_eq!(batch.records[0].determination, Determination::Cleared);
    assert_eq!(batch.records[1].determination, Determination::Indeterminate);
    assert_eq!(batch.records[2].determination, Determination::Excluded);
}

#[test]
fn video_fetch_plan_for_cleared_item_uses_screened_metadata() {
    let d = video_descriptor();
    let ids = parse_id_list("V900001\n", d.batch_manifest.ids_max).expect("id list parses");
    let manifest = run_video_census(&video_fixtures(), &d, &ids).expect("census runs");
    let screen = VideoScreen::new(Blocklist::new(&[]));
    let batch = screen.evaluate_batch(manifest.rows);
    let item = batch
        .cleared
        .into_iter()
        .next()
        .expect("specimen clears the screen");
    let plan = VideoFetchPlan::for_item(&d, item).expect("plan builds");
    assert_eq!(plan.endpoint, "https://theporndb.net/scenes/V900001");
    assert_eq!(
        plan.naming,
        "V900001 - Specimen Scene Alpha - A Fictional Lesson \
         [Specimen Performer One, Specimen Performer Two]"
    );
}

#[test]
fn video_formatter_renders_all_tokens() {
    let d = video_descriptor();
    let ids = parse_id_list("V900001\n", d.batch_manifest.ids_max).expect("id list parses");
    let manifest = run_video_census(&video_fixtures(), &d, &ids).expect("census runs");
    let row = &manifest.rows[0];
    assert_eq!(
        format_video_name("%i|%t|%p|%s|%d|%%", row).expect("template renders"),
        "V900001|Specimen Scene Alpha - A Fictional Lesson|\
         Specimen Performer One, Specimen Performer Two|Specimen Studio|2024-03-01|%"
    );
}

#[test]
fn identify_dry_run_mints_not_executed_records() {
    let d = identify_descriptor();
    assert!(d.requires_api_key);
    let fingerprints: FingerprintSet =
        serde_json::from_str(&read("fixtures/identify-fingerprints.json"))
            .expect("fingerprints parse");
    let query = d
        .build_query(fingerprints, Some(1500))
        .expect("query builds");
    assert_eq!(query.box_id, "stashdb");

    // The query document round-trips through its own parser: the
    // document is the exact JSON that would be sent if activated.
    let reparsed = IdentifyQuery::parse(&query.to_document()).expect("document re-parses");
    assert_eq!(reparsed, query);

    // The response comes from a local recorded fixture — nothing
    // was transmitted; there is no code path that could transmit.
    let response = d
        .parse_recorded_response(&read("fixtures/identify-response.json"))
        .expect("recorded response parses");
    let records =
        IdentificationRecord::from_recorded_response(&d, &query, &response).expect("records mint");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].status, IdentificationStatus::NotExecuted);
    assert_eq!(
        records[0].matched.stash_id,
        "00000000-0000-4000-8000-000000000001"
    );
    let serialized = serde_json::to_string(&records[0]).expect("record serializes");
    assert!(
        serialized.contains("\"not_executed\""),
        "the record must carry its not-executed status: {serialized}"
    );
}
