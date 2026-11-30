#![cfg_attr(coverage_nightly, coverage(off))]

use creamy_binary::BinWrite;

use super::{ArraySymbol, HeapArraySymbol, IdentifierSymbol, T_U8_ID, T_U32_ID};
use crate::{table::TypeId, tokenizer::Span};

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SpecialType {
    SubscriberId = 0,
    ProtocolId = 1,
    Array = 2,
}

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeSymbol {
    pub span: Span,
    pub id: TypeId,
}

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FieldType {
    Type(TypeSymbol) = 0,
    StaticArray(ArraySymbol) = 1,
    HeapArray(HeapArraySymbol) = 2,
    Special(SpecialType) = 3,
}

impl FieldType {
    #[must_use]
    pub const fn span(&self) -> Option<Span> {
        match self {
            FieldType::Type(s) => Some(s.span),
            FieldType::StaticArray(s) => Some(s.span),
            FieldType::HeapArray(s) => Some(s.type_span),
            FieldType::Special(_) => None,
        }
    }
}

#[derive(BinWrite, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldMetadata {
    pub padding: bool,
    pub heap_ref: bool,
}

#[derive(BinWrite, Debug, Clone, PartialEq, Eq)]
pub struct FieldSymbol {
    pub span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub kind: FieldType,
    pub metadata: FieldMetadata,
}

impl FieldSymbol {
    #[must_use]
    pub const fn type_id(&self) -> TypeId {
        match self.kind {
            FieldType::Type(s) => s.id,
            FieldType::StaticArray(s) => s.kind,
            FieldType::HeapArray(s) => s.kind,
            FieldType::Special(SpecialType::ProtocolId | SpecialType::SubscriberId) => T_U8_ID,
            FieldType::Special(SpecialType::Array) => T_U32_ID,
        }
    }

    #[must_use]
    pub const fn align(&self) -> u64 {
        match self.kind {
            FieldType::Type(s) => s.id.align().size(),
            FieldType::StaticArray(s) => s.kind.align().size(),
            FieldType::HeapArray(s) => s.align(),
            FieldType::Special(SpecialType::ProtocolId | SpecialType::SubscriberId) => 1,
            FieldType::Special(SpecialType::Array) => 4,
        }
    }

    #[must_use]
    pub const fn size(&self) -> u64 {
        match self.kind {
            FieldType::Type(s) => s.id.size().value(),
            FieldType::StaticArray(s) => s.total_size(),
            FieldType::HeapArray(s) => s.size(),
            FieldType::Special(SpecialType::ProtocolId | SpecialType::SubscriberId) => 1,
            FieldType::Special(SpecialType::Array) => 4,
        }
    }
}
