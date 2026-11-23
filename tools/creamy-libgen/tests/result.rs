#![allow(clippy::too_many_lines)]

use std::{borrow::Cow, fs::File, io::Write};

use creamy_libgen::{
    AbsolutePath, Message,
    prelude::*,
    proxy::{
        EnrichedLightweightObjectSymbol, EnrichedMessageSymbol, EnrichedObjectSymbol, MessageType,
    },
};
use creamy_xmlc::symbols::{FieldMetadata, Number};
use pretty_assertions::assert_eq;
use tempfile::TempDir;

fn header_field<'s>(
    name: impl Into<Cow<'s, str>>,
    kind: EnrichedFieldType,
) -> EnrichedFieldSymbol<'s> {
    EnrichedFieldSymbol {
        name: name.into(),
        kind,
        metadata: FieldMetadata::default(),
    }
}

fn assert_message<'s, F, C>(symbol: EnrichedMessageSymbol<'s, F, C>)
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
    C: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    assert_eq!(symbol.name, "SetPermissions");
    assert_eq!(symbol.protocol, 2);
    assert_eq!(symbol.kind, 1);
    assert_eq!(symbol.dispatch_value, 2u32 << 16 | 1u32);
    assert_eq!(
        symbol.fields.collect::<Vec<_>>(),
        [
            header_field("dst", EnrichedFieldType::Special(SpecialType::SubscriberId)),
            header_field(
                "protocol",
                EnrichedFieldType::Special(SpecialType::ProtocolId)
            ),
            header_field("src", EnrichedFieldType::Special(SpecialType::SubscriberId)),
            header_field(
                "kind",
                EnrichedFieldType::Type {
                    name: Path::from_global("u8"),
                }
            ),
            EnrichedFieldSymbol {
                name: "permissions".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "Permissions"]))
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                name: "__padding0".into(),
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 1,
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
            EnrichedFieldSymbol {
                name: "class".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_global("u16"),
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                name: "__padding1".into(),
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 24,
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
        ]
    );
}

fn assert_stream<'s, F, C>(symbol: EnrichedMessageSymbol<'s, F, C>)
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
    C: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let MessageType::Stream {
        _phantom,
        content,
        lightweight,
        ..
    } = symbol.message_type
    else {
        unreachable!();
    };

    assert_eq!(symbol.name, "Log");
    assert_eq!(symbol.protocol, 2);
    assert_eq!(symbol.kind, 0);
    assert_eq!(symbol.dispatch_value, 2u32 << 16);
    assert_eq!(
        symbol.fields.collect::<Vec<_>>(),
        [
            header_field("dst", EnrichedFieldType::Special(SpecialType::SubscriberId)),
            header_field(
                "protocol",
                EnrichedFieldType::Special(SpecialType::ProtocolId)
            ),
            header_field("src", EnrichedFieldType::Special(SpecialType::SubscriberId)),
            header_field(
                "kind",
                EnrichedFieldType::Type {
                    name: Path::from_global("u8")
                }
            ),
            EnrichedFieldSymbol {
                name: "meta".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_global("u8")
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                name: "data".into(),
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 27
                },
                metadata: FieldMetadata::default(),
            }
        ]
    );

    assert_eq!(
        content.collect::<Vec<_>>(),
        [
            EnrichedFieldSymbol {
                name: "level".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "Level"])),
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                name: "content".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "String"]))
                },
                metadata: FieldMetadata {
                    padding: false,
                    heap_ref: true
                },
            }
        ]
    );

    let xd = lightweight.fields.collect::<Vec<_>>();
    assert_eq!(
        xd,
        //lightweight.fields.collect::<Vec<_>>(),
        [
            EnrichedFieldSymbol {
                name: "level".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "Level"])),
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                name: "__padding0".into(),
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 3
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
            EnrichedFieldSymbol {
                name: "content".into(),
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter([
                        "system",
                        "StringLightweight"
                    ]))
                },
                metadata: FieldMetadata {
                    padding: false,
                    heap_ref: true
                },
            }
        ]
    );
}

struct Mock;
impl<'s> CodeGenerator<'s> for Mock {
    fn start_protocol(&mut self, _: &'s str, _: Option<u8>) {}

    fn generate_message<F, C>(&mut self, symbol: EnrichedMessageSymbol<'s, F, C>)
    where
        F: SymbolIterator<EnrichedFieldSymbol<'s>>,
        C: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        if symbol.name == "Log" {
            assert_stream(symbol);
        } else {
            assert_message(symbol);
        }
    }

    /*
        fn generate_stream_message<F, C>(&mut self, symbol: EnrichedStreamMessageSymbol<'s, F, C>)
        where
            F: SymbolIterator<EnrichedFieldSymbol<'s>>,
            C: SymbolIterator<EnrichedFieldSymbol<'s>>,
        {

        }
    */
    fn generate_bitset<I>(&mut self, bitset: EnrichedBitsetSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedBitsetValueSymbol<'s>>,
    {
        assert_eq!(bitset.name, "TypeMeta");
        assert_eq!(
            bitset.values.collect::<Vec<_>>(),
            [
                /* 10000000_000000000000000000000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 1,
                    read_window_bytes: 1,
                    shift: 7,
                    start_pos: 0,
                    end_pos: 1,
                    backing_type: PrimitiveRepr::U8,
                    repr: PrimitiveRepr::U8,
                    name: "is_valid"
                },
                /* 01000000_000000000000000000000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 1,
                    read_window_bytes: 1,
                    shift: 6,
                    start_pos: 0,
                    end_pos: 1,
                    backing_type: PrimitiveRepr::U8,
                    repr: PrimitiveRepr::U8,
                    name: "is_const"
                },
                /* 00111000_000000000000000000000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 3,
                    read_window_bytes: 1,
                    shift: 3,
                    start_pos: 0,
                    end_pos: 1,
                    backing_type: PrimitiveRepr::U8,
                    repr: PrimitiveRepr::U16,
                    name: "align"
                },
                /* 0000011111000000_0000000000000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 5,
                    read_window_bytes: 2,
                    shift: 6,
                    start_pos: 0,
                    end_pos: 2,
                    backing_type: PrimitiveRepr::U16,
                    repr: PrimitiveRepr::U16,
                    name: "size"
                },
                /* 00000000_00111111_0000000000000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 6,
                    read_window_bytes: 1,
                    shift: 0,
                    start_pos: 1,
                    end_pos: 2,
                    backing_type: PrimitiveRepr::U8,
                    repr: PrimitiveRepr::U32,
                    name: "attributes_mask"
                },
                /* 0000000000000000_11110000_00000000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 4,
                    read_window_bytes: 1,
                    shift: 4,
                    start_pos: 2,
                    end_pos: 3,
                    backing_type: PrimitiveRepr::I8,
                    repr: PrimitiveRepr::I8,
                    name: "offset_modifier"
                },
                /* 0000000000000000_0000111111110000 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 8,
                    read_window_bytes: 2,
                    shift: 4,
                    start_pos: 2,
                    end_pos: 4,
                    backing_type: PrimitiveRepr::U16,
                    repr: PrimitiveRepr::U64,
                    name: "custom_type_id"
                },
                /* 000000000000000000000000_00001111 */
                EnrichedBitsetValueSymbol {
                    bytes: 1,
                    bits: 4,
                    read_window_bytes: 1,
                    shift: 0,
                    start_pos: 3,
                    end_pos: 4,
                    backing_type: PrimitiveRepr::U8,
                    repr: PrimitiveRepr::U8,
                    name: "version"
                },
            ]
        );
    }

    fn generate_flags<I>(&mut self, symbol: EnrichedFlagsSymbol<'s, I>)
    where
        I: SymbolIterator<&'s str>,
    {
        assert_eq!(symbol.name, "Permissions");
        assert_eq!(symbol.underlying_type, FlagUnderlyingType::U8);
        assert_eq!(
            symbol.options.collect::<Vec<_>>(),
            ["User", "Group", "Others", "All",]
        );
    }

    fn generate_enum<I>(&mut self, symbol: EnrichedEnumSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedVariantSymbol<'s>>,
    {
        assert_eq!(symbol.name, "Level");
        assert_eq!(symbol.repr, PrimitiveRepr::U8);
        assert_eq!(
            symbol.variants.collect::<Vec<_>>(),
            [
                EnrichedVariantSymbol {
                    name: "Trace",
                    value: Number::Unsigned(0)
                },
                EnrichedVariantSymbol {
                    name: "Debug",
                    value: Number::Unsigned(1)
                },
                EnrichedVariantSymbol {
                    name: "Info",
                    value: Number::Unsigned(2)
                },
                EnrichedVariantSymbol {
                    name: "Warning",
                    value: Number::Unsigned(3)
                },
                EnrichedVariantSymbol {
                    name: "Error",
                    value: Number::Unsigned(4)
                },
            ]
        );
    }

    fn generate_struct<I>(&mut self, symbol: EnrichedStructSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        /*
         * struct SpanId:
         *     * size 24
         *     * align 8
         */
        assert_eq!(symbol.name, "SpanId");
        assert_eq!(
            symbol.fields.collect::<Vec<_>>(),
            [EnrichedFieldSymbol {
                name: "value".into(),
                kind: EnrichedFieldType::Type {
                    name: creamy_libgen::Path::from_global("u64")
                },
                metadata: FieldMetadata::default(),
            }]
        );
    }

    fn generate_object<I>(&mut self, symbol: EnrichedObjectSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        assert_eq!(symbol.name, "String");
        assert_eq!(
            symbol.fields.collect::<Vec<_>>(),
            [EnrichedFieldSymbol {
                name: "inner".into(),
                kind: EnrichedFieldType::HeapArray {
                    kind: Path::from_global("u8")
                },
                metadata: FieldMetadata {
                    padding: false,
                    heap_ref: true
                },
            }]
        );
    }

    fn generate_lightweight_object<I>(&mut self, symbol: EnrichedLightweightObjectSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        assert_eq!(
            symbol.fields.collect::<Vec<_>>(),
            [EnrichedFieldSymbol {
                name: "inner".into(),
                kind: EnrichedFieldType::Special(SpecialType::Array),
                metadata: FieldMetadata {
                    padding: false,
                    heap_ref: true
                },
            }]
        );
    }

    fn end_protocol(&mut self) {}

    fn generate_dispatcher<G, M>(&mut self, _: G, _: M)
    where
        G: Iterator<Item = Path>,
        M: Iterator<Item = Message>,
    {
    }

    fn generate_plugin_protocol_table(&mut self, _: PerfectHashTable) {}

    fn generate_host_protocol_table(&mut self, _: PerfectHashTable) {}

    fn generate_link_section(&mut self, _: LinkSections) {}

    fn flush(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
}

const MANIFEST: &str = r#"
[package]
id = "org.creamy.system"
name = "system"
version = "1.0.0"
description = "Builtin package"
repository = "https://github.com/purelace/creamy"
authors = [ "selrisu <myirisuchan@gmail.com>" ]

[protocols]
system = { version = "1.0.0", provide = true  }
"#;

fn setup_root() -> std::io::Result<TempDir> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(".creamy");
    std::fs::create_dir_all(path.join("definitions"))?;
    File::create_new(path.join("manifest.toml"))
        .and_then(|mut f| f.write_all(MANIFEST.as_bytes()))?;

    Ok(dir)
}

fn setup_env(file: &str) -> Result<(TempDir, Codegen), Box<dyn core::error::Error>> {
    let root = setup_root()?;
    let directory = root.as_ref().join(".creamy");
    let protocols = directory.join("definitions");

    let working_dir = std::env::current_dir()?;
    std::fs::copy(working_dir.join("tests").join(file), protocols.join(file))?;
    let mut library =
        ProtocolLibrary::new(&std::fs::read_to_string(directory.join("manifest.toml"))?);
    library.load_all(&protocols)?;
    Ok((root, Codegen::new(library, Target::Host)))
}

#[test]
fn test() -> Result<(), Box<dyn core::error::Error>> {
    let (_dir, mut codegen) = setup_env("sample.cmp")?;
    codegen.run(&mut Mock)?;
    Ok(())
}
