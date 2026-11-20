use super::FieldSymbol;
use crate::utils::strpool::StringId;

#[derive(Default, Debug, Clone, Copy)]
pub struct ObjectMetadata {
    pub builtin: bool,
    pub heap_ref: bool,
}

#[derive(Debug)]
pub struct ObjectSymbol {
    pub ident: StringId,
    pub fields: Box<[FieldSymbol]>,
    pub metadata: ObjectMetadata,
}
