mod template;
mod utils;

use std::{
    collections::{HashMap, HashSet},
    num::ParseIntError,
    str::FromStr,
};

use creamy_binary::BinaryWriter;
use petgraph::{
    algo::toposort,
    graph::{DiGraph, NodeIndex},
};
use semver::Version;

use self::template::{message_header, stream_message_fields};
use crate::{
    Diagnostics,
    ast::{
        AttributeListNode, ComplexType, DefineValueNode, DirectiveNode, EnumNode, FieldNode,
        FlagsNode, IdentifierNode, MessageNode, MessageNodeType, Node, NumberNode, OptionNode,
        Parsed, StructNode, SyntaxTree, SyntaxTreeBuilder, TypeRefNode, VariantNode,
    },
    error::{ProtocolErrorExt, SemanticError, SyntaxError},
    symbols::{
        ApiStatus, ArraySymbol, EnumSymbol, F32_ID, F64_ID, FieldMetadata, FieldSymbol, FieldType,
        FlagsSymbol, HeapArraySymbol, I8_ID, I16_ID, I32_ID, I64_ID, I128_ID, IdentifierSymbol,
        LayoutEntry, MessageSymbol, MessageSymbolType, Number, OptionSymbol, PrimitiveRepr,
        SerializationLayout, SpecialType, StreamMetadata, StreamView, StructMetadata, StructSymbol,
        StructType, StructViewSymbol, T_U8_ID, Type, TypeSymbol, U8_ID, U16_ID, U32_ID, U64_ID,
        U128_ID, VariantSymbol,
    },
    table::{FinishedSymbolTable, SymbolTable, TypeId, TypeMeta},
    tokenizer::Span,
    utils::{
        Access, Align, Direction, Size,
        layout::{LayoutCalculator, LayoutItem, compute_layout},
        strpool::{StringId, StringPool, StringPoolIntern, StringPoolResolver},
    },
};

macro_rules! get_inner_or {
    ($node: expr, $context: expr, $behavior: expr, $expected: expr) => {
        match $node {
            Parsed::Ok(node) => node,
            &Parsed::Broken(span) => {
                $context
                    .diag
                    .report_err::<()>(SyntaxError::UnexpectedToken {
                        expected: $expected,
                        span: span.into(),
                    });
                $behavior
            }
        }
    };
}

macro_rules! get_ident_or {
    ($node: expr, $context: expr, $behavior: expr) => {
        get_inner_or!($node, $context, $behavior, "identifier")
    };
}

macro_rules! get_number_or {
    ($node: expr, $context: expr, $behavior: expr) => {
        get_inner_or!($node, $context, $behavior, "number")
    };
}

macro_rules! get_type_or {
    ($node: expr, $context: expr, $behavior: expr) => {
        get_inner_or!($node, $context, $behavior, "type")
    };
}

fn resolve_ident(context: &mut Context, node: &IdentifierNode) -> IdentifierSymbol {
    IdentifierSymbol {
        span: node.span,
        value: node.value.intern(&mut context.pool),
    }
}

#[derive(Default)]
pub struct Scope {
    inner: HashSet<StringId>,
}

impl Scope {
    fn check_name(
        &mut self,
        diag: &mut Diagnostics,
        pool: &mut StringPool,
        ident: &IdentifierNode,
    ) -> bool {
        let id = ident.value.intern(pool);
        if self.inner.insert(id) {
            true
        } else {
            diag.report_err(SemanticError::NameDefinedMultipleTimes {
                name: ident.value.to_string(),
                span: ident.span.into(),
            })
        }
    }
}

pub struct Context<'s> {
    source: &'s str,
    scope: Vec<Scope>,
    diag: Diagnostics,
    pool: StringPool,
    table: SymbolTable,
    messages: Vec<MessageSymbol>,
    kind: Option<u8>,
    too_many_messages_reported: bool,
}

impl<'a> Context<'a> {
    fn new(source: &'a str, types: u16, diag: Diagnostics) -> Self {
        let mut pool = StringPool::default();
        assert_eq!(pool.get_id_or_add("u8"), U8_ID);
        assert_eq!(pool.get_id_or_add("u16"), U16_ID);
        assert_eq!(pool.get_id_or_add("u32"), U32_ID);
        assert_eq!(pool.get_id_or_add("u64"), U64_ID);
        assert_eq!(pool.get_id_or_add("u128"), U128_ID);

        assert_eq!(pool.get_id_or_add("i8"), I8_ID);
        assert_eq!(pool.get_id_or_add("i16"), I16_ID);
        assert_eq!(pool.get_id_or_add("i32"), I32_ID);
        assert_eq!(pool.get_id_or_add("i64"), I64_ID);
        assert_eq!(pool.get_id_or_add("i128"), I128_ID);

        assert_eq!(pool.get_id_or_add("f32"), F32_ID);
        assert_eq!(pool.get_id_or_add("f64"), F64_ID);

        Self {
            source,
            scope: vec![Scope::default()],
            diag,
            pool,
            table: SymbolTable::new(types),
            messages: vec![],
            kind: Some(0),
            too_many_messages_reported: false,
        }
    }

    fn issue_kind(&mut self) -> u8 {
        if let Some(current) = self.kind {
            self.kind = current.checked_add(1);
            current
        } else {
            if !self.too_many_messages_reported {
                self.diag.report_err::<()>(SemanticError::TooManyMessages);
                self.too_many_messages_reported = true;
            }
            0
        }
    }

    fn contains_name_in_scope(&mut self, ident: &IdentifierNode) -> bool {
        let index = self.scope.len() - 1;
        !self.scope[index].check_name(&mut self.diag, &mut self.pool, ident)
    }

    fn push_scope(&mut self) {
        self.scope.push(Scope::default());
    }

    fn pop_scope(&mut self) {
        self.scope.pop();
    }

    fn get_string_for(&self, span: Span) -> String {
        self.source[span.as_range()].trim().to_string()
    }
}

fn build_dependency_graph<'src>(
    context: &mut Context,
    tree: &'src SyntaxTree<'src>,
) -> (HashMap<NodeIndex, usize>, DiGraph<&'src str, ()>) {
    let mut map = HashMap::new();
    let mut transform = HashMap::new();
    let mut graph = DiGraph::<&str, ()>::new();

    for (i, node) in tree.complex.iter().enumerate() {
        let ident = get_ident_or!(node.ident(), context, continue);
        let index = graph.add_node(ident.value);
        map.insert(ident.value, index);
        transform.insert(index, i);
    }

    for root in &tree.complex {
        let root_ident = get_ident_or!(root.ident(), context, continue);

        for node in root.fields() {
            let kind = get_type_or!(&node.kind, context, continue);
            let kind_ident = kind.ident();
            let ident = get_ident_or!(&kind_ident, context, continue);
            let id = ident.value.intern(&mut context.pool);
            if context.table.contains_name(id) {
                break;
            }

            let a = *map.get(root_ident.value).unwrap();

            if let Some(&b) = map.get(ident.value) {
                graph.add_edge(a, b, ());
            } else {
                context
                    .diag
                    .report_err::<()>(SemanticError::CannotResolveFieldTypeNotFound {
                        from: root_ident.value.to_string(),
                        kind: ident.value.to_string(),
                        span: ident.span.into(),
                    });

                context.table.register_type(
                    TypeMeta::S1B_A1B,
                    Type::Placeholder(IdentifierSymbol {
                        span: Span::default(),
                        value: ident.value.intern(&mut context.pool),
                    }),
                );
            }
        }
    }

    (transform, graph)
}

fn resolve_option_list(context: &mut Context, nodes: &[OptionNode<'_>]) -> Box<[OptionSymbol]> {
    context.push_scope();

    let mut options = Vec::with_capacity(nodes.len());
    for root in nodes {
        let ident = get_ident_or!(&root.ident, context, continue);
        if context.contains_name_in_scope(ident) {
            continue;
        }

        let ident = resolve_ident(context, ident);
        options.push(OptionSymbol {
            span: root.full_span,
            docs: collect_docs(&root.docs, context),
            ident,
        });
    }

    context.pop_scope();
    options.into_boxed_slice()
}

fn get_flags_type_metadata(diag: &mut Diagnostics, span: Span, options_count: usize) -> TypeMeta {
    let bits = options_count;
    let bytes = bits.div_ceil(8);
    match bytes {
        0 => diag.report_err(SemanticError::ZeroSize {
            kind: "flags",
            span: span.into(),
        }),
        1 => TypeMeta::S1B_A1B,
        2 => TypeMeta::S2B_A2B,
        3 | 4 => TypeMeta::S4B_A4B,
        5..=8 => TypeMeta::S8B_A8B,
        9..=16 => TypeMeta::S16B_A16B,
        _ => unreachable!(),
    }
}

fn resolve_flags(context: &mut Context, nodes: &[FlagsNode<'_>]) {
    for root in nodes {
        let ident = get_ident_or!(&root.ident, context, continue);
        if context.contains_name_in_scope(ident) {
            continue;
        }

        let ident = resolve_ident(context, ident);
        let options = resolve_option_list(context, &root.options);
        context.table.register_type(
            get_flags_type_metadata(&mut context.diag, root.full_span, root.options.len()),
            Type::Flags(FlagsSymbol {
                full_span: root.full_span,
                keyword_span: root.keyword_span,
                docs: collect_docs(&root.docs, context),
                ident,
                options,
            }),
        );
    }
}

pub fn to_number(node: &NumberNode, repr: PrimitiveRepr) -> Result<Number, ParseIntError> {
    let s = node.value;
    match repr {
        PrimitiveRepr::U8 => s.parse::<u8>().map(|v| Number::Unsigned(u64::from(v))),
        PrimitiveRepr::U16 => s.parse::<u16>().map(|v| Number::Unsigned(u64::from(v))),
        PrimitiveRepr::U32 => s.parse::<u32>().map(|v| Number::Unsigned(u64::from(v))),
        PrimitiveRepr::U64 => s.parse::<u64>().map(Number::Unsigned),

        PrimitiveRepr::I8 => s.parse::<i8>().map(|v| Number::Signed(i64::from(v))),
        PrimitiveRepr::I16 => s.parse::<i16>().map(|v| Number::Signed(i64::from(v))),
        PrimitiveRepr::I32 => s.parse::<i32>().map(|v| Number::Signed(i64::from(v))),
        PrimitiveRepr::I64 => s.parse::<i64>().map(Number::Signed),
    }
}

fn resolve_variants(
    context: &mut Context,
    nodes: &[VariantNode<'_>],
    repr: PrimitiveRepr,
) -> Box<[VariantSymbol]> {
    let mut scope = HashSet::new();

    let mut variants = Vec::with_capacity(nodes.len());
    for root in nodes {
        let VariantNode {
            span,
            docs,
            ident,
            value,
        } = root;
        let ident = get_ident_or!(ident, context, continue);
        let value = get_number_or!(value, context, continue);

        match to_number(value, repr) {
            Ok(value) => {
                let ident_id = ident.value.intern(&mut context.pool);
                if !scope.insert(ident_id) {
                    context
                        .diag
                        .report_err::<()>(SemanticError::NameDefinedMultipleTimes {
                            name: ident.value.to_string(),
                            span: ident.span.into(),
                        });
                    continue;
                }

                let ident = resolve_ident(context, ident);
                variants.push(VariantSymbol {
                    span: *span,
                    docs: collect_docs(docs, context),
                    ident,
                    value,
                });
            }
            Err(_) => {
                context
                    .diag
                    .report_err::<()>(SemanticError::EnumVariantValueOutOfRange {
                        value: value.value.to_string(),
                        min: repr.get_min(),
                        max: repr.get_max(),
                        span: value.span.into(),
                    });
            }
        }
    }

    variants.into_boxed_slice()
}

fn recovery_repr(variants: usize) -> PrimitiveRepr {
    match variants {
        0..=8 => PrimitiveRepr::U8,
        9..16 => PrimitiveRepr::U16,
        16..32 => PrimitiveRepr::U32,
        _ => PrimitiveRepr::U64,
    }
}

fn resolve_enums(context: &mut Context, nodes: &[EnumNode<'_>]) {
    for root in nodes {
        let ident = get_ident_or!(&root.ident, context, continue);
        if context.contains_name_in_scope(ident) {
            continue;
        }

        if root.variants.is_empty() {
            context.diag.report_err::<()>(SemanticError::ZeroSize {
                kind: "enums",
                span: root.full_span.into(),
            });
        }

        let repr = match &root.modifier.ident {
            Parsed::Ok(node) => PrimitiveRepr::parse(node.value, root.modifier.ident.span())
                .or_recover(&mut context.diag),
            &Parsed::Broken(span) => {
                context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: "identifier",
                    span: span.into(),
                });
                recovery_repr(root.variants.len())
            }
        };

        let ident = resolve_ident(context, ident);
        //let attributes = resolve_attribute_list(context, &root.attributes);
        //TODO: attributes support
        let symbol = EnumSymbol {
            full_span: root.full_span,
            keyword_span: root.keyword_span,
            docs: collect_docs(&root.docs, context),
            ident,
            repr,
            variants: resolve_variants(context, &root.variants, repr),
            builtin: false, //builtin: attributes.builtin,
        };

        let ty = repr.as_numberic_symbol();
        let meta = TypeMeta::new(ty.size(), ty.align());
        context.table.register_type(meta, Type::Enum(symbol));
    }
}

fn resolve_field(context: &mut Context, node: &FieldNode) -> Option<FieldSymbol> {
    let mut heap_ref = false;
    let ident = get_ident_or!(&node.ident, context, return None);
    let ident = resolve_ident(context, ident);
    let kind = match &node.kind {
        Parsed::Ok(node) => {
            match &node {
                TypeRefNode::Identifier(node) => {
                    let ident = match node {
                        Parsed::Ok(node) => node.value,
                        &Parsed::Broken(span) => {
                            context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                                expected: "identifier",
                                span: span.into(),
                            });
                            "u8"
                        }
                    };

                    FieldType::Type(TypeSymbol {
                        span: node.span(),
                        id: context
                            .table
                            .get_type_by_name(ident.intern(&mut context.pool))
                            .inspect(|id| {
                                if let Type::Struct(s) = context.table.get_type(*id)
                                    && s.metadata.heap_ref
                                {
                                    heap_ref = true;
                                }
                            })
                            .unwrap_or_else(|| panic!("type {ident} not found")),
                    })
                }
                TypeRefNode::StaticArray(node) => {
                    let ident = match &node.kind {
                        Parsed::Ok(node) => node.value,
                        &Parsed::Broken(span) => {
                            context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                                expected: "identifier",
                                span: span.into(),
                            });
                            "u8"
                        }
                    };
                    // TODO: don't calculate the size of arrays when malformed
                    let number = match &node.size {
                        Parsed::Ok(node) => node.value,
                        &Parsed::Broken(span) => {
                            context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                                expected: "number",
                                span: span.into(),
                            });
                            "1"
                        }
                    };
                    let kind = context
                        .table
                        .get_type_by_name(ident.intern(&mut context.pool))
                        .unwrap();
                    let size = number.parse::<u64>().expect("unreachable!");
                    let len = Size::try_new(size)
                        .ok_or(SemanticError::ZeroSize {
                            kind: "fields",
                            span: node.span.into(),
                        })
                        .or_recover(&mut context.diag);
                    FieldType::StaticArray(ArraySymbol {
                        span: node.kind.span(),
                        kind,
                        len,
                    })
                }
                TypeRefNode::DynamicArray { keyword, kind } => {
                    let ident_node = match kind.as_ref() {
                        Parsed::Ok(node) => node.ident(),
                        Parsed::Broken(_) => return None,
                    };

                    let ident = match ident_node {
                        Parsed::Ok(node) => node.value,
                        Parsed::Broken(span) => {
                            context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                                expected: "identifier",
                                span: span.into(),
                            });
                            "u8"
                        }
                    };

                    heap_ref = true;

                    let kind = context
                        .table
                        .get_type_by_name(ident.intern(&mut context.pool))
                        .unwrap();
                    FieldType::HeapArray(HeapArraySymbol {
                        type_span: node.span(),
                        keyword_span: *keyword,
                        kind,
                    })
                }
            }
        }
        Parsed::Broken(_) => return None,
    };

    Some(FieldSymbol {
        span: node.span,
        docs: collect_docs(&node.docs, context),
        ident,
        kind,
        metadata: FieldMetadata {
            heap_ref,
            padding: false,
        },
    })
}

struct FieldList {
    inner: Box<[FieldSymbol]>,
    heap_ref: bool,
}

fn resolve_fields(
    max_align: Option<u8>,
    context: &mut Context,
    header: &[FieldSymbol],
    nodes: &[FieldNode],
) -> FieldList {
    let mut fields = Vec::with_capacity(nodes.len() + header.len());
    let calc = LayoutCalculator::new(
        max_align,
        header
            .iter()
            .cloned()
            .chain(nodes.iter().filter_map(|f| resolve_field(context, f)))
            .collect::<Vec<_>>()
            .into_iter(),
    );

    let mut heap_ref = false;
    for (item, _) in calc {
        let symbol = match item {
            LayoutItem::Field(s) => {
                heap_ref |= s.metadata.heap_ref;
                s
            }
            LayoutItem::Padding { index, size } => FieldSymbol {
                span: Span::default(),
                docs: Box::new([]),
                ident: IdentifierSymbol {
                    span: Span::default(),
                    value: context.pool.get_id_or_add(&format!("__padding{index}")),
                },
                kind: FieldType::StaticArray(ArraySymbol {
                    span: Span::default(),
                    kind: T_U8_ID,
                    len: size,
                }),
                metadata: FieldMetadata {
                    padding: true,
                    heap_ref: false,
                },
            },
        };

        fields.push(symbol);
    }

    FieldList {
        inner: fields.into_boxed_slice(),
        heap_ref,
    }
}

fn collect_struct_metadata(
    _context: &mut Context,
    heap_ref: bool,
    _attributes: &[AttributeListNode],
) -> StructMetadata {
    let mut metadata = StructMetadata::default();
    //let attributes = resolve_attribute_list(context, attributes);

    metadata.heap_ref = heap_ref;
    metadata.builtin = false;
    //metadata.builtin = attributes.builtin;

    metadata
}

fn prepare_fields_for_view(context: &Context, fields: &mut [FieldSymbol]) {
    for field in fields {
        field.kind = match field.kind {
            t @ FieldType::Type(sym) => {
                if let Type::Struct(s) = context.table.get_type(sym.id) {
                    if let StructType::Complex { view } = s.kind {
                        FieldType::Type(TypeSymbol {
                            span: sym.span,
                            id: view,
                        })
                    } else {
                        t
                    }
                } else {
                    t
                }
            }
            FieldType::HeapArray(_) => FieldType::Special(SpecialType::Array),
            o => o,
        };
    }
}

fn create_struct_view(context: &mut Context, node: &StructNode, ident: &str) -> TypeId {
    let mut list = resolve_fields(None, context, &[], &node.fields);
    prepare_fields_for_view(context, &mut list.inner);

    let meta = get_meta(None, &list.inner).expect("unreachable!");
    context.table.register_type(
        meta,
        Type::StructView(StructViewSymbol {
            ident: format!("{ident}View").intern(&mut context.pool),
            fields: list.inner,
        }),
    )
}

fn collect_docs(lines: &[Span], context: &Context) -> Box<[String]> {
    lines
        .iter()
        .map(|s| context.get_string_for(*s))
        .collect::<Box<[_]>>()
}

fn resolve_struct(context: &mut Context, node: &StructNode) {
    let ident = get_ident_or!(&node.ident, context, return);
    let list = resolve_fields(None, context, &[], &node.fields);
    let meta = get_meta(None, &list.inner)
        .ok_or(SemanticError::ZeroSize {
            kind: "structs",
            span: node.full_span.into(),
        })
        .or_recover(&mut context.diag);
    let (kind, fields) = if list.heap_ref {
        let view = create_struct_view(context, node, ident.value);
        let fields = create_original_fields(&list.inner);
        (StructType::Complex { view }, fields)
    } else {
        (StructType::Simple, list.inner)
    };

    let ident = resolve_ident(context, ident);
    let metadata = collect_struct_metadata(context, list.heap_ref, &node.attributes);
    let s = StructSymbol {
        full_span: node.full_span,
        keyword_span: node.keyword_span,
        docs: collect_docs(&node.docs, context),
        ident,
        fields,
        metadata,
        kind,
    };
    context.table.register_type(meta, Type::Struct(s));
}

#[must_use]
pub fn get_meta(max_size: Option<u8>, fields: &[FieldSymbol]) -> Option<TypeMeta> {
    let mut max_align = 1u64;
    let mut total_size = compute_layout(max_size, fields, |_, l| {
        if l.align > max_align {
            max_align = l.align;
        }
    });

    let tail_padding = (max_align - (total_size % max_align)) % max_align;
    total_size += tail_padding;

    Some(TypeMeta::new(
        Size::try_new(total_size)?,
        Align::new(max_align).expect("unreachable"),
    ))
}

const MESSAGE_SIZE: u64 = 32;

fn calculate_layout_range(fields: &[FieldSymbol]) -> SerializationLayout {
    let mut layout = SerializationLayout::default();
    let mut array_write = vec![];

    let mut to = 0;

    for field in fields {
        match field.kind {
            FieldType::Type(s) => {
                to += s.id.size().value();
            }
            FieldType::StaticArray(s) => {
                to += s.total_size();
            }
            FieldType::HeapArray(s) => {
                if to != 0 {
                    layout.push(LayoutEntry::Slice { to, kind: s.kind });
                }

                layout.push(LayoutEntry::ArrayLength {
                    name: field.ident.value,
                });
                array_write.push(LayoutEntry::ArrayWrite {
                    name: field.ident.value,
                });

                to = 0;
            }
            FieldType::Special(_) => unreachable!(),
        }
    }

    if to != 0 {
        layout.push(LayoutEntry::LastSlice { to });
    }

    for entry in array_write {
        layout.push(entry);
    }

    layout
}

fn collect_stream_metadata(
    context: &mut Context,
    fields: &[FieldSymbol],
    //_attributes: &Attributes,
) -> StreamMetadata {
    let mut metadata = StreamMetadata::default();

    //if attributes.builtin {
    //    todo!("unsupported attribute");
    //}

    for s in fields {
        match s.kind {
            FieldType::Type(s) => {
                let kind = context.table.get_type(s.id);
                if let Type::Struct(o) = kind
                    && o.metadata.heap_ref
                {
                    metadata.heap_ref = true;
                    break;
                }
            }
            FieldType::HeapArray(_) => {
                metadata.heap_ref = true;
                break;
            }
            _ => {}
        }
    }

    metadata
}

fn create_original_fields(view_content: &[FieldSymbol]) -> Box<[FieldSymbol]> {
    let mut original_content = view_content.to_vec();
    original_content.retain(|f| !f.metadata.padding);
    original_content.into_boxed_slice()
}

fn create_stream_view(context: &mut Context, node: &MessageNode, ident: &str) -> StreamView {
    let mut list = resolve_fields(None, context, &[], &node.fields);
    prepare_fields_for_view(context, &mut list.inner);

    StreamView {
        ident: format!("{ident}View").intern(&mut context.pool),
        fields: list.inner,
    }
}

fn resolve_message(context: &mut Context, node: &MessageNode) {
    let ident = get_ident_or!(&node.ident, context, return);
    //let attributes = resolve_attribute_list(context, &node.attributes);
    let header = message_header(context);
    let list = resolve_fields(Some(32), context, &header, &node.fields);
    let meta = get_meta(Some(MESSAGE_SIZE as u8), &list.inner).expect("unreachable!");
    //let api = attributes.get_api_status(context);

    let direction = match node.kind {
        MessageNodeType::Out => Direction::Outgoing,
        MessageNodeType::Inc => Direction::Incoming,
        MessageNodeType::Dup => Direction::Duplex,
    };

    let (message_type, fields) = if meta.size().value() <= MESSAGE_SIZE && !list.heap_ref {
        (MessageSymbolType::Single, list.inner)
    } else {
        let view = create_stream_view(context, node, ident.value);
        //let basic_fields = stream_message_fields(context);
        let list = resolve_fields(None, context, &[], &node.fields);
        let content = create_original_fields(&list.inner);
        let layout = calculate_layout_range(&list.inner);
        let metadata = collect_stream_metadata(context, &list.inner /* , &attributes*/);
        (
            MessageSymbolType::Stream {
                serialization_layout: layout,
                content,
                metadata,
                view,
            },
            stream_message_fields(context),
        )
    };

    /*
    let symbol = match node.kind {
        MessageNodeType::Single => MessageSymbol {
            ident: ident.value.intern(&mut context.pool),
            fields,
            direction: resolve_message_modififer(&mut context.diag, &node.modifier),
            kind: 0,
            api,
            message_type: MessageSymbolType::Single,
        },
        MessageNodeType::Stream => {
            let view = create_stream_view(context, node, ident.value);

            let basic_fields = stream_message_fields(context);
            let fields = resolve_fields(context, &[], &node.fields);
            let content = create_original_fields(&fields);
            let layout = calculate_layout_range(&fields);
            let metadata = collect_stream_metadata(context, &fields, &attributes);

            MessageSymbol {
                ident: ident.value.intern(&mut context.pool),
                fields: basic_fields,
                direction: resolve_message_modififer(&mut context.diag, &node.modifier),
                kind: 0,
                api,
                message_type: MessageSymbolType::Stream {
                    serialization_layout: layout,
                    content,
                    view,
                    metadata,
                },
            }
        }
    };
    */

    let ident = resolve_ident(context, ident);
    context.messages.push(MessageSymbol {
        full_span: node.full_span,
        keyword_span: node.keyword_span,
        docs: collect_docs(&node.docs, context),
        ident,
        fields,
        direction,
        kind: 0,
        api: ApiStatus::Stable,
        message_type,
    });
}

fn resolve_complex_types(tree: &SyntaxTree, context: &mut Context) {
    let (transform, graph) = build_dependency_graph(context, tree);
    match toposort(&graph, None) {
        Ok(order) => {
            for ty in order
                .into_iter()
                .rev()
                .map(|i| transform.get(&i).unwrap())
                .map(|i| &tree.complex[*i])
            {
                match ty {
                    ComplexType::Struct(n) => resolve_struct(context, n),
                    ComplexType::Message(n) => resolve_message(context, n),
                }
            }
        }
        Err(_) => todo!(),
    }
}

fn parse_version(diag: &mut Diagnostics, value: &str, span: Span) -> Version {
    Version::from_str(value)
        .map_err(|_| SyntaxError::InvalidVersionFormat { span: span.into() })
        .or_recover(diag)
}

struct Directives {
    name: String,
    version: Version,
    access: Access,
    schema: u32,
}

fn resolve_directive_list(context: &mut Context, nodes: &[DirectiveNode]) -> Directives {
    let mut name = None;
    let mut version = None;
    let mut access = None;
    let mut schema = None;

    for root in nodes {
        let ident = get_ident_or!(&root.ident, context, continue);
        match ident.value {
            "name" if name.is_none() => match &root.value {
                Parsed::Ok(DefineValueNode::String(n)) => {
                    name = Some(n.value.to_string());
                }
                Parsed::Ok(DefineValueNode::Number(_)) => {
                    todo!("unexpected expression")
                }
                Parsed::Broken(_) => todo!(),
            },
            "name" if name.is_some() => {
                todo!("attribute defined multiple times");
            }
            "version" if version.is_none() => match &root.value {
                Parsed::Ok(DefineValueNode::String(n)) => {
                    version = Some(parse_version(&mut context.diag, n.value, n.span));
                }
                Parsed::Ok(DefineValueNode::Number(_)) => {
                    todo!("unexpected expression")
                }
                Parsed::Broken(_) => todo!(),
            },
            "version" if version.is_some() => {
                todo!("attribute defined multiple times");
            }
            "access" if access.is_none() => match &root.value {
                Parsed::Ok(DefineValueNode::String(n)) => {
                    access = Some(Access::from_str(n.value).unwrap());
                }
                Parsed::Ok(DefineValueNode::Number(_)) => {
                    todo!("unexpected expression")
                }
                Parsed::Broken(_) => todo!(),
            },
            "access" if access.is_some() => {
                todo!("attribute defined multiple times");
            }
            "schema" if schema.is_none() => match &root.value {
                Parsed::Ok(DefineValueNode::String(_)) => {
                    todo!("unexpected expression")
                }
                Parsed::Ok(DefineValueNode::Number(n)) => {
                    schema = Some(n.value.parse::<u32>().unwrap());
                }
                Parsed::Broken(_) => todo!(),
            },
            "schema" if schema.is_some() => {
                todo!("attribute defined multiple times");
            }
            _ => todo!("unknown define node"),
        }
    }

    Directives {
        name: name.unwrap(),
        version: version.unwrap(),
        access: access.unwrap(),
        schema: schema.unwrap(),
    }
}

pub struct Api {
    pub stable: [u8; 32],
    pub extension: [u8; 32],
    pub experimental: [u8; 32],
}

pub struct CompilationResult {
    pub model: SemanticModel,
    pub diagnostics: Diagnostics,
}

#[derive(Debug)]
pub struct SemanticModel {
    name: String,
    version: Version,
    access: Access,
    schema: u32,
    table: FinishedSymbolTable,
    stable: Vec<MessageSymbol>,
    extension: Vec<MessageSymbol>,
    experimental: Vec<MessageSymbol>,
    pool: StringPool,
}

impl SemanticModel {
    #[must_use]
    pub fn compile(source: &str) -> CompilationResult {
        let mut diag = Diagnostics::default();
        let tree: SyntaxTree = SyntaxTreeBuilder::new(source).run(&mut diag);

        let mut context = Context::new(source, tree.type_count() as u16, diag);
        let directives = resolve_directive_list(&mut context, &tree.directives);
        resolve_flags(&mut context, &tree.flags);
        resolve_enums(&mut context, &tree.enums);
        resolve_complex_types(&tree, &mut context);

        // Sort by name and API type
        context.messages.sort_by(|a, b| {
            a.ident
                .value
                .resolve(&context.pool)
                .cmp(b.ident.value.resolve(&context.pool))
                .then(a.api.cmp(&b.api))
        });

        let mut stable = vec![];
        let mut extension = vec![];
        let mut experimental = vec![];

        for mut message in core::mem::take(&mut context.messages) {
            message.kind = context.issue_kind();
            match message.api {
                ApiStatus::Stable => stable.push(message),
                ApiStatus::Extension => extension.push(message),
                ApiStatus::Experimental => experimental.push(message),
            }
        }

        let model = Self {
            name: directives.name,
            version: directives.version,
            access: directives.access,
            schema: directives.schema,
            table: context.table.finish(),
            stable,
            extension,
            experimental,
            pool: context.pool,
        };

        CompilationResult {
            model,
            diagnostics: context.diag,
        }
    }

    #[must_use]
    pub const fn name(&self) -> &str {
        self.name.as_str()
    }

    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    #[must_use]
    pub const fn access(&self) -> Access {
        self.access
    }

    #[must_use]
    pub const fn schema(&self) -> u32 {
        self.schema
    }

    #[must_use]
    pub const fn stable(&self) -> &[MessageSymbol] {
        self.stable.as_slice()
    }

    #[must_use]
    pub const fn extension(&self) -> &[MessageSymbol] {
        self.extension.as_slice()
    }

    #[must_use]
    pub const fn experimental(&self) -> &[MessageSymbol] {
        self.experimental.as_slice()
    }

    #[must_use]
    pub const fn pool(&self) -> &StringPool {
        &self.pool
    }

    #[must_use]
    pub const fn types(&self) -> &[Type] {
        self.table.types()
    }

    #[must_use]
    pub const fn table(&self) -> &FinishedSymbolTable {
        &self.table
    }

    #[must_use]
    pub fn extract_api_hashes(&self) -> Api {
        let mut hasher = blake3::Hasher::new();
        let mut buffer = Vec::new();

        self.stable().write_ne(&mut buffer).unwrap();
        hasher.update(&buffer);
        let stable_hash = hasher.finalize();

        hasher.reset();
        buffer.clear();

        let extension_hash = if self.extension().is_empty() {
            [0; 32]
        } else {
            self.extension().write_ne(&mut buffer).unwrap();
            hasher.update(&buffer);
            *hasher.finalize().as_bytes()
        };

        hasher.reset();
        buffer.clear();

        let experimental_hash = if self.experimental().is_empty() {
            [0; 32]
        } else {
            self.experimental().write_ne(&mut buffer).unwrap();
            hasher.update(&buffer);
            *hasher.finalize().as_bytes()
        };

        Api {
            stable: *stable_hash.as_bytes(),
            extension: extension_hash,
            experimental: experimental_hash,
        }
    }
}

#[cfg(test)]
mod tests {
    const SAMPLE: &str = include_str!("../../../system/system.cmp");
    const SAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../system/system.cmp");

    #[test]
    fn test() {
        let super::CompilationResult { model, diagnostics } = super::SemanticModel::compile(SAMPLE);
        if diagnostics.has_errors() {
            diagnostics.print(SAMPLE_PATH, SAMPLE);
            panic!();
        }
        dbg!(model);
    }
}
