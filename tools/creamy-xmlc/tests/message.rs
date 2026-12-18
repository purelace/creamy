use std::assert_matches;

use creamy_xmlc::{CompilationResult, SemanticModel, symbols::FrameSymbolType};

const SAMPLE: &str = include_str!("samples/frame.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/frame.cmp");

#[test]
fn frame_layout() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }

    let ident = model.pool().get_id("Fields");
    let frame = model
        .stable()
        .iter()
        .find(|s| s.ident.value == ident)
        .expect("frame `Fields` not found");

    assert_matches!(frame.frame_type, FrameSymbolType::Single);

    let FrameSymbolType::Single = &frame.frame_type else {
        panic!("Invalid frame type")
    };

    let ident = model.pool().get_id("Complex");
    let frame = model
        .stable()
        .iter()
        .find(|s| s.ident.value == ident)
        .expect("frame `Complex` not found");

    assert_matches!(
        frame.frame_type,
        FrameSymbolType::Stream { .. },
        "invalid frame type"
    );

    assert_eq!(frame.fields.len(), 6);
    assert!(!frame.fields[0].metadata.padding);
    assert!(frame.fields[1].metadata.padding);
    assert!(!frame.fields[2].metadata.padding);
    assert!(!frame.fields[3].metadata.padding);
    assert!(!frame.fields[4].metadata.padding);
    assert!(!frame.fields[5].metadata.padding);
}
