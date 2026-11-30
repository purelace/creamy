use core::fmt::Debug;

use creamy_binary::BinWrite;
use hashbrown::HashMap;
use strum::EnumCount;

use crate::{
    Span,
    error::Fallback,
    symbols::{NumericSymbol, T_U8_ID, Type, U8_META, U16_META, U32_META, U64_META, U128_META},
    utils::{Align, Size, strpool::StringId},
};

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeMeta {
    align: Align,
    size: Size,
}

impl Fallback for TypeMeta {
    fn fallback() -> Self {
        Self::new(Size::B1, Align::B1)
    }
}

impl TypeMeta {
    /// * Size:  1 byte
    /// * Align: 1 byte
    pub const S1B_A1B: Self = TypeMeta::new(Size::B1, Align::B1);

    /// * Size:  2 byte
    /// * Align: 2 byte
    pub const S2B_A2B: Self = TypeMeta::new(Size::B2, Align::B2);

    /// * Size:  4 byte
    /// * Align: 4 byte
    pub const S4B_A4B: Self = TypeMeta::new(Size::B4, Align::B4);

    /// * Size:  8 byte
    /// * Align: 8 byte
    pub const S8B_A8B: Self = TypeMeta::new(Size::B8, Align::B8);

    /// * Size:  16 byte
    /// * Align: 16 byte
    pub const S16B_A16B: Self = TypeMeta::new(Size::B16, Align::B16);

    pub(crate) const fn new(size: Size, align: Align) -> Self {
        Self { align, size }
    }

    #[must_use]
    pub const fn size(self) -> Size {
        self.size
    }

    #[must_use]
    pub const fn align(self) -> Align {
        self.align
    }
}

#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId {
    index: u16,
    meta: TypeMeta,
}

impl TypeId {
    #[cfg_attr(coverage_nightly, coverage(off))]
    pub(crate) const fn new(id: StringId, meta: TypeMeta) -> Self {
        TypeId {
            index: id.value(),
            meta,
        }
    }

    #[must_use]
    pub const fn size(self) -> Size {
        self.meta.size()
    }

    #[must_use]
    pub const fn align(self) -> Align {
        self.meta.align()
    }

    #[must_use]
    pub const fn meta(self) -> TypeMeta {
        self.meta
    }
}

impl Fallback for TypeId {
    fn fallback() -> Self {
        T_U8_ID
    }
}

pub struct SymbolTable {
    types: Vec<Type>,
    //Fix 'same Id's but different types'
    inner: HashMap<StringId, TypeId>,
}

impl SymbolTable {
    #[must_use]
    pub fn new(types: u16) -> Self {
        let types = types as usize + NumericSymbol::COUNT;

        let mut instance = Self {
            types: Vec::with_capacity(types),
            inner: HashMap::new(),
        };

        instance.register_type(U8_META, Type::Numeric((NumericSymbol::U8, Span::default())));
        instance.register_type(
            U16_META,
            Type::Numeric((NumericSymbol::U16, Span::default())),
        );
        instance.register_type(
            U32_META,
            Type::Numeric((NumericSymbol::U32, Span::default())),
        );
        instance.register_type(
            U64_META,
            Type::Numeric((NumericSymbol::U64, Span::default())),
        );
        instance.register_type(
            U128_META,
            Type::Numeric((NumericSymbol::U128, Span::default())),
        );

        instance.register_type(U8_META, Type::Numeric((NumericSymbol::I8, Span::default())));
        instance.register_type(
            U16_META,
            Type::Numeric((NumericSymbol::I16, Span::default())),
        );
        instance.register_type(
            U32_META,
            Type::Numeric((NumericSymbol::I32, Span::default())),
        );
        instance.register_type(
            U64_META,
            Type::Numeric((NumericSymbol::I64, Span::default())),
        );
        instance.register_type(
            U128_META,
            Type::Numeric((NumericSymbol::I128, Span::default())),
        );

        instance.register_type(
            U32_META,
            Type::Numeric((NumericSymbol::F32, Span::default())),
        );
        instance.register_type(
            U64_META,
            Type::Numeric((NumericSymbol::F64, Span::default())),
        );

        instance
    }

    #[must_use]
    pub fn get_type(&self, id: TypeId) -> &Type {
        &self.types[id.index as usize]
    }

    #[must_use]
    pub fn get_type_by_name(&self, name: StringId) -> Option<TypeId> {
        self.inner.get(&name).copied()
    }

    pub fn register_type(&mut self, meta: TypeMeta, symbol: Type) -> TypeId {
        let index = u16::try_from(self.types.len()).expect("too many types");
        let ident = symbol.ident();
        self.types.push(symbol);
        let id = TypeId { index, meta };
        self.inner.insert(ident.value, id);
        id
    }

    #[must_use]
    pub fn contains_name(&self, name: StringId) -> bool {
        self.inner.contains_key(&name)
    }

    #[must_use]
    pub fn finish(self) -> FinishedSymbolTable {
        //debug_assert_eq!(self.types.capacity(), self.types.len(), "{:#?}", self.types);
        FinishedSymbolTable {
            types: self.types.into_boxed_slice(),
        }
    }
}

#[derive(Debug)]
pub struct FinishedSymbolTable {
    types: Box<[Type]>,
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl FinishedSymbolTable {
    #[must_use]
    pub const fn type_count(&self) -> usize {
        self.types.len()
    }

    #[must_use]
    pub const fn types(&self) -> &[Type] {
        &self.types
    }

    #[must_use]
    pub const fn get_type(&self, id: TypeId) -> &Type {
        &self.types[id.index as usize]
    }

    #[must_use]
    pub const fn name_of_type(&self, id: TypeId) -> StringId {
        self.get_type(id).ident().value
    }
}
