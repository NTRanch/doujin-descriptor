//! Thin CLI shell over the doujin-descriptor library.
//!
//! Verbs:
//! - `validate <descriptor.json>` — parse + validate a descriptor.
//! - `dry-run <descriptor.json> <ids.txt> <fixtures.json> [blocklist.txt]`
//!   — census over fixture metadata, then screen. **Stops at metadata:**
//!   emits the census manifest and the screening records (including the
//!   exclusion log). Emits no fetch plans and performs no network I/O.
//! - `validate-video <descriptor.json>` — parse + validate a video
//!   source descriptor (Phase 3).
//! - `video-dry-run <descriptor.json> <ids.txt> <fixtures.json>
//!   [blocklist.txt]` — the video census + screen over fixtures, same
//!   stop-at-metadata posture.
//! - `identify-check <identify.json> <fingerprints.json>
//!   <recorded-response.json>` — validate an identify descriptor,
//!   build its query document, parse a *recorded* fixture response,
//!   and emit the provenance records, each marked NOT EXECUTED.
//!   **Activation is withheld:** this verb performs no network I/O
//!   and transmits nothing; no verb in this binary can.
//!
//! Every verb answers with one JSON envelope on stdout
//! (`{"ok":true,"verb":...,"result":...}` or
//! `{"ok":false,"verb":...,"error":{"code":...,"message":...}}`),
//! the estate's agent-facing surface convention (adaptation A3).

#![forbid(unsafe_code)]

use std::process::ExitCode;

use doujin_descriptor::census::{parse_id_list, run_census, FixtureProvider};
use doujin_descriptor::identify::{FingerprintSet, IdentificationRecord};
use doujin_descriptor::screen::{Blocklist, Screen};
use doujin_descriptor::video_census::{run_video_census, VideoFixtureProvider};
use doujin_descriptor::video_screen::VideoScreen;
use doujin_descriptor::{Error, IdentifyDescriptor, SourceDescriptor, VideoSourceDescriptor};

/// Maximum input file size the CLI will read, in bytes.
const INPUT_BYTES_MAX: u64 = 4 * 1024 * 1024;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verb = args.first().map_or("", String::as_str);
    let outcome = match verb {
        "validate" => cmd_validate(&args[1..]),
        "dry-run" => cmd_dry_run(&args[1..]),
        "validate-video" => cmd_validate_video(&args[1..]),
        "video-dry-run" => cmd_video_dry_run(&args[1..]),
        "identify-check" => cmd_identify_check(&args[1..]),
        _ => Err(Error::io(
            "usage: doujin-census <validate|dry-run|validate-video|video-dry-run|identify-check> [args]",
        )),
    };
    match outcome {
        Ok(result) => {
            println!(
                "{}",
                serde_json::json!({"ok": true, "verb": verb, "result": result})
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({
                    "ok": false,
                    "verb": verb,
                    "error": {"code": e.code(), "message": e.to_string()},
                })
            );
            ExitCode::FAILURE
        }
    }
}

fn read_bounded(path: &str) -> Result<String, Error> {
    let meta = std::fs::metadata(path).map_err(|e| Error::io(&e.to_string()))?;
    if meta.len() > INPUT_BYTES_MAX {
        return Err(Error::io("input file exceeds the size bound"));
    }
    std::fs::read_to_string(path).map_err(|e| Error::io(&e.to_string()))
}

fn cmd_validate(args: &[String]) -> Result<serde_json::Value, Error> {
    let [path] = args else {
        return Err(Error::io("usage: validate <descriptor.json>"));
    };
    let descriptor = SourceDescriptor::parse(&read_bounded(path)?)?;
    Ok(serde_json::json!({
        "source_id": descriptor.source_id,
        "display_name": descriptor.display_name,
        "requires_account_token": descriptor.requires_account_token,
    }))
}

fn cmd_dry_run(args: &[String]) -> Result<serde_json::Value, Error> {
    if args.len() < 3 || args.len() > 4 {
        return Err(Error::io(
            "usage: dry-run <descriptor.json> <ids.txt> <fixtures.json> [blocklist.txt]",
        ));
    }
    let descriptor = SourceDescriptor::parse(&read_bounded(&args[0])?)?;
    let ids = parse_id_list(&read_bounded(&args[1])?, descriptor.batch_manifest.ids_max)?;
    let provider = FixtureProvider::from_json(&read_bounded(&args[2])?)?;
    let manifest = run_census(&provider, &descriptor, &ids)?;

    let terms: Vec<String> = if args.len() == 4 {
        read_bounded(&args[3])?
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    let term_refs: Vec<&str> = terms.iter().map(String::as_str).collect();
    let screen = Screen::new(Blocklist::new(&term_refs));
    let screening = screen.evaluate_batch(manifest.rows.clone());

    Ok(serde_json::json!({
        "manifest": manifest,
        "records": screening.records,
        "exclusions": screening.exclusions,
        "cleared_ids": screening
            .cleared
            .iter()
            .map(|item| item.row().id.clone())
            .collect::<Vec<_>>(),
        "note": "dry run stops at metadata: no fetch plans emitted, no network I/O performed",
    }))
}

fn read_blocklist_file(path: Option<&String>) -> Result<Vec<String>, Error> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    Ok(read_bounded(path)?
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

fn cmd_validate_video(args: &[String]) -> Result<serde_json::Value, Error> {
    let [path] = args else {
        return Err(Error::io("usage: validate-video <descriptor.json>"));
    };
    let descriptor = VideoSourceDescriptor::parse(&read_bounded(path)?)?;
    Ok(serde_json::json!({
        "source_id": descriptor.source_id,
        "display_name": descriptor.display_name,
        "requires_account_token": descriptor.requires_account_token,
    }))
}

fn cmd_video_dry_run(args: &[String]) -> Result<serde_json::Value, Error> {
    if args.len() < 3 || args.len() > 4 {
        return Err(Error::io(
            "usage: video-dry-run <descriptor.json> <ids.txt> <fixtures.json> [blocklist.txt]",
        ));
    }
    let descriptor = VideoSourceDescriptor::parse(&read_bounded(&args[0])?)?;
    let ids = parse_id_list(&read_bounded(&args[1])?, descriptor.batch_manifest.ids_max)?;
    let provider = VideoFixtureProvider::from_json(&read_bounded(&args[2])?)?;
    let manifest = run_video_census(&provider, &descriptor, &ids)?;

    let terms = read_blocklist_file(args.get(3))?;
    let term_refs: Vec<&str> = terms.iter().map(String::as_str).collect();
    let screen = VideoScreen::new(Blocklist::new(&term_refs));
    let screening = screen.evaluate_batch(manifest.rows.clone());

    Ok(serde_json::json!({
        "manifest": manifest,
        "records": screening.records,
        "exclusions": screening.exclusions,
        "cleared_ids": screening
            .cleared
            .iter()
            .map(|item| item.row().id.clone())
            .collect::<Vec<_>>(),
        "note": "dry run stops at metadata: no fetch plans emitted, no network I/O performed",
    }))
}

fn cmd_identify_check(args: &[String]) -> Result<serde_json::Value, Error> {
    let [identify_path, fingerprints_path, response_path] = args else {
        return Err(Error::io(
            "usage: identify-check <identify.json> <fingerprints.json> <recorded-response.json>",
        ));
    };
    let descriptor = IdentifyDescriptor::parse(&read_bounded(identify_path)?)?;
    let fingerprints_text = read_bounded(fingerprints_path)?;
    let fingerprints: FingerprintSet =
        serde_json::from_str(&fingerprints_text).map_err(|e| Error::parse(&e.to_string()))?;
    let query = descriptor.build_query(fingerprints, None)?;
    let response = descriptor.parse_recorded_response(&read_bounded(response_path)?)?;
    let records = IdentificationRecord::from_recorded_response(&descriptor, &query, &response)?;

    Ok(serde_json::json!({
        "box_id": descriptor.box_id,
        "requires_api_key": descriptor.requires_api_key,
        "query_document": query.to_document(),
        "records": records,
        "note": "NOT EXECUTED: activation withheld — no query was transmitted, no network I/O performed; the response was parsed from a local recorded fixture",
    }))
}
