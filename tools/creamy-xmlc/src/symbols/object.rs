use super::FieldSymbol;
use crate::{table::TypeId, utils::strpool::StringId};

#[derive(Default, Debug, Clone, Copy)]
pub struct ObjectMetadata {
    pub builtin: bool,
    pub heap_ref: bool,
}

#[derive(Debug)]
pub struct ObjectSymbol {
    pub ident: StringId,
    pub metadata: ObjectMetadata,
    pub fields: Box<[FieldSymbol]>,
    pub lightweight: TypeId,
}

#[derive(Debug)]
pub struct LightweightObjectSymbol {
    pub ident: StringId,
    pub fields: Box<[FieldSymbol]>,
}
