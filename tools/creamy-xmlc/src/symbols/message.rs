#![cfg_attr(coverage_nightly, coverage(off))]

use creamy_binary::BinWrite;

use super::{FieldSymbol, IdentifierSymbol};
use crate::{
    error::Fallback,
    table::TypeId,
    tokenizer::Span,
    utils::{Direction, strpool::StringId},
};

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapArraySymbol {
    pub keyword_span: Span,
    pub type_span: Span,
    pub kind: TypeId,
}

impl HeapArraySymbol {
    const ARRAY_LENGTH_FIELD: u64 = 4;

    #[must_use]
    pub const fn align(&self) -> u64 {
        Self::ARRAY_LENGTH_FIELD
    }

    #[must_use]
    pub const fn size(&self) -> u64 {
        Self::ARRAY_LENGTH_FIELD
    }
}

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ApiStatus {
    Stable = 0,
    Extension = 1,
    Experimental = 2,
}

impl Fallback for ApiStatus {
    fn fallback() -> Self {
        ApiStatus::Stable
    }
}

#[derive(BinWrite, Debug, Clone, Copy)]
#[repr(u8)]
pub enum LayoutEntry {
    ArrayLength { name: StringId } = 0,
    ArrayWrite { name: StringId } = 1,
    Slice { to: u64, kind: TypeId } = 2,
    LastSlice { to: u64 } = 3,
}

#[derive(BinWrite, Default, Debug, Clone)]
pub struct SerializationLayout {
    items: Vec<LayoutEntry>,
}

impl SerializationLayout {
    #[must_use]
    pub const fn items(&self) -> &[LayoutEntry] {
        self.items.as_slice()
    }

    pub fn push(&mut self, layout: LayoutEntry) {
        self.items.push(layout);
    }
}

#[derive(BinWrite, Default, Debug, Clone, Copy)]
pub struct StreamMetadata {
    pub heap_ref: bool,
}

#[derive(BinWrite, Debug, Clone)]
#[repr(u8)]
pub enum MessageSymbolType {
    Single = 0,
    Stream {
        serialization_layout: SerializationLayout,
        content: Box<[FieldSymbol]>,
        metadata: StreamMetadata,
        view: StreamView,
    } = 1,
}

#[derive(BinWrite, Debug)]
pub struct MessageSymbol {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub fields: Box<[FieldSymbol]>,
    pub direction: Direction,
    pub kind: u8,
    pub api: ApiStatus,
    pub message_type: MessageSymbolType,
}

#[derive(BinWrite, Debug, Clone)]
pub struct StreamView {
    pub ident: StringId,
    pub fields: Box<[FieldSymbol]>,
}
