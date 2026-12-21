//! Pipeline tests: the worked descriptor, a census dry run over
//! fixture metadata, screening, and fetch planning for the one cleared
//! specimen.

use doujin_descriptor::census::{parse_id_list, run_census, FixtureProvider};
use doujin_descriptor::fetch::FetchPlan;
use doujin_descriptor::formatter::format_name;
use doujin_descriptor::screen::{Blocklist, Determination, Screen};
use doujin_descriptor::SourceDescriptor;

fn descriptor() -> SourceDescriptor {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/nhentai.descriptor.json"
    );
    let text = std::fs::read_to_string(path).expect("worked descriptor is readable");
    SourceDescriptor::parse(&text).expect("worked descriptor validates")
}

fn fixtures() -> FixtureProvider {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/metadata.json");
    let text = std::fs::read_to_string(path).expect("fixtures are readable");
    FixtureProvider::from_json(&text).expect("fixtures parse")
}

#[test]
fn worked_descriptor_validates_and_renders_metadata_endpoint() {
    let d = descriptor();
    assert_eq!(d.source_id, "nhentai");
    assert!(d.requires_account_token);
    assert_eq!(
        d.metadata_endpoint_for("900001"),
        "https://nhentai.net/api/gallery/900001"
    );
}

#[test]
fn census_dry_run_stops_at_metadata() {
    let d = descriptor();
    let ids = parse_id_list("900001\n900002\n900003\n999999\n", d.batch_manifest.ids_max)
        .expect("id list parses");
    let manifest = run_census(&fixtures(), &d, &ids).expect("census runs");
    assert_eq!(manifest.rows.len(), 3);
    assert_eq!(manifest.missing, vec!["999999".to_string()]);
}

#[test]
fn screen_clears_only_the_unambiguous_adult_specimen() {
    let d = descriptor();
    let ids = parse_id_list("900001\n900002\n900003\n", d.batch_manifest.ids_max)
        .expect("id list parses");
    let manifest = run_census(&fixtures(), &d, &ids).expect("census runs");
    let screen = Screen::new(Blocklist::new(&["school uniform"]));
    let batch = screen.evaluate_batch(manifest.rows);

    assert_eq!(batch.records.len(), 3);
    assert_eq!(batch.cleared.len(), 1);
    assert_eq!(batch.cleared[0].row().id, "900001");
    assert_eq!(batch.exclusions.len(), 2);
    assert_eq!(batch.records[1].determination, Determination::Indeterminate);
    assert_eq!(batch.records[2].determination, Determination::Excluded);
}

#[test]
fn fetch_plan_for_cleared_item_uses_screened_metadata() {
    let d = descriptor();
    let ids = parse_id_list("900001\n", d.batch_manifest.ids_max).expect("id list parses");
    let manifest = run_census(&fixtures(), &d, &ids).expect("census runs");
    let screen = Screen::new(Blocklist::new(&[]));
    let batch = screen.evaluate_batch(manifest.rows);
    let item = batch
        .cleared
        .into_iter()
        .next()
        .expect("specimen clears the screen");
    let plan = FetchPlan::for_item(&d, item).expect("plan builds");
    assert_eq!(plan.endpoint, "https://nhentai.net/g/900001/");
    assert_eq!(
        plan.naming,
        "900001 - Specimen Alpha - A Fictional Adult Lesson [specimen artist]"
    );
}

#[test]
fn formatter_renders_all_tokens() {
    let d = descriptor();
    let ids = parse_id_list("900001\n", d.batch_manifest.ids_max).expect("id list parses");
    let manifest = run_census(&fixtures(), &d, &ids).expect("census runs");
    let row = &manifest.rows[0];
    assert_eq!(
        format_name("%i|%t|%a|%g|%f|%%", row).expect("template renders"),
        "900001|Specimen Alpha - A Fictional Adult Lesson|specimen artist|Specimen Circle|42|%"
    );
}
