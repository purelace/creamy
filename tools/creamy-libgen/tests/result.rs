#![allow(clippy::too_many_lines)]

use std::{fs::File, io::Write};

use creamy_libgen::{
    AbsolutePath, Frame,
    prelude::*,
    proxy::{EnrichedFrameSymbol, EnrichedStructSymbol, Flag, FrameType},
};
use creamy_xmlc::symbols::{FieldMetadata, Number, T_U8_ID, T_U16_ID, T_U64_ID};
use pretty_assertions::assert_eq;
use tempfile::TempDir;

fn header_field(name: &'static str, kind: EnrichedFieldType) -> EnrichedFieldSymbol<'static> {
    EnrichedFieldSymbol {
        docs: Box::new([]),
        name,
        kind,
        metadata: FieldMetadata::default(),
    }
}

fn assert_frame<'s, F>(symbol: EnrichedFrameSymbol<'s, F>)
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    assert_eq!(symbol.name, "SetPermissions");
    assert_eq!(symbol.protocol, 2);
    assert_eq!(symbol.kind, 1);
    assert_eq!(symbol.dispatch_value, 2u32 << 16 | 1u32);
    let fields = symbol.fields.collect::<Vec<_>>();
    assert_eq!(
        fields,
        [
            header_field(
                "destination",
                EnrichedFieldType::Special(SpecialType::SubscriberId)
            ),
            header_field(
                "protocol",
                EnrichedFieldType::Special(SpecialType::ProtocolId)
            ),
            header_field(
                "sender",
                EnrichedFieldType::Special(SpecialType::SubscriberId)
            ),
            header_field(
                "kind",
                EnrichedFieldType::Type {
                    name: Path::from_global("u8"),
                    id: T_U8_ID,
                }
            ),
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "permissions",
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "Permissions"])),
                    id: {
                        match fields[4].kind {
                            EnrichedFieldType::Type { id, .. } => id,
                            _ => unreachable!(),
                        }
                    }
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "__padding0",
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 1,
                    id: T_U8_ID,
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "class",
                kind: EnrichedFieldType::Type {
                    name: Path::from_global("u16"),
                    id: T_U16_ID,
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "__padding1",
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 24,
                    id: T_U8_ID,
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
        ]
    );
}

fn assert_stream<'s, F>(symbol: EnrichedFrameSymbol<'s, F>)
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let FrameType::Stream { .. } = symbol.frame_type else {
        unreachable!();
    };

    assert_eq!(symbol.name, "Log");
    assert_eq!(symbol.protocol, 2);
    assert_eq!(symbol.kind, 0);
    assert_eq!(symbol.dispatch_value, 2u32 << 16);
    let fields = symbol.fields.collect::<Vec<_>>();
    assert_eq!(
        fields,
        [
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "level",
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "Level"])),
                    id: {
                        match fields[0].kind {
                            EnrichedFieldType::Type { id, .. } => id,
                            _ => unreachable!(),
                        }
                    }
                },
                metadata: FieldMetadata::default(),
            },
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "__padding0",
                kind: EnrichedFieldType::StaticArray {
                    kind: Path::from_global("u8"),
                    len: 7,
                    id: T_U8_ID
                },
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false
                },
            },
            EnrichedFieldSymbol {
                docs: Box::new([]),
                name: "content",
                kind: EnrichedFieldType::Type {
                    name: Path::from_absolute(AbsolutePath::from_iter(["system", "String"])),
                    id: {
                        match fields[2].kind {
                            EnrichedFieldType::Type { id, .. } => id,
                            _ => unreachable!(),
                        }
                    }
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

    fn generate_frame<F>(&mut self, symbol: EnrichedFrameSymbol<'s, F>)
    where
        F: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        if symbol.name == "Log" {
            assert_stream(symbol);
        } else {
            assert_frame(symbol);
        }
    }

    fn generate_flags<I>(&mut self, symbol: EnrichedFlagsSymbol<'s, I>)
    where
        I: SymbolIterator<Flag<'s>>,
    {
        assert_eq!(symbol.name, "Permissions");
        assert_eq!(symbol.underlying_type, FlagUnderlyingType::U8);
        assert_eq!(
            symbol.options.map(|o| o.name).collect::<Vec<_>>(),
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
                    docs: &[],
                    name: "Trace",
                    value: Number::Unsigned(0)
                },
                EnrichedVariantSymbol {
                    docs: &[],
                    name: "Debug",
                    value: Number::Unsigned(1)
                },
                EnrichedVariantSymbol {
                    docs: &[],
                    name: "Info",
                    value: Number::Unsigned(2)
                },
                EnrichedVariantSymbol {
                    docs: &[],
                    name: "Warning",
                    value: Number::Unsigned(3)
                },
                EnrichedVariantSymbol {
                    docs: &[],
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
        if symbol.name == "SpanId" {
            /*
             * struct SpanId:
             *     * size 24
             *     * align 8
             */
            assert_eq!(
                symbol.fields.collect::<Vec<_>>(),
                [EnrichedFieldSymbol {
                    docs: Box::new([]),
                    name: "value",
                    kind: EnrichedFieldType::Type {
                        name: Path::from_global("u64"),
                        id: T_U64_ID,
                    },
                    metadata: FieldMetadata::default(),
                }]
            );
            return;
        }

        if symbol.name == "String" {
            assert_eq!(
                symbol.fields.collect::<Vec<_>>(),
                [EnrichedFieldSymbol {
                    docs: Box::new([]),
                    name: "inner",
                    kind: EnrichedFieldType::HeapArray {
                        kind: Path::from_global("u8"),
                        id: T_U8_ID
                    },
                    metadata: FieldMetadata {
                        padding: false,
                        heap_ref: true
                    },
                }]
            );
        }
    }

    fn end_protocol(&mut self) {}

    fn generate_dispatcher<G, M>(&mut self, _: G, _: M)
    where
        G: Iterator<Item = Path>,
        M: Iterator<Item = Frame>,
    {
    }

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
    Ok((root, Codegen::new(library, Target::Plugin)))
}

#[test]
fn test() -> Result<(), Box<dyn core::error::Error>> {
    let (_dir, mut codegen) = setup_env("sample.cmp")?;
    codegen.run(&mut Mock)?;
    Ok(())
}
