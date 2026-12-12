use creamy_binary::ReadError;

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("{0}")]
    Wasmtime(#[from] wasmtime::Error),

    #[error("export `{0}` not found")]
    ExportNotFound(&'static str),

    #[error("incorrect value type of `{export}`. Expected: {expected}")]
    IncorrectValueType {
        export: &'static str,
        expected: &'static str,
    },

    #[error("{0}")]
    Reader(#[from] ReadError<!>),
}
