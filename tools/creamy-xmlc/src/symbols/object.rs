use crate::utils::strpool::StringId;

use super::FieldSymbol;

#[derive(Debug, Clone, Copy)]
pub enum ObjectMetadata {
    Builtin,
    HeapObject,
}

#[derive(Debug)]
pub struct ObjectSymbol {
    pub ident: StringId,
    pub fields: Box<[FieldSymbol]>,
    pub metadata: Vec<ObjectMetadata>,
}
