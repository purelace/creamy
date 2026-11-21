use creamy_xmlc::{
    SemanticModel,
    symbols::{ObjectSymbol, Type},
};

const SAMPLE: &str = include_str!("samples/object.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/object.cmp");

fn get_object(t: &Type) -> &ObjectSymbol {
    let Type::Object(s) = t else {
        panic!("invalid type");
    };
    s
}

#[test]
fn object_layout() {
    let protocol = match SemanticModel::compile(SAMPLE) {
        Ok(protocol) => protocol,
        Err(d) => {
            d.print(SAMPLE_PATH, SAMPLE);
            panic!();
        }
    };

    let ident = protocol.pool().get_id("Content");
    let object = protocol
        .types()
        .iter()
        .find(|s| s.ident() == ident)
        .map(get_object)
        .expect("object `Content` not found");

    let original = object.fields.clone().to_vec();

    let Type::LightweightObject(s) = protocol.table().get_type(object.lightweight) else {
        panic!("invalid type");
    };

    let lightweight = s.fields.clone().to_vec();

    assert_eq!(original.len(), 2);
    assert!(!original[0].metadata.padding);
    assert!(!original[1].metadata.padding);

    assert_eq!(lightweight.len(), 3);
    assert!(!lightweight[0].metadata.padding);
    assert!(lightweight[1].metadata.padding);
    assert!(!lightweight[2].metadata.padding);
}
