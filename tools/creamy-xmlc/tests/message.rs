use std::assert_matches;

use creamy_xmlc::{CompilationResult, SemanticModel, symbols::MessageSymbolType};

const SAMPLE: &str = include_str!("samples/message.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/message.cmp");

#[test]
fn message_layout() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }

    let ident = model.pool().get_id("Fields");
    let message = model
        .stable()
        .iter()
        .find(|s| s.ident.value == ident)
        .expect("message `Fields` not found");

    assert_matches!(message.message_type, MessageSymbolType::Single);

    let MessageSymbolType::Single = &message.message_type else {
        panic!("Invalid message type")
    };

    let ident = model.pool().get_id("Complex");
    let message = model
        .stable()
        .iter()
        .find(|s| s.ident.value == ident)
        .expect("message `Complex` not found");

    let MessageSymbolType::Stream { content, view, .. } = &message.message_type else {
        panic!("Invalid message type")
    };

    let original = content.clone().to_vec();
    let view = view.fields.clone().to_vec();

    assert_eq!(original.len(), 5);
    assert!(!original[0].metadata.padding);
    assert!(!original[1].metadata.padding);

    assert_eq!(view.len(), 6);
    assert!(!view[0].metadata.padding);
    assert!(view[1].metadata.padding);
    assert!(!view[2].metadata.padding);
}
