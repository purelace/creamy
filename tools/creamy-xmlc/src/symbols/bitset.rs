use crate::{table::TypeId, utils::strpool::StringId};

#[derive(Debug, Clone, Copy)]
pub struct BitsetValueSymbol {
    pub ident: StringId,
    pub repr: TypeId,
    pub width: u8,
}

#[derive(Debug)]
pub struct BitsetSymbol {
    pub ident: StringId,
    pub values: Box<[BitsetValueSymbol]>,
}
