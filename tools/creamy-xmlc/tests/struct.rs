use std::assert_matches;

use creamy_xmlc::{
    CompilationResult, SemanticModel,
    symbols::{StructSymbol, StructType, Type},
};

const SAMPLE: &str = include_str!("samples/struct.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/struct.cmp");

fn get_struct(t: &Type) -> &StructSymbol {
    let Type::Struct(s) = t else {
        panic!("invalid type");
    };
    s
}

#[test]
fn struct_layout() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }

    let ident = model.pool().get_id("Content");
    let r#struct = model
        .types()
        .iter()
        .find(|s| s.ident().value == ident)
        .map(get_struct)
        .expect("struct `Content` not found");

    let original = &r#struct.fields;
    assert_eq!(original.len(), 3);
    assert!(!original[0].metadata.padding);
    assert!(original[1].metadata.padding);
    assert!(!original[2].metadata.padding);

    assert_matches!(
        r#struct.kind,
        StructType::Simple,
        "invalid type, expected: `StructType::Simple`"
    );

    let ident = model.pool().get_id("Heap");
    let r#struct = model
        .types()
        .iter()
        .find(|s| s.ident().value == ident)
        .map(get_struct)
        .expect("struct `Heap` not found");

    let original = r#struct.fields.clone().to_vec();
    assert_eq!(original.len(), 2);
    assert!(!original[0].metadata.padding);
    assert!(!original[1].metadata.padding);

    let StructType::Complex { view } = r#struct.kind else {
        panic!("invalid type");
    };

    let Type::StructView(s) = model.table().get_type(view) else {
        panic!("invalid type");
    };

    let view = &s.fields;

    assert_eq!(view.len(), 3);
    assert!(!view[0].metadata.padding);
    assert!(!view[1].metadata.padding);
    assert!(view[2].metadata.padding);
}
