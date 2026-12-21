//! Typed errors for the descriptor pipeline.
//!
//! Every failure a caller can act on is a value of [`Error`]; internal
//! invariants that a correct implementation has already established are
//! asserted, never encoded here.

use std::fmt;

/// Maximum length, in bytes, of a context string carried by an error.
pub const ERROR_CONTEXT_BYTES_MAX: usize = 256;

/// Errors returned by descriptor parsing, validation, census, screening,
/// formatting, and fetch planning.
#[derive(Debug)]
pub enum Error {
    /// Input was not well-formed JSON for the expected shape.
    Parse {
        /// Bounded context naming what was being parsed.
        context: String,
    },
    /// A descriptor failed validation. `code` is a stable machine-readable
    /// name (e.g. `source_mismatch`); `context` is bounded human context.
    DescriptorInvalid {
        /// Stable machine-readable failure code.
        code: &'static str,
        /// Bounded human-readable context.
        context: String,
    },
    /// A naming template used an unknown or malformed token.
    Template {
        /// Bounded human-readable context.
        context: String,
    },
    /// A batch input (ID list, fixture set) exceeded a named bound or was
    /// malformed.
    Batch {
        /// Bounded human-readable context.
        context: String,
    },
    /// A metadata provider could not answer for an ID.
    Provider {
        /// Bounded human-readable context.
        context: String,
    },
    /// An I/O failure in the thin CLI shell (the library performs no I/O).
    Io {
        /// Bounded human-readable context.
        context: String,
    },
}

impl Error {
    /// Build a parse error with bounded context.
    pub fn parse(context: &str) -> Self {
        Error::Parse {
            context: bound(context),
        }
    }

    /// Build a descriptor-validation error with a stable code.
    pub fn descriptor(code: &'static str, context: &str) -> Self {
        Error::DescriptorInvalid {
            code,
            context: bound(context),
        }
    }

    /// Build a template error with bounded context.
    pub fn template(context: &str) -> Self {
        Error::Template {
            context: bound(context),
        }
    }

    /// Build a batch error with bounded context.
    pub fn batch(context: &str) -> Self {
        Error::Batch {
            context: bound(context),
        }
    }

    /// Build a provider error with bounded context.
    pub fn provider(context: &str) -> Self {
        Error::Provider {
            context: bound(context),
        }
    }

    /// Build an I/O error with bounded context.
    pub fn io(context: &str) -> Self {
        Error::Io {
            context: bound(context),
        }
    }

    /// The stable machine-readable code for this error.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Parse { .. } => "parse_error",
            Error::DescriptorInvalid { code, .. } => code,
            Error::Template { .. } => "template_error",
            Error::Batch { .. } => "batch_error",
            Error::Provider { .. } => "provider_error",
            Error::Io { .. } => "io_error",
        }
    }
}

fn bound(context: &str) -> String {
    if context.len() <= ERROR_CONTEXT_BYTES_MAX {
        context.to_string()
    } else {
        let mut end = ERROR_CONTEXT_BYTES_MAX;
        while !context.is_char_boundary(end) {
            end -= 1;
        }
        context[..end].to_string()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { context } => write!(f, "parse error: {context}"),
            Error::DescriptorInvalid { code, context } => {
                write!(f, "descriptor invalid [{code}]: {context}")
            }
            Error::Template { context } => write!(f, "template error: {context}"),
            Error::Batch { context } => write!(f, "batch error: {context}"),
            Error::Provider { context } => write!(f, "provider error: {context}"),
            Error::Io { context } => write!(f, "io error: {context}"),
        }
    }
}

impl std::error::Error for Error {}
