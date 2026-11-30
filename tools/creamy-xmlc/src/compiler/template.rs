use super::Context;
use crate::{
    MAX_PAYLOAD,
    symbols::{
        ArraySymbol, FieldMetadata, FieldSymbol, FieldType, IdentifierSymbol, SpecialType, T_U8_ID,
        TypeSymbol,
    },
    tokenizer::Span,
    utils::{Size, strpool::StringPoolIntern},
};

pub fn dst(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "dst".intern(&mut context.pool),
        },
        kind: FieldType::Special(SpecialType::SubscriberId),
        metadata: FieldMetadata::default(),
    }
}

pub fn protocol(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "protocol".intern(&mut context.pool),
        },
        kind: FieldType::Special(SpecialType::ProtocolId),
        metadata: FieldMetadata::default(),
    }
}

pub fn src(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "src".intern(&mut context.pool),
        },
        kind: FieldType::Special(SpecialType::SubscriberId),
        metadata: FieldMetadata::default(),
    }
}

pub fn kind(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "kind".intern(&mut context.pool),
        },
        kind: FieldType::Type(TypeSymbol {
            span: Span::default(),
            id: T_U8_ID,
        }),
        metadata: FieldMetadata::default(),
    }
}

pub fn message_header(context: &mut Context) -> [FieldSymbol; 4] {
    [dst(context), protocol(context), src(context), kind(context)]
}

pub fn stream_message_fields(context: &mut Context) -> Box<[FieldSymbol]> {
    Box::new([
        dst(context),
        protocol(context),
        src(context),
        kind(context),
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: IdentifierSymbol {
                span: Span::new(0, 0),
                value: "meta".intern(&mut context.pool),
            },
            kind: FieldType::Type(TypeSymbol {
                span: Span::default(),
                id: T_U8_ID,
            }),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            span: Span::default(),
            docs: Box::new([]),
            ident: IdentifierSymbol {
                span: Span::new(0, 0),
                value: "data".intern(&mut context.pool),
            },
            kind: FieldType::StaticArray(ArraySymbol {
                span: Span::default(),
                kind: T_U8_ID,
                len: Size::try_new(MAX_PAYLOAD - 1).expect("Unreachable!"),
            }),
            metadata: FieldMetadata::default(),
        },
    ])
}
