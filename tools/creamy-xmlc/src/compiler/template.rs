use super::Context;
use crate::{
    symbols::{
        FieldMetadata, FieldSymbol, FieldType, IdentifierSymbol, SpecialType, T_U8_ID, TypeSymbol,
    },
    tokenizer::Span,
    utils::strpool::StringPoolIntern,
};

pub fn destination(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "destination".intern(&mut context.pool),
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

pub fn sender(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        span: Span::default(),
        docs: Box::new([]),
        ident: IdentifierSymbol {
            span: Span::new(0, 0),
            value: "sender".intern(&mut context.pool),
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

pub fn frame_header(context: &mut Context) -> [FieldSymbol; 4] {
    [
        destination(context),
        protocol(context),
        sender(context),
        kind(context),
    ]
}
