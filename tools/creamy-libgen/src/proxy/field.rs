use creamy_xmlc::{
    symbols::{
        FieldMetadata, FieldSymbol, FieldType, SpecialType, get_builtin_type_name, is_builtin_type,
    },
    table::{FinishedSymbolTable, TypeId},
    utils::strpool::{StringPool, StringPoolResolver},
};

use crate::{Path, SymbolIterator, utils::AbsolutePath};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnrichedFieldType {
    Type { name: Path, id: TypeId },
    StaticArray { kind: Path, len: u64, id: TypeId },
    Special(SpecialType),
    HeapArray { kind: Path, id: TypeId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrichedFieldSymbol<'s> {
    pub docs: Box<[String]>,
    pub name: &'s str,
    pub kind: EnrichedFieldType,
    pub metadata: FieldMetadata,
}

#[derive(Clone)]
pub struct FieldList<'s, I: Iterator<Item = FieldSymbol> + Clone> {
    module_path: AbsolutePath,
    tt: &'s FinishedSymbolTable,
    pool: &'s StringPool,
    fields: I,
}

impl<I: Iterator<Item = FieldSymbol> + Clone> FieldList<'_, I> {
    fn get_path(&self, id: TypeId) -> Path {
        if is_builtin_type(id) {
            let name = get_builtin_type_name(id).resolve(self.pool);
            Path::from_global(name)
        } else {
            let component = self.tt.get_type(id).ident().value.resolve(self.pool);
            Path::from_absolute(self.module_path.push(component))
        }
    }

    fn get_field_kind(&self, kind: FieldType) -> EnrichedFieldType {
        match kind {
            FieldType::Type(s) => EnrichedFieldType::Type {
                name: self.get_path(s.id),
                id: s.id,
            },
            FieldType::StaticArray(s) => EnrichedFieldType::StaticArray {
                kind: self.get_path(s.kind),
                len: s.len.value(),
                id: s.kind,
            },
            FieldType::HeapArray(s) => EnrichedFieldType::HeapArray {
                kind: self.get_path(s.kind),
                id: s.kind,
            },
            FieldType::Special(s) => EnrichedFieldType::Special(s),
        }
    }
}

impl<'s, I: Iterator<Item = FieldSymbol> + Clone> FieldList<'s, I> {
    #[must_use]
    pub const fn new(
        module_path: AbsolutePath,
        pool: &'s StringPool,
        tt: &'s FinishedSymbolTable,
        fields: I,
    ) -> Self {
        Self {
            module_path,
            tt,
            pool,
            fields,
        }
    }
}

impl<'s, I: Iterator<Item = FieldSymbol> + Clone> Iterator for FieldList<'s, I> {
    type Item = EnrichedFieldSymbol<'s>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(field) = self.fields.next() {
            Some(EnrichedFieldSymbol {
                docs: field.docs,
                name: field.ident.value.resolve(self.pool),
                kind: self.get_field_kind(field.kind),
                metadata: field.metadata,
            })
        } else {
            None
        }
    }
}

impl<'s, I: Iterator<Item = FieldSymbol> + Clone> SymbolIterator<EnrichedFieldSymbol<'s>>
    for FieldList<'s, I>
{
}
