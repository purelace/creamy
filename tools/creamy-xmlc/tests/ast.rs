mod common;
mod generator;

use std::assert_matches;

use creamy_xmlc::error::{ProtocolError, SemanticError, SyntaxError};

use crate::{
    common::{compile, zero_span},
    generator::CMPGeneratorBuilder,
};

#[test]
fn ast_errors() {
    assert_diag!(
        "samples/ast_errors.cmp",
        SyntaxError::UnknownKeyword [ actual: "class" ],
        SyntaxError::UnexpectedToken [ expected: "=" ],
        SyntaxError::UnexpectedTokenWithList [ list: &[",", "}"] as &[&str] ],
        SyntaxError::UnexpectedToken [ expected: "=" ],
        SyntaxError::UnexpectedToken [ expected: ";" ],
        SyntaxError::UnexpectedTokenWithList [ list: &[",", "}"] as &[&str] ],
        SyntaxError::UnexpectedTrailingTokens [],
        SyntaxError::MissingDelimiter [ expected: ']' ],
        SyntaxError::UnexpectedTrailingTokens [],
        SyntaxError::UnexpectedToken [ expected: ";" ],
        SyntaxError::MissingDelimiter [ expected: '<' ],
        SyntaxError::MissingDelimiter [ expected: '>' ],
        SyntaxError::UnexpectedToken [ expected: "type" ],
        SyntaxError::UnexpectedToken [ expected: "type" ],
        SyntaxError::UnexpectedToken [ expected: "type" ],
        SyntaxError::UnexpectedToken [ expected: ":" ],
        SyntaxError::UnexpectedToken [ expected: "number" ],
        SyntaxError::UnexpectedToken [ expected: "number" ],
        SyntaxError::UnexpectedToken [ expected: "identifier" ],
        SyntaxError::UnexpectedToken [ expected: "identifier" ],
        SyntaxError::UnexpectedToken [ expected: "number" ],
    );
}

#[test]
fn too_many_messages() {
    const MAX_MESSAGES: usize = 256;
    const HEADER: &str = r#"
    #name    "name"
    #version "0.0.1"
    #access  "Private"
    #schema  1"#;

    let generator = CMPGeneratorBuilder::default()
        .messages(MAX_MESSAGES + 1)
        .fields_per_message(1)
        .build();

    let content = core::iter::once(HEADER.to_string())
        .chain(generator)
        .collect::<String>();

    assert_matches!(
        compile(&content).unwrap_err()[0],
        ProtocolError::SemanticError(SemanticError::TooManyMessages)
    );
}
