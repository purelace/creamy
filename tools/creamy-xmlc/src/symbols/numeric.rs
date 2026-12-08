#![cfg_attr(coverage_nightly, coverage(off))]
use core::num::NonZeroU8;

use strum::EnumCount;

use crate::{
    table::{TypeId, TypeMeta},
    utils::{Align, Size, strpool::StringId},
};

pub const U8_ID: StringId = StringId::new(0);
pub const U16_ID: StringId = StringId::new(1);
pub const U32_ID: StringId = StringId::new(2);
pub const U64_ID: StringId = StringId::new(3);
pub const U128_ID: StringId = StringId::new(4);

pub const I8_ID: StringId = StringId::new(5);
pub const I16_ID: StringId = StringId::new(6);
pub const I32_ID: StringId = StringId::new(7);
pub const I64_ID: StringId = StringId::new(8);
pub const I128_ID: StringId = StringId::new(9);

pub const F32_ID: StringId = StringId::new(10);
pub const F64_ID: StringId = StringId::new(11);

pub const BOOL_ID: StringId = StringId::new(12);

pub const BUILTIN_PROTOCOL: NonZeroU8 = NonZeroU8::new(1).unwrap();
pub const U8_META: TypeMeta = TypeMeta::new(Size::B1, Align::B1);
pub const U16_META: TypeMeta = TypeMeta::new(Size::B2, Align::B2);
pub const U32_META: TypeMeta = TypeMeta::new(Size::B4, Align::B4);
pub const U64_META: TypeMeta = TypeMeta::new(Size::B8, Align::B8);
pub const U128_META: TypeMeta = TypeMeta::new(Size::B16, Align::B16);

pub const T_U8_ID: TypeId = TypeId::new(StringId::new(0), U8_META);
pub const T_U16_ID: TypeId = TypeId::new(StringId::new(1), U16_META);
pub const T_U32_ID: TypeId = TypeId::new(StringId::new(2), U32_META);
pub const T_U64_ID: TypeId = TypeId::new(StringId::new(3), U64_META);
pub const T_U128_ID: TypeId = TypeId::new(StringId::new(4), U128_META);

pub const T_I8_ID: TypeId = TypeId::new(StringId::new(5), U8_META);
pub const T_I16_ID: TypeId = TypeId::new(StringId::new(6), U16_META);
pub const T_I32_ID: TypeId = TypeId::new(StringId::new(7), U32_META);
pub const T_I64_ID: TypeId = TypeId::new(StringId::new(8), U64_META);
pub const T_I128_ID: TypeId = TypeId::new(StringId::new(9), U128_META);

pub const T_F32_ID: TypeId = TypeId::new(StringId::new(10), U32_META);
pub const T_F64_ID: TypeId = TypeId::new(StringId::new(11), U64_META);
pub const T_BOOL_ID: TypeId = TypeId::new(BOOL_ID, U8_META);

#[must_use]
pub const fn is_builtin_type(ty: TypeId) -> bool {
    matches!(
        ty,
        T_U8_ID
            | T_U16_ID
            | T_U32_ID
            | T_U64_ID
            | T_U128_ID
            | T_I8_ID
            | T_I16_ID
            | T_I32_ID
            | T_I64_ID
            | T_I128_ID
            | T_F32_ID
            | T_F64_ID
            | T_BOOL_ID
    )
}

/// # Panics
///
/// Panics if a specified type is not a built-in type.
#[must_use]
pub const fn get_builtin_type_name(ty: TypeId) -> StringId {
    match ty {
        T_U8_ID => U8_ID,
        T_U16_ID => U16_ID,
        T_U32_ID => U32_ID,
        T_U64_ID => U64_ID,
        T_U128_ID => U128_ID,
        T_I8_ID => I8_ID,
        T_I16_ID => I16_ID,
        T_I32_ID => I32_ID,
        T_I64_ID => I64_ID,
        T_I128_ID => I128_ID,
        T_F32_ID => F32_ID,
        T_F64_ID => F64_ID,
        T_BOOL_ID => BOOL_ID,
        _ => panic!("not a builtin type"),
    }
}

#[derive(EnumCount, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericSymbol {
    U8,
    U16,
    U32,
    U64,
    U128,
    I8,
    I16,
    I32,
    I64,
    I128,
    F32,
    F64,
    Bool,
}

impl NumericSymbol {
    #[must_use]
    pub const fn name(&self) -> StringId {
        match self {
            NumericSymbol::U8 => U8_ID,
            NumericSymbol::U16 => U16_ID,
            NumericSymbol::U32 => U32_ID,
            NumericSymbol::U64 => U64_ID,
            NumericSymbol::U128 => U128_ID,
            NumericSymbol::I8 => I8_ID,
            NumericSymbol::I16 => I16_ID,
            NumericSymbol::I32 => I32_ID,
            NumericSymbol::I64 => I64_ID,
            NumericSymbol::I128 => I128_ID,
            NumericSymbol::F32 => F32_ID,
            NumericSymbol::F64 => F64_ID,
            NumericSymbol::Bool => BOOL_ID,
        }
    }

    #[must_use]
    pub const fn size(&self) -> Size {
        match self {
            NumericSymbol::Bool | NumericSymbol::U8 | NumericSymbol::I8 => Size::B1,
            NumericSymbol::U16 | NumericSymbol::I16 => Size::B2,
            NumericSymbol::U32 | NumericSymbol::I32 | NumericSymbol::F32 => Size::B4,
            NumericSymbol::U64 | NumericSymbol::I64 | NumericSymbol::F64 => Size::B8,
            NumericSymbol::U128 | NumericSymbol::I128 => Size::B16,
        }
    }

    #[must_use]
    pub const fn align(&self) -> Align {
        match self {
            NumericSymbol::Bool | NumericSymbol::U8 | NumericSymbol::I8 => Align::B1,
            NumericSymbol::U16 | NumericSymbol::I16 => Align::B2,
            NumericSymbol::U32 | NumericSymbol::I32 | NumericSymbol::F32 => Align::B4,
            NumericSymbol::U64 | NumericSymbol::I64 | NumericSymbol::F64 => Align::B8,
            NumericSymbol::U128 | NumericSymbol::I128 => Align::B16,
        }
    }
}
