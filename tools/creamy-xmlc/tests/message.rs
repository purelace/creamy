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

    assert_matches!(
        message.message_type,
        MessageSymbolType::Stream { .. },
        "invalid message type"
    );

    assert_eq!(message.fields.len(), 6);
    assert!(!message.fields[0].metadata.padding);
    assert!(message.fields[1].metadata.padding);
    assert!(!message.fields[2].metadata.padding);
    assert!(!message.fields[3].metadata.padding);
    assert!(!message.fields[4].metadata.padding);
    assert!(!message.fields[5].metadata.padding);
}
