use std::num::NonZeroU64;

use creamy_xmlc::{
    Span,
    symbols::{
        ArraySymbol, FieldMetadata, FieldSymbol, FieldType, IdentifierSymbol, T_I16_ID, T_I128_ID,
        T_U8_ID, T_U32_ID, T_U64_ID, TypeSymbol,
    },
    utils::{
        Size,
        layout::{LayoutCalculator, LayoutItem, LayoutStep},
        strpool::StringId,
    },
};
use pretty_assertions::assert_eq;

fn ident(id: u16) -> IdentifierSymbol {
    IdentifierSymbol {
        span: Span::new(0, 0),
        value: StringId::new(id),
    }
}

#[test]
fn single_field() {
    let vec = [FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: ident(1),
        kind: FieldType::Type(TypeSymbol {
            span: Span::default(),
            id: T_U64_ID,
        }),
        metadata: FieldMetadata::default(),
    }];

    let steps = LayoutCalculator::new(None, vec.iter().cloned()).collect::<Vec<_>>();

    assert_eq!(
        steps,
        [(
            LayoutItem::Field(vec[0].clone()),
            LayoutStep {
                size: 8,
                align: 8,
                padding: None,
                offset: 0
            }
        ),]
    );
}

/*
#[repr(C)]
struct Test {
    header: [u8; 4],
    a: [i16; 2],
    b: u8,
    _pad: [u8; 3],
    c: u32,
    d: i128,
    e: u8,
    _pad1: [u8; 15],
}
*/
#[test]
#[allow(clippy::too_many_lines)]
fn validate() {
    let vec = [
        /* HEADER */
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(10),
            kind: FieldType::StaticArray(ArraySymbol {
                span: Span::default(),
                kind: T_U8_ID,
                len: Size::B4,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(1),
            kind: FieldType::StaticArray(ArraySymbol {
                span: Span::default(),
                kind: T_I16_ID,
                len: Size::B2,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(2),
            kind: FieldType::Type(TypeSymbol {
                span: Span::default(),
                id: T_U8_ID,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(3),
            kind: FieldType::Type(TypeSymbol {
                span: Span::default(),
                id: T_U32_ID,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(4),
            kind: FieldType::Type(TypeSymbol {
                span: Span::default(),
                id: T_I128_ID,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: ident(5),
            kind: FieldType::Type(TypeSymbol {
                span: Span::default(),
                id: T_U8_ID,
            }),
            metadata: FieldMetadata::default(),
        },
    ];

    let steps = LayoutCalculator::new(None, vec.iter().cloned())
        .skip(1)
        .collect::<Vec<_>>();

    assert_eq!(
        steps,
        [
            (
                // a: [i16; 2],
                LayoutItem::Field(vec[1].clone()),
                LayoutStep {
                    size: 4,
                    align: 2,
                    padding: None,
                    offset: 4
                }
            ),
            (
                // b: u8,
                LayoutItem::Field(vec[2].clone()),
                LayoutStep {
                    size: 1,
                    align: 1,
                    padding: None,
                    offset: 8
                }
            ),
            (
                // _pad: [u8; 3],
                LayoutItem::Padding {
                    index: 0,
                    size: Size::try_new(3).unwrap(),
                },
                LayoutStep {
                    size: 3,
                    align: 1,
                    padding: None,
                    offset: 9
                }
            ),
            (
                // c: u32,
                LayoutItem::Field(vec[3].clone()),
                LayoutStep {
                    size: 4,
                    align: 4,
                    padding: NonZeroU64::new(3),
                    offset: 12
                }
            ),
            (
                // d: i128,
                LayoutItem::Field(vec[4].clone()),
                LayoutStep {
                    size: 16,
                    align: 16,
                    padding: None,
                    offset: 16
                }
            ),
            (
                // e: u8,
                LayoutItem::Field(vec[5].clone()),
                LayoutStep {
                    size: 1,
                    align: 1,
                    padding: None,
                    offset: 32
                }
            ),
            (
                // _pad1: [u8; 15],
                LayoutItem::Padding {
                    index: 1,
                    size: Size::try_new(15).unwrap()
                },
                LayoutStep {
                    size: 15,
                    align: 1,
                    padding: None,
                    offset: 33
                }
            ),
        ]
    );
}
