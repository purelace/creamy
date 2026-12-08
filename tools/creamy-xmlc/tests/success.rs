use creamy_xmlc::{CompilationResult, SemanticModel, utils::strpool::StringPoolResolver};
use semver::Version;

const SAMPLE: &str = include_str!("samples/success.cmp");
const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples/success.cmp");

#[test]
fn success_path() {
    let CompilationResult { model, diagnostics } = SemanticModel::compile(SAMPLE);
    if diagnostics.has_errors() {
        diagnostics.print(SAMPLE, SAMPLE_PATH);
        panic!();
    }
    assert_eq!(model.name(), "test");
    assert_eq!(model.version(), &Version::new(0, 0, 1));
    assert_eq!(model.table().type_count(), 21); //Builtin (13) + Custom (8)
    let first = &model.table().types()[13];
    assert_eq!(first.ident().value.resolve(model.pool()), "TypeOptions");

    let second = &model.table().types()[14];
    assert_eq!(second.ident().value.resolve(model.pool()), "LogType");
}
