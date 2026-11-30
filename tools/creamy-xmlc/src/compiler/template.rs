use super::Context;
use crate::{
    MAX_PAYLOAD,
    symbols::{ArraySymbol, FieldMetadata, FieldSymbol, FieldType, SpecialType, T_U8_ID},
    utils::{Size, strpool::StringPoolIntern},
};

pub fn dst(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        docs: Box::new([]),
        ident: "dst".intern(&mut context.pool),
        kind: FieldType::Special(SpecialType::SubscriberId),
        metadata: FieldMetadata::default(),
    }
}

pub fn protocol(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        docs: Box::new([]),
        ident: "protocol".intern(&mut context.pool),
        kind: FieldType::Special(SpecialType::ProtocolId),
        metadata: FieldMetadata::default(),
    }
}

pub fn src(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        docs: Box::new([]),
        ident: "src".intern(&mut context.pool),
        kind: FieldType::Special(SpecialType::SubscriberId),
        metadata: FieldMetadata::default(),
    }
}

pub fn kind(context: &mut Context) -> FieldSymbol {
    FieldSymbol {
        docs: Box::new([]),
        ident: "kind".intern(&mut context.pool),
        kind: FieldType::Type(T_U8_ID),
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
            docs: Box::new([]),
            ident: "meta".intern(&mut context.pool),
            kind: FieldType::Type(T_U8_ID),
            metadata: FieldMetadata::default(),
        },
        FieldSymbol {
            docs: Box::new([]),
            ident: "data".intern(&mut context.pool),
            kind: FieldType::StaticArray(ArraySymbol {
                kind: T_U8_ID,
                len: Size::try_new(MAX_PAYLOAD - 1).expect("Unreachable!"),
            }),
            metadata: FieldMetadata::default(),
        },
    ])
}
