use creamy_xmlc::{
    CompilationResult, SemanticModel,
    symbols::{FrameSymbol, FrameSymbolType, StructSymbol, Type},
};

const SAMPLE: &str = include_str!("samples/metadata.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/metadata.cmp");

fn get_struct(t: &Type) -> &StructSymbol {
    let Type::Struct(s) = t else {
        panic!("invalid type");
    };
    s
}

fn find_struct<'a>(protocol: &'a SemanticModel, object: &'static str) -> &'a StructSymbol {
    let ident = protocol.pool().get_id(object);
    protocol
        .types()
        .iter()
        .find(|t| t.ident().value == ident)
        .map_or_else(|| panic!("struct `{object}` not found"), get_struct)
}

fn find_frame<'a>(protocol: &'a SemanticModel, frame: &'static str) -> &'a FrameSymbol {
    let ident = protocol.pool().get_id(frame);
    protocol
        .stable()
        .iter()
        .find(|t| t.ident.value == ident)
        .unwrap_or_else(|| panic!("frame `{frame}` not found"))
}

#[test]
fn heap_ref_propagation() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }

    let string = find_struct(&model, "String");
    assert!(string.metadata.heap_ref);
    let string_fields = string.fields.clone().to_vec();
    assert_eq!(string_fields.len(), 1);
    assert!(string_fields[0].metadata.heap_ref);

    let parameters = find_struct(&model, "Parameters");
    assert!(!parameters.metadata.heap_ref);
    assert!(parameters.fields.iter().all(|f| !f.metadata.heap_ref));

    let person = find_struct(&model, "Person");
    assert!(person.metadata.heap_ref);
    assert_eq!(person.fields.len(), 2);
    assert!(person.fields[0].metadata.heap_ref);
    assert!(!person.fields[1].metadata.heap_ref);

    {
        let frame = find_frame(&model, "SendFullPersonData");
        let FrameSymbolType::Stream { metadata, .. } = &frame.frame_type else {
            panic!("invalid type");
        };

        assert!(metadata.heap_ref);
        assert_eq!(frame.fields.len(), 1);
        assert!(frame.fields[0].metadata.heap_ref);
    }

    {
        let frame = find_frame(&model, "SendPersonParams");
        let FrameSymbolType::Stream { metadata, .. } = &frame.frame_type else {
            panic!("invalid type");
        };

        assert!(!metadata.heap_ref);
        assert_eq!(frame.fields.len(), 1);
        assert!(!frame.fields[0].metadata.heap_ref);
    }

    {
        let frame = find_frame(&model, "GetBytes");
        let FrameSymbolType::Stream { metadata, .. } = &frame.frame_type else {
            panic!("invalid type");
        };

        assert!(metadata.heap_ref);
        assert_eq!(frame.fields.len(), 1);
        assert!(frame.fields[0].metadata.heap_ref);
    }
}
