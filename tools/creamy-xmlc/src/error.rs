use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

use crate::Diagnostics;

fn format_list(list: &[&str]) -> String {
    match list {
        [item] => format!("`{item}`"),
        [a, b] => format!("`{a}` or `{b}`"),
        _ => {
            let Some((last, elements)) = list.split_last() else {
                return String::new();
            };
            let joined = elements
                .iter()
                .map(|s| format!("`{s}`"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{joined}, or `{last}`")
        }
    }
}

#[derive(Debug, Error, Diagnostic, Clone, PartialEq, Eq)]
#[diagnostic(severity(Error))]
pub enum SyntaxError {
    #[error("expected `{expected}`")]
    UnexpectedToken {
        expected: &'static str,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("expected one of {}", format_list(.list))]
    UnexpectedTokenWithList {
        list: &'static [&'static str],
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("expected an item")]
    UnexpectedEOF {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("unknown keyword `{actual}`")]
    UnknownKeyword {
        actual: String,

        #[label("Here")]
        span: SourceSpan,
    },

    #[error("unexpected trailing tokens")]
    UnexpectedTrailingTokens {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("missing delimiter `{expected}`")]
    MissingDelimiter {
        expected: char,
        #[label("Here")]
        span: SourceSpan,
    },
}

#[derive(Debug, Error, Diagnostic, Clone, PartialEq, Eq)]
#[error(transparent)]
#[diagnostic(transparent)]
pub enum ProtocolError {
    SyntaxError(#[from] SyntaxError),
    SemanticError(#[from] SemanticError),
}

pub trait ProtocolErrorExt<T: Fallback> {
    fn or_recover(self, diagnostics: &mut Diagnostics) -> T;
}

impl<T: Fallback, E: Into<ProtocolError>> ProtocolErrorExt<T> for Result<T, E> {
    fn or_recover(self, diagnostics: &mut Diagnostics) -> T {
        match self {
            Ok(value) => value,
            Err(error) => diagnostics.report_err(error),
        }
    }
}

pub trait Fallback {
    fn fallback() -> Self;
}

impl Fallback for () {
    fn fallback() -> Self {}
}

impl Fallback for bool {
    fn fallback() -> Self {
        false
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq, Diagnostic)]
#[diagnostic(severity(Error))]
pub enum SemanticError {
    #[error("invalid version format")]
    #[diagnostic(code(semantic::invalid_version_format))]
    #[diagnostic(help("allowed syntax: MAJOR.MINOR.PATCH"))]
    InvalidVersionFormat {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("invalid access value")]
    #[diagnostic(code(semantic::invalid_access))]
    #[diagnostic(help("allowed values: Public, Private"))]
    InvalidAccess {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("zero sized {kind} is not allowed")]
    #[diagnostic(code(semantic::zero_size))]
    ZeroSize {
        kind: &'static str,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("invalid enum underlying type")]
    #[diagnostic(code(semantic::invalid_enum_underlying_type))]
    #[diagnostic(help("supported types: u8, u16, u32, u64, i8, i16, i32, i64"))]
    InvalidEnumUnderlyingType {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("enum variant value out of range: {value}")]
    #[diagnostic(code(semantic::enum_variant_value_out_of_range))]
    #[diagnostic(help("allowed range ({min}..={max})"))]
    EnumVariantValueOutOfRange {
        value: String,
        min: i64,
        max: u64,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("cannot resolve type: required type `{kind}` not found.")]
    CannotResolveFieldTypeNotFound {
        from: String,
        kind: String,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("too many messages in protocol")]
    #[diagnostic(code(ast::too_many_messages))]
    #[diagnostic(help("max 256"))]
    TooManyMessages,

    #[error("item with name `{name}` already exist")]
    ItemDefinedMultipleTimes {
        name: String,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("invalid directive value, expected `{expected}`")]
    InvalidDirectiveValue {
        expected: &'static str,
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("missing `{name}` directive")]
    MissingDirective { name: &'static str },

    #[error("unknown directive")]
    UnknownDirective {
        #[label("Here")]
        span: SourceSpan,
    },

    #[error("recursive type {target} has infinite size")]
    #[help("recursive without indirection")]
    RecursiveType {
        target: String,
        #[label("Here")]
        span: SourceSpan,
    },
}
