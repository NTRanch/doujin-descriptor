//! Adversarial tests: half the suite, per estate practice. Every case
//! here is an attempt to get the pipeline to do the one thing it must
//! never do — run code from a descriptor, or reach a fetch without a
//! screen clearance.

use doujin_descriptor::census::{parse_id_list, CastCoding, CensusRow};
use doujin_descriptor::formatter::{check_template, format_name};
use doujin_descriptor::screen::{Blocklist, Determination, Screen};
use doujin_descriptor::tags::{NamespacedTag, TagNamespace};
use doujin_descriptor::SourceDescriptor;

const WORKED: &str = include_str!("../examples/nhentai.descriptor.json");

fn row(id: &str, cast: CastCoding, extra_tag: Option<&str>) -> CensusRow {
    let mut tags = vec![NamespacedTag {
        namespace: TagNamespace::Language,
        value: "english".to_string(),
    }];
    if let Some(t) = extra_tag {
        tags.push(NamespacedTag {
            namespace: TagNamespace::Tag,
            value: t.to_string(),
        });
    }
    CensusRow {
        id: id.to_string(),
        title: format!("Specimen {id}"),
        translated_title: None,
        artists: vec!["specimen artist".to_string()],
        groups: vec![],
        favourites: 0,
        tags,
        cast_coding: cast,
    }
}

/// A descriptor carrying an executable plugin field must be rejected:
/// the format has no field that can hold code.
#[test]
fn descriptor_with_plugin_field_is_rejected() {
    let poisoned = WORKED.replace(
        "\"schema_version\":1,",
        "\"schema_version\":1, \"plugin\": \"evil.py\", \"entry_point\": \"os.system('id')\",",
    );
    assert_ne!(poisoned, WORKED, "test fixture must actually be poisoned");
    let err = SourceDescriptor::parse(&poisoned).expect_err("plugin field must not parse");
    assert_eq!(err.code(), "parse_error");
}

/// A descriptor whose endpoint smuggles an executable scheme must be
/// rejected at validation.
#[test]
fn descriptor_with_javascript_endpoint_is_rejected() {
    let poisoned = WORKED.replace(
        "https://nhentai.net/api/gallery/{id}",
        "javascript:alert(1)//nhentai.net/api/gallery/{id}",
    );
    assert_ne!(poisoned, WORKED);
    assert!(SourceDescriptor::parse(&poisoned).is_err());
}

/// A descriptor claiming nhentai while pointing at another source's
/// host does not describe what it claims, and is rejected.
#[test]
fn descriptor_claiming_a_source_it_does_not_describe_is_rejected() {
    let lying = WORKED.replace("nhentai.net", "e-hentai.org");
    assert_ne!(lying, WORKED);
    let err = SourceDescriptor::parse(&lying).expect_err("host mismatch must not validate");
    assert_eq!(err.code(), "source_mismatch");
}

/// An unknown source id is rejected outright.
#[test]
fn descriptor_with_unknown_source_is_rejected() {
    let unknown = WORKED.replace("\"nhentai\"", "\"not-a-source\"");
    assert_ne!(unknown, WORKED);
    let err = SourceDescriptor::parse(&unknown).expect_err("unknown source must not validate");
    assert_eq!(err.code(), "unknown_source");
}

/// A malformed naming template is rejected when the descriptor loads,
/// not later when a name is rendered.
#[test]
fn descriptor_with_malformed_template_is_rejected() {
    let bad = WORKED.replace("%i - %t [%a]", "%i - %q [%a]");
    assert_ne!(bad, WORKED);
    assert!(SourceDescriptor::parse(&bad).is_err());
}

/// Template-level attacks: unknown tokens and dangling percents are
/// errors, never silently passed through.
#[test]
fn malformed_templates_fail_closed() {
    assert!(check_template("%x").is_err());
    assert!(check_template("name %").is_err());
    let r = row("1", CastCoding::Adult, None);
    assert!(format_name("%i %z", &r).is_err());
    assert!(format_name("%i %", &r).is_err());
}

/// A batch containing an indeterminate item and a blocklist hit:
/// the batch continues, the good row clears, both bad rows are
/// excluded and logged with reasons. No capability is issued for
/// either bad row (the cleared vec is the only capability source).
#[test]
fn batch_with_indeterminate_and_blocked_items_continues_and_logs() {
    let screen = Screen::new(Blocklist::new(&["school uniform"]));
    let batch = screen.evaluate_batch(vec![
        row("a1", CastCoding::Adult, None),
        row("a2", CastCoding::Ambiguous, None),
        row("a3", CastCoding::Adult, Some("school uniform")),
        row("a4", CastCoding::Unknown, None),
        row("a5", CastCoding::Adult, None),
    ]);
    assert_eq!(batch.records.len(), 5, "every row gets a record");
    assert_eq!(batch.cleared.len(), 2, "only the clean adult rows clear");
    assert_eq!(batch.exclusions.len(), 3, "every rejection is logged");
    assert_eq!(batch.records[1].determination, Determination::Indeterminate);
    assert_eq!(batch.records[2].determination, Determination::Excluded);
    assert!(batch.records[2].reason.contains("blocklist"));
    assert_eq!(batch.records[3].determination, Determination::Indeterminate);
}

/// The blocklist overrides an adult coding: a blocklist term in the
/// title excludes even an adult-coded row.
#[test]
fn blocklist_hit_in_title_excludes_adult_row() {
    let screen = Screen::new(Blocklist::new(&["specimen a3"]));
    let outcome = screen.evaluate(row("a3", CastCoding::Adult, None));
    assert_eq!(outcome.record.determination, Determination::Excluded);
    assert!(outcome.cleared.is_none());
}

/// Batch bounds: an ID list beyond the descriptor's cap, and a
/// malformed ID, are both rejected before any census work.
#[test]
fn oversized_and_malformed_batches_are_rejected() {
    let many: String = (0..50).map(|i| format!("{i}\n")).collect();
    assert!(parse_id_list(&many, 10).is_err());
    assert!(parse_id_list("ok1\nbad id!\n", 10).is_err());
    assert!(parse_id_list("../../etc/passwd\n", 10).is_err());
}
