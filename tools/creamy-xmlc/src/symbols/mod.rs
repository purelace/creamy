#![cfg_attr(coverage_nightly, coverage(off))]

mod enumeration;
mod field;
mod flags;
mod message;
mod numeric;
mod repr;

use creamy_binary::BinWrite;
pub use enumeration::{EnumSymbol, Number, VariantSymbol};
pub use field::*;
pub use flags::*;
pub use message::*;
pub use numeric::*;
pub use repr::PrimitiveRepr;

use crate::{
    Span,
    table::TypeId,
    utils::{Size, strpool::StringId},
};

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentifierSymbol {
    pub span: Span,
    pub value: StringId,
}

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArraySymbol {
    pub span: Span,
    pub kind: TypeId,
    pub len: Size,
}

impl ArraySymbol {
    #[must_use]
    pub const fn total_size(&self) -> u64 {
        let kind_size = self.kind.size().value();
        let array_len = self.len.value();
        kind_size * array_len
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct StructMetadata {
    pub builtin: bool,
    pub heap_ref: bool,
}

#[derive(Debug)]
pub enum StructType {
    Simple,
    Complex { view: TypeId },
}

#[derive(Debug)]
pub struct StructSymbol {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub fields: Box<[FieldSymbol]>,
    pub metadata: StructMetadata,
    pub kind: StructType,
}

#[derive(Debug)]
pub struct StructViewSymbol {
    pub ident: StringId,
    pub fields: Box<[FieldSymbol]>,
}

#[derive(Debug)]
pub struct ArrayFieldSymbol {
    pub ident: IdentifierSymbol,
    pub kind: TypeId,
    pub len: StringId,
}

#[derive(Debug)]
pub enum Type {
    Numeric((NumericSymbol, Span)),
    Flags(FlagsSymbol),
    Enum(EnumSymbol),
    Struct(StructSymbol),
    StructView(StructViewSymbol),
    Placeholder(IdentifierSymbol),
}

impl Type {
    #[must_use]
    pub const fn ident(&self) -> IdentifierSymbol {
        match self {
            Type::Numeric((s, span)) => IdentifierSymbol {
                span: *span,
                value: s.name(),
            },
            Type::Flags(s) => s.ident,
            Type::Enum(s) => s.ident,
            Type::Struct(s) => s.ident,
            Type::StructView(s) => IdentifierSymbol {
                span: Span::new(0, 0),
                value: s.ident,
            },
            Type::Placeholder(s) => *s,
        }
    }
}
