#![allow(clippy::missing_errors_doc)]
#![allow(unused)]

use creamy_xmlc::{
    SemanticModel,
    error::{ProtocolError, SemanticError, SyntaxError},
};
use miette::SourceSpan;

pub fn compile(content: &str) -> Result<SemanticModel, Vec<ProtocolError>> {
    let result = SemanticModel::compile(content);
    if result.diagnostics.has_errors() {
        Err(result.diagnostics.into_inner())
    } else {
        Ok(result.model)
    }
}

#[must_use]
pub const fn zero_span() -> SourceSpan {
    unsafe { std::mem::zeroed() }
}

pub fn zeroize_span(err: &mut ProtocolError) {
    match err {
        ProtocolError::SyntaxError(syntax) => match syntax {
            SyntaxError::UnknownKeyword { span, .. }
            | SyntaxError::UnexpectedToken { span, .. }
            | SyntaxError::UnexpectedTokenWithList { span, .. }
            | SyntaxError::UnexpectedTrailingTokens { span }
            | SyntaxError::MissingDelimiter { span, .. }
            | SyntaxError::UnexpectedEOF { span } => *span = zero_span(),
        },
        ProtocolError::SemanticError(e) => match e {
            SemanticError::InvalidVersionFormat { span }
            | SemanticError::InvalidAccess { span }
            | SemanticError::InvalidEnumUnderlyingType { span }
            | SemanticError::CannotResolveFieldTypeNotFound { span, .. }
            | SemanticError::ZeroSize { span, .. }
            | SemanticError::EnumVariantValueOutOfRange { span, .. }
            | SemanticError::ItemDefinedMultipleTimes { span, .. }
            | SemanticError::InvalidDirectiveValue { span, .. }
            | SemanticError::UnknownDirective { span }
            | SemanticError::RecursiveType { span, .. } => *span = zero_span(),
            SemanticError::MissingDirective { .. } | SemanticError::TooManyMessages => {}
        },
    }
}

pub fn zeroize_errors(errors: &mut Vec<ProtocolError>) {
    for err in errors {
        zeroize_span(err);
    }
}

#[macro_export]
macro_rules! assert_diag {
    (
        $path: expr,
        $(
            $error:path [
                $($ident:ident : $expr:expr),* $(,)?
            ]
        ),* $(,)?
    ) => {
        const SAMPLE: &str = include_str!($path);
        const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/", $path);
        let errors = compile(SAMPLE).unwrap_err();
        let mut o = errors.clone();
        common::zeroize_errors(&mut o);
        creamy_xmlc::Diagnostics::from(errors).print(SAMPLE_PATH, SAMPLE);
        pretty_assertions::assert_eq!(o,
            vec![
                $(
                    {
                        $error {
                            $(
                                $ident: $expr.into(),
                            )*
                            span: zero_span(),
                        }.into()
                    }
                ),*
            ]
        );
    };
}
