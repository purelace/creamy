use core::fmt::Display;

use super::{IdentifierSymbol, PrimitiveRepr};
use crate::tokenizer::Span;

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
    pub span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub value: Number,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumSymbol {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub repr: PrimitiveRepr,
    pub variants: Box<[VariantSymbol]>,
    pub builtin: bool,
}
