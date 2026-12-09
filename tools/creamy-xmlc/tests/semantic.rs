mod common;

use creamy_xmlc::error::{SemanticError, SyntaxError};

use self::common::zero_span;
use crate::common::compile;

#[test]
fn semantic_errors_zero_sized_types() {
    assert_diag!(
        "samples/semantic_errors/zero_sized_types.cmp",
        SemanticError::ZeroSize [ kind: "flags" ],
        SemanticError::ZeroSize [ kind: "enums" ],
        SemanticError::ZeroSize [ kind: "structs" ],
    );
}

#[test]
fn semantic_errors_enums() {
    assert_diag!(
        "samples/semantic_errors/enum.cmp",
        SemanticError::InvalidEnumUnderlyingType [],
        SemanticError::EnumVariantValueOutOfRange [
            value: "-1",
            min: 0,
            max: u64::from(u32::MAX)
        ]
    );
}

#[test]
fn semantic_type_not_found() {
    assert_diag!(
        "samples/semantic_errors/type_not_found.cmp",
        SemanticError::CannotResolveFieldTypeNotFound [
            from: "Player",
            kind: "Vec2",
        ]
    );
}

#[test]
fn semantic_invalid_directive_values() {
    assert_diag!(
        "samples/semantic_errors/invalid_directive_values.cmp",
        SemanticError::InvalidDirectiveValue [ expected: "string" ],
        SemanticError::InvalidDirectiveValue [ expected: "string" ],
        SemanticError::InvalidDirectiveValue [ expected: "string" ],
        SemanticError::InvalidDirectiveValue [ expected: "number" ],
    );
}

#[test]
fn semantic_broken_directives() {
    assert_diag!(
        "samples/semantic_errors/broken_directives.cmp",
        SyntaxError::UnexpectedToken [ expected: "string" ],
        SyntaxError::UnexpectedToken [ expected: "string" ],
        SyntaxError::UnexpectedToken [ expected: "string" ],
        SyntaxError::UnexpectedToken [ expected: "number" ],
        SyntaxError::UnexpectedToken [ expected: "identifier" ],
    );
}

#[test]
fn semantic_item_already_defined() {
    assert_diag!(
        "samples/semantic_errors/item_already_defined.cmp",
        SemanticError::ItemDefinedMultipleTimes [ name: "name" ],
        SemanticError::ItemDefinedMultipleTimes [ name: "version" ],
        SemanticError::ItemDefinedMultipleTimes [ name: "access" ],
        SemanticError::ItemDefinedMultipleTimes [ name: "schema" ],
    );
}

#[test]
fn semantic_missing_directives() {
    const SAMPLE: &str = include_str!("samples/semantic_errors/missing_directives.cmp");
    const SAMPLE_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/",
        "samples/semantic_errors/missing_directives.cmp"
    );
    let errors = compile(SAMPLE).unwrap_err();
    let mut o = errors.clone();
    common::zeroize_errors(&mut o);
    creamy_xmlc::Diagnostics::from(errors).print(SAMPLE_PATH, SAMPLE);
    pretty_assertions::assert_eq!(
        o,
        vec![
            { SemanticError::MissingDirective { name: "name" }.into() },
            { SemanticError::MissingDirective { name: "version" }.into() },
            { SemanticError::MissingDirective { name: "access" }.into() },
            { SemanticError::MissingDirective { name: "schema" }.into() }
        ]
    );
}

#[test]
fn semantic_unknown_directives() {
    assert_diag!(
        "samples/semantic_errors/unknown_directives.cmp",
        SemanticError::UnknownDirective [],
        SemanticError::UnknownDirective [],
        SemanticError::UnknownDirective [],
    );
}

#[test]
fn semantic_invalid_version_format() {
    assert_diag!(
        "samples/semantic_errors/invalid_version_format.cmp",
        SemanticError::InvalidVersionFormat [],
    );
}

#[test]
fn semantic_invalid_access() {
    assert_diag!(
        "samples/semantic_errors/invalid_access.cmp",
        SemanticError::InvalidAccess [],
    );
}

/*
#[test]
fn missing_reference_in_struct() {
    let content = r#"
    <enum name="Identifier" repr="i16">
        <variant name="Error" value="-1"/>
        <variant name="Valid" value="0"/>
        <variant name="Invalid" value="1"/>
    </enum>

    <struct name="ToResolve">
        <field name="value" type="MissingType"/>
    </struct>
"#;
    assert_eq!(
        compile(&get_xml("0.0", content)),
        Err(vec![ProtocolError::CannotResolveTypeFieldNotFound {
            from: "ToResolve".to_string(),
            kind: "MissingType".to_string(),
        }])
    );
}

#[test]
fn self_reference_in_struct() {
    let content = r#"
    <struct name="ToResolve">
        <field name="value" type="ToResolve"/>
    </struct>
"#;
    assert_eq!(
        compile(&get_xml("0.0", content)),
        Err(vec![ProtocolError::SelfReference("ToResolve".to_string())])
    );
}

#[test]
fn self_reference_in_message() {
    let content = r#"
    <message name="ToResolve">
        <field name="value" type="ToResolve"/>
    </message>
"#;
    assert_eq!(
        compile(&get_xml("0.0", content)),
        Err(vec![ProtocolError::SelfReference("ToResolve".to_string())])
    );
}

#[test]
fn missing_reference_in_message() {
    let content = r#"
    <message name="ToResolve">
        <field name="value" type="MissingReference"/>
    </message>
"#;
    assert_eq!(
        compile(&get_xml("0.0", content)),
        Err(vec![ProtocolError::CannotResolveTypeFieldNotFound {
            from: "ToResolve".to_string(),
            kind: "MissingReference".to_string()
        }])
    );
}

#[test]
fn message_reference_in_message() {
    let content = r#"
    <message name="First">
        <field name="value" type="i128"/>
    </message>

    <message name="Second">
        <field name="value" type="First"/>
        <field name="code" type="Second"/>
    </message>
"#;
    assert_eq!(
        compile(&get_xml("0.0", content)),
        Err(vec![
            ProtocolError::MessageReference("Second".to_string()),
            //ProtocolError::SelfReference("Second".to_string())
        ])
    );
}
*/
//TODO: unique type names (structs + enums + messages)
//TODO: message reference in messages
//TODO: message reference in structs
//TODO: self reference in messages
//TODO: loop reference
//TODO: field name like struct name
//TODO: build dependency graph before resolving

//TODO: enum underlaying type
//TODO: missing protocol
//TODO: enum size
