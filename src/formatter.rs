//! The declarative naming formatter.
//!
//! Templates are data: literal text plus the token set inherited from
//! doujinshi-dl's metadata formatter — `%i` id, `%t` title, `%s`
//! translated title, `%a` artists, `%g` groups, `%f` favourites — and
//! `%%` for a literal percent. Anything else after a `%` is an error,
//! never a guess. Substituted values are path-sanitised, and the output
//! is length-bounded.

use crate::census::CensusRow;
use crate::error::Error;

/// Maximum length, in bytes, of a rendered name.
pub const NAME_BYTES_MAX: usize = 240;

/// Check a template's syntax without rendering it.
///
/// # Errors
/// Returns [`Error`] on an unknown token or a dangling `%`.
pub fn check_template(template: &str) -> Result<(), Error> {
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('%' | 'i' | 't' | 's' | 'a' | 'g' | 'f') => {}
                Some(other) => {
                    return Err(Error::template(&format!("unknown token %{other}")));
                }
                None => return Err(Error::template("dangling % at end of template")),
            }
        }
    }
    Ok(())
}

/// Render a naming template against one census row.
///
/// # Errors
/// Returns [`Error`] on a malformed template or when the rendered name
/// is empty or beyond the length bound.
pub fn format_name(template: &str, row: &CensusRow) -> Result<String, Error> {
    check_template(template)?;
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
            's' => row.translated_title.clone().unwrap_or_default(),
            'a' => row.artists.join(", "),
            'g' => row.groups.join(", "),
            'f' => row.favourites.to_string(),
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

/// Replace path-hostile characters in a substituted value.
pub(crate) fn sanitise(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}
