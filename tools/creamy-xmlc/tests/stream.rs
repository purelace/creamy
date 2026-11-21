use creamy_xmlc::{SemanticModel, symbols::MessageSymbolType};

const SAMPLE: &str = include_str!("samples/stream.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/stream.cmp");

#[test]
fn stream_layout() {
    let protocol = match SemanticModel::compile(SAMPLE) {
        Ok(protocol) => protocol,
        Err(d) => {
            d.print(SAMPLE_PATH, SAMPLE);
            panic!();
        }
    };

    let ident = protocol.pool().get_id("Fields");
    let message = protocol
        .stable()
        .iter()
        .find(|s| s.ident == ident)
        .expect("stream `Fields` not found");

    let MessageSymbolType::Stream {
        content,
        lightweight,
        ..
    } = &message.message_type
    else {
        panic!("Invalid message type")
    };

    let original = content.clone().to_vec();
    let lightweight = lightweight.fields.clone().to_vec();

    assert_eq!(original.len(), 2);
    assert!(!original[0].metadata.padding);
    assert!(!original[1].metadata.padding);

    assert_eq!(lightweight.len(), 3);
    assert!(!lightweight[0].metadata.padding);
    assert!(lightweight[1].metadata.padding);
    assert!(!lightweight[2].metadata.padding);
}
