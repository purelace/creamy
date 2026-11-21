use creamy_xmlc::{
    SemanticModel,
    symbols::{MessageSymbol, MessageSymbolType, ObjectSymbol, Type},
};

const SAMPLE: &str = include_str!("samples/metadata.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/metadata.cmp");

fn get_object(t: &Type) -> &ObjectSymbol {
    let Type::Object(o) = t else {
        panic!("invalid type");
    };
    o
}

fn find_object<'a>(protocol: &'a SemanticModel, object: &'static str) -> &'a ObjectSymbol {
    let ident = protocol.pool().get_id(object);
    protocol
        .types()
        .iter()
        .find(|t| t.ident() == ident)
        .map_or_else(|| panic!("object `{object}` not found"), get_object)
}

fn find_message<'a>(protocol: &'a SemanticModel, message: &'static str) -> &'a MessageSymbol {
    let ident = protocol.pool().get_id(message);
    protocol
        .stable()
        .iter()
        .find(|t| t.ident == ident)
        .unwrap_or_else(|| panic!("message `{message}` not found"))
}

#[test]
fn heap_ref_propagation() {
    let protocol = match SemanticModel::compile(SAMPLE) {
        Ok(protocol) => protocol,
        Err(d) => {
            d.print(SAMPLE_PATH, SAMPLE);
            panic!();
        }
    };

    let string = find_object(&protocol, "String");
    assert!(string.metadata.heap_ref);
    let string_fields = string.fields.clone().to_vec();
    assert_eq!(string_fields.len(), 1);
    assert!(string_fields[0].metadata.heap_ref);

    let parameters = find_object(&protocol, "Parameters");
    assert!(!parameters.metadata.heap_ref);
    assert!(parameters.fields.iter().all(|f| !f.metadata.heap_ref));

    let person = find_object(&protocol, "Person");
    assert!(person.metadata.heap_ref);
    assert_eq!(person.fields.len(), 2);
    assert!(person.fields[0].metadata.heap_ref);
    assert!(!person.fields[1].metadata.heap_ref);

    {
        let send_full_person_data = find_message(&protocol, "SendFullPersonData");
        let MessageSymbolType::Stream {
            content, metadata, ..
        } = &send_full_person_data.message_type
        else {
            panic!("invalid type");
        };

        assert!(metadata.heap_ref);
        assert_eq!(content.len(), 1);
        assert!(content[0].metadata.heap_ref);
    }

    {
        let send_person_params = find_message(&protocol, "SendPersonParams");
        let MessageSymbolType::Stream {
            content, metadata, ..
        } = &send_person_params.message_type
        else {
            panic!("invalid type");
        };

        assert!(!metadata.heap_ref);
        assert_eq!(content.len(), 1);
        assert!(!content[0].metadata.heap_ref);
    }

    {
        let get_byte = find_message(&protocol, "GetBytes");
        let MessageSymbolType::Stream {
            content, metadata, ..
        } = &get_byte.message_type
        else {
            panic!("invalid type");
        };

        assert!(metadata.heap_ref);
        assert_eq!(content.len(), 1);
        assert!(content[0].metadata.heap_ref);
    }
}
