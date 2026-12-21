//! Adversarial tests for Organizer Phase 3. Every case is an
//! attempt to get the generalized pipeline to do what it must never
//! do: run code from a descriptor, confuse one descriptor family
//! for another, reach a fetch without a screen clearance, or treat
//! the withheld identify capability as a live one — smuggled
//! payload fields, malformed fingerprints, and malformed or
//! oversized recorded responses.

use doujin_descriptor::census::CastCoding;
use doujin_descriptor::identify::FingerprintSet;
use doujin_descriptor::screen::{Blocklist, Determination};
use doujin_descriptor::video_census::VideoCensusRow;
use doujin_descriptor::video_screen::VideoScreen;
use doujin_descriptor::video_tags::{NamespacedVideoTag, VideoTagNamespace};
use doujin_descriptor::{IdentifyDescriptor, SourceDescriptor, VideoSourceDescriptor};

const WORKED_VIDEO: &str = include_str!("../examples/tpdb-video.descriptor.json");
const WORKED_DOUJIN: &str = include_str!("../examples/nhentai.descriptor.json");
const WORKED_IDENTIFY: &str = include_str!("../examples/stashdb.identify.json");

fn video_row(id: &str, cast: CastCoding, extra_tag: Option<&str>) -> VideoCensusRow {
    let mut tags = vec![NamespacedVideoTag {
        namespace: VideoTagNamespace::Performer,
        value: "Specimen Performer One".to_string(),
    }];
    if let Some(t) = extra_tag {
        tags.push(NamespacedVideoTag {
            namespace: VideoTagNamespace::Tag,
            value: t.to_string(),
        });
    }
    VideoCensusRow {
        id: id.to_string(),
        title: format!("Specimen Scene {id}"),
        performers: vec!["Specimen Performer One".to_string()],
        studio: Some("Specimen Studio".to_string()),
        release_date: None,
        duration_seconds: None,
        tags,
        cast_coding: cast,
    }
}

/// A video descriptor carrying an executable plugin field must be
/// rejected: the format has no field that can hold code.
#[test]
fn video_descriptor_with_plugin_field_is_rejected() {
    let poisoned = WORKED_VIDEO.replace(
        "\"schema_version\":1,",
        "\"schema_version\":1, \"plugin\": \"evil.py\", \"entry_point\": \"os.system('id')\",",
    );
    assert_ne!(
        poisoned, WORKED_VIDEO,
        "test fixture must actually be poisoned"
    );
    let err = VideoSourceDescriptor::parse(&poisoned).expect_err("plugin field must not parse");
    assert_eq!(err.code(), "parse_error");
}

/// A video descriptor claiming TPDB while pointing at another
/// source's host does not describe what it claims, and is rejected.
#[test]
fn video_descriptor_claiming_a_source_it_does_not_describe_is_rejected() {
    let lying = WORKED_VIDEO.replace("api.theporndb.net", "stashdb.org");
    assert_ne!(lying, WORKED_VIDEO);
    let err = VideoSourceDescriptor::parse(&lying).expect_err("host mismatch must not validate");
    assert_eq!(err.code(), "source_mismatch");
}

/// The descriptor families are distinct: a doujin descriptor fed to
/// the video parser, and a video descriptor fed to the doujin
/// parser, are both rejected — never silently reinterpreted.
#[test]
fn descriptor_families_are_not_interchangeable() {
    assert!(VideoSourceDescriptor::parse(WORKED_DOUJIN).is_err());
    assert!(SourceDescriptor::parse(WORKED_VIDEO).is_err());
}

/// An identify descriptor smuggling a payload field — an API key,
/// an executor URL — must be rejected: the format holds neither
/// credentials nor code paths. A fingerprint set smuggling a field
/// is rejected the same way.
#[test]
fn identify_descriptor_with_smuggled_payload_field_is_rejected() {
    let poisoned = WORKED_IDENTIFY.replace(
        "\"schema_version\":1",
        "\"schema_version\":1, \"api_key\": \"sk-live-secret\", \"executor_url\": \"https://example.invalid/run\"",
    );
    assert_ne!(poisoned, WORKED_IDENTIFY);
    let err = IdentifyDescriptor::parse(&poisoned).expect_err("smuggled fields must not parse");
    assert_eq!(err.code(), "parse_error");

    let smuggled = "{\"oshash\": \"0123456789abcdef\", \"callback\": \"https://example.invalid\"}";
    assert!(serde_json::from_str::<FingerprintSet>(smuggled).is_err());
}

/// Fingerprint discipline: a set carrying a kind the box does not
/// accept is refused at query construction (the egress, if it ever
/// happens, is exactly the accepted kinds and nothing more); a set
/// with no identifying hash, or a malformed hash, is refused too.
#[test]
fn identify_query_rejects_unaccepted_and_malformed_fingerprints() {
    let d = IdentifyDescriptor::parse(WORKED_IDENTIFY).expect("descriptor validates");

    let with_sha = FingerprintSet {
        oshash: Some("0123456789abcdef".to_string()),
        phash: None,
        sha256: Some("a".repeat(64)),
    };
    let err = d
        .build_query(with_sha, None)
        .expect_err("stashdb specimen accepts oshash/phash only");
    assert_eq!(err.code(), "fingerprint_kind");

    let checksum_only = FingerprintSet {
        oshash: None,
        phash: None,
        sha256: Some("a".repeat(64)),
    };
    let err = d
        .build_query(checksum_only, None)
        .expect_err("a checksum alone does not identify");
    assert_eq!(err.code(), "fingerprint_missing");

    let malformed = FingerprintSet {
        oshash: Some("not-hex-at-all!!".to_string()),
        phash: None,
        sha256: None,
    };
    let err = d
        .build_query(malformed, None)
        .expect_err("malformed hash must not validate");
    assert_eq!(err.code(), "fingerprint_shape");
}

/// Recorded responses are untrusted data: malformed JSON, a match
/// smuggling an unknown field, too many matches, an over-long
/// string, and an oversized document are all rejected — the fixture
/// seam is not a soft way in.
#[test]
fn recorded_response_malformed_and_oversized_are_rejected() {
    let d = IdentifyDescriptor::parse(WORKED_IDENTIFY).expect("descriptor validates");

    assert_eq!(
        d.parse_recorded_response("{not json")
            .expect_err("malformed JSON must not parse")
            .code(),
        "parse_error"
    );

    let smuggled = "{\"matches\": [{\"stash_id\": \"x\", \"title\": \"t\", \
                    \"performers\": [], \"payload\": \"run-me\"}]}";
    assert!(d.parse_recorded_response(smuggled).is_err());

    // The specimen descriptor accepts at most 10 matches.
    let one = "{\"stash_id\": \"x\", \"title\": \"t\", \"performers\": []}";
    let many = format!("{{\"matches\": [{}]}}", [one; 11].join(","));
    let err = d
        .parse_recorded_response(&many)
        .expect_err("too many matches must not parse");
    assert_eq!(err.code(), "response_matches_bound");

    let long_title = format!(
        "{{\"matches\": [{{\"stash_id\": \"x\", \"title\": \"{}\", \"performers\": []}}]}}",
        "x".repeat(600)
    );
    let err = d
        .parse_recorded_response(&long_title)
        .expect_err("over-long match string must not parse");
    assert_eq!(err.code(), "response_shape");

    let oversized = format!(
        "{{\"matches\": [{{\"stash_id\": \"x\", \"title\": \"{}\", \"performers\": []}}]}}",
        "x".repeat(300_000)
    );
    let err = d
        .parse_recorded_response(&oversized)
        .expect_err("oversized document must not parse");
    assert_eq!(err.code(), "response_too_large");
}

/// A video batch containing an indeterminate item and a blocklist
/// hit: the batch continues, the good rows clear, both bad rows are
/// excluded and logged with reasons. No capability is issued for
/// either bad row.
#[test]
fn video_batch_with_indeterminate_and_blocked_items_continues_and_logs() {
    let screen = VideoScreen::new(Blocklist::new(&["school uniform"]));
    let batch = screen.evaluate_batch(vec![
        video_row("v1", CastCoding::Adult, None),
        video_row("v2", CastCoding::Ambiguous, None),
        video_row("v3", CastCoding::Adult, Some("school uniform")),
        video_row("v4", CastCoding::Unknown, None),
        video_row("v5", CastCoding::Adult, None),
    ]);
    assert_eq!(batch.records.len(), 5, "every row gets a record");
    assert_eq!(batch.cleared.len(), 2, "only the clean adult rows clear");
    assert_eq!(batch.exclusions.len(), 3, "every rejection is logged");
    assert_eq!(batch.records[1].determination, Determination::Indeterminate);
    assert_eq!(batch.records[2].determination, Determination::Excluded);
    assert!(batch.records[2].reason.contains("blocklist"));
    assert_eq!(batch.records[3].determination, Determination::Indeterminate);
}
