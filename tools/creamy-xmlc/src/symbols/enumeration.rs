use core::fmt::Display;

use super::PrimitiveRepr;
use crate::{table::TypeMeta, utils::strpool::StringId};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Number {
    Signed(i64),
    Unsigned(u64),
}

impl Display for Number {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Number::Signed(s) => write!(f, "{s}"),
            Number::Unsigned(u) => write!(f, "{u}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantSymbol {
    pub docs: Box<[String]>,
    pub ident: StringId,
    pub value: Number,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumSymbol {
    pub docs: Box<[String]>,
    pub ident: StringId,
    pub repr: PrimitiveRepr,
    pub variants: Box<[VariantSymbol]>,
    pub builtin: bool,
}

impl EnumSymbol {
    pub fn meta(&self) -> TypeMeta {
        let ty = self.repr.as_numberic_symbol();
        TypeMeta::new(ty.size(), ty.align())
    }
}
