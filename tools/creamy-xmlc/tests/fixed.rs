use creamy_xmlc::{
    CompilationResult, SemanticModel,
    symbols::{
        FieldMetadata, FieldSymbol, FieldType, IdentifierSymbol, T_U64_ID, Type, TypeSymbol,
    },
};
use pretty_assertions::assert_eq;

const SAMPLE: &str = include_str!("samples/fixed/invalid_field_range.cmp");
const SAMPLE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/samples/fixed/invalid_field_range.cmp"
);

#[test]
fn invalid_field_range() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }

    let types = model.types();
    let ty = types
        .iter()
        .find(|t| t.ident().value == model.pool().get_id("SpanId"))
        .expect("Type 'SpanId' not found");

    let Type::Struct(s) = ty else {
        panic!("'SpanId' is not a struct ");
    };

    let fields = s.fields.to_vec();

    assert_eq!(
        fields,
        [FieldSymbol {
            span: fields[0].span,
            docs: Box::new([]),
            ident: IdentifierSymbol {
                span: fields[0].ident.span,
                value: model.pool().get_id("value"),
            },
            kind: FieldType::Type(TypeSymbol {
                span: fields[0].kind.span().unwrap(),
                id: T_U64_ID
            }),
            metadata: FieldMetadata::default(),
        }],
    );
}
