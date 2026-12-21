//! The declarative naming formatter for video scenes.
//!
//! Same discipline as the doujin formatter ([`crate::formatter`]),
//! with the token set a scene's metadata supports: `%i` id, `%t`
//! title, `%p` performers (comma-joined), `%s` studio, `%d` release
//! date, and `%%` for a literal percent. Anything else after a `%` is
//! an error, never a guess. Substituted values are path-sanitised by
//! the shared formatter helper, and the output is length-bounded by
//! the shared bound.

use crate::error::Error;
use crate::formatter::{sanitise, NAME_BYTES_MAX};
use crate::video_census::VideoCensusRow;

/// Check a video naming template's syntax without rendering it.
///
/// # Errors
/// Returns [`Error`] on an unknown token or a dangling `%`.
pub fn check_video_template(template: &str) -> Result<(), Error> {
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('%' | 'i' | 't' | 'p' | 's' | 'd') => {}
                Some(other) => {
                    return Err(Error::template(&format!("unknown token %{other}")));
                }
                None => return Err(Error::template("dangling % at end of template")),
            }
        }
    }
    Ok(())
}

/// Render a video naming template against one video census row.
///
/// # Errors
/// Returns [`Error`] on a malformed template or when the rendered
/// name is empty or beyond the length bound.
pub fn format_video_name(template: &str, row: &VideoCensusRow) -> Result<String, Error> {
    check_video_template(template)?;
    let mut out = String::new();
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let token = chars
            .next()
            .ok_or_else(|| Error::template("dangling % at end of template"))?;
        let value = match token {
            '%' => "%".to_string(),
            'i' => row.id.clone(),
            't' => row.title.clone(),
            'p' => row.performers.join(", "),
            's' => row.studio.clone().unwrap_or_default(),
            'd' => row.release_date.clone().unwrap_or_default(),
            other => return Err(Error::template(&format!("unknown token %{other}"))),
        };
        out.push_str(&sanitise(&value));
    }
    if out.is_empty() {
        return Err(Error::template("rendered name is empty"));
    }
    if out.len() > NAME_BYTES_MAX {
        return Err(Error::template("rendered name exceeds the length bound"));
    }
    Ok(out)
}
