mod attributes;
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

use self::{
    attributes::{Attributes, resolve_attribute_list},
    template::{message_header, stream_message_fields},
};
use crate::{
    Diagnostics, MAX_PAYLOAD,
    ast::{
        AttributeListNode, BitsetNode, BitsetValueNode, ComplexType, DefineValueNode,
        DirectiveNode, EnumNode, FieldNode, FlagsNode, IdentifierNode, MessageNode,
        MessageNodeType, ModifierNode, NumberNode, ObjectNode, OptionNode, Parsed, StructNode,
        SyntaxTree, SyntaxTreeBuilder, TypeRefNode, VariantNode,
    },
    error::{ProtocolErrorExt, SemanticError, SyntaxError},
    symbols::{
        ApiStatus, ArraySymbol, BitsetSymbol, BitsetValueSymbol, EnumSymbol, F32_ID, F64_ID,
        FieldMetadata, FieldSymbol, FieldType, FlagsSymbol, HeapArraySymbol, I8_ID, I16_ID, I32_ID,
        I64_ID, I128_ID, LayoutEntry, MessageSymbol, MessageSymbolType, Number, ObjectMetadata,
        ObjectSymbol, ObjectViewSymbol, PrimitiveRepr, SerializationLayout, SpecialType,
        StreamMetadata, StreamView, StructSymbol, T_I8_ID, T_I16_ID, T_I32_ID, T_I64_ID, T_I128_ID,
        T_U8_ID, T_U16_ID, T_U32_ID, T_U64_ID, T_U128_ID, Type, U8_ID, U16_ID, U32_ID, U64_ID,
        U128_ID, VariantSymbol, get_builtin_type_name,
    },
    table::{FinishedSymbolTable, SymbolTable, TypeId, TypeMeta},
    tokenizer::Span,
    utils::{
        Access, Direction, Size,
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

pub struct Context {
    scope: Vec<Scope>,
    diag: Diagnostics,
    pool: StringPool,
    table: SymbolTable,
    messages: Vec<MessageSymbol>,
    kind: Option<u8>,
    too_many_messages_reported: bool,
}

impl Context {
    fn new(types: u16, diag: Diagnostics) -> Self {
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
            let ident = get_ident_or!(node.kind.ident(), context, continue);
            let id = ident.value.intern(&mut context.pool);
            if context.table.contains_name(id) {
                break;
            }

            let a = *map.get(root_ident.value).unwrap();
            let b = *map.get(ident.value).unwrap();
            graph.add_edge(a, b, ());
        }
    }

    (transform, graph)
}

fn resolve_option_list(context: &mut Context, nodes: &[OptionNode<'_>]) -> Box<[StringId]> {
    context.push_scope();

    let mut options = Vec::with_capacity(nodes.len());
    for root in nodes {
        let ident = root.ident.value.intern(&mut context.pool);
        if context.contains_name_in_scope(&root.ident) {
            continue;
        }

        options.push(ident);
    }

    context.pop_scope();
    options.into_boxed_slice()
}

fn get_flags_type_metadata(diag: &mut Diagnostics, options_count: usize) -> TypeMeta {
    let bits = options_count;
    let bytes = bits.div_ceil(8);
    match bytes {
        0 => diag.report_err(SemanticError::InvalidSize { actual: 0 }),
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

        let options = resolve_option_list(context, &root.options);
        context.table.register_type(
            get_flags_type_metadata(&mut context.diag, root.options.len()),
            Type::Flags(FlagsSymbol {
                ident: ident.value.intern(&mut context.pool),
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
        let VariantNode { ident, value } = root;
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

                variants.push(VariantSymbol {
                    ident: ident_id,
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
            context
                .diag
                .report_err::<()>(SemanticError::InvalidSize { actual: 0 });
        }

        let repr = match &root.modifier.ident {
            Parsed::Ok(node) => PrimitiveRepr::try_from(node.value).or_recover(&mut context.diag),
            &Parsed::Broken(span) => {
                context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: "identifier",
                    span: span.into(),
                });
                recovery_repr(root.variants.len())
            }
        };

        let attributes = resolve_attribute_list(context, &root.attributes);
        //TODO: attributes support
        let symbol = EnumSymbol {
            ident: ident.value.intern(&mut context.pool),
            repr,
            variants: resolve_variants(context, &root.variants, repr),
            builtin: attributes.builtin,
        };
        context.table.register_type(
            symbol.meta().or_recover(&mut context.diag),
            Type::Enum(symbol),
        );
    }
}

const fn is_numeric_type(type_id: TypeId) -> bool {
    matches!(
        type_id,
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
    )
}

const fn recover_bitset_value_repr_from_width(width: u64) -> TypeId {
    match width {
        0..=8 => T_U8_ID,
        9..16 => T_U16_ID,
        16..32 => T_U32_ID,
        32..64 => T_U64_ID,
        _ => T_U128_ID,
    }
}

fn resolve_bitset_values(
    context: &mut Context,
    nodes: &[BitsetValueNode<'_>],
) -> (u64, Box<[BitsetValueSymbol]>) {
    context.push_scope();

    let mut values = Vec::with_capacity(nodes.len());
    let mut total_bits = 0;
    for root in nodes {
        if context.contains_name_in_scope(&root.ident) {
            continue;
        }

        let width_node = get_number_or!(&root.kind.width, context, continue);
        let width = width_node.value.parse::<u64>().unwrap();

        if width == 0 {
            context
                .diag
                .report_err::<()>(SemanticError::ZeroBitsetValueWidth {
                    span: width_node.span.into(),
                });
            continue;
        }

        let mut has_error = false;
        let repr = match &root.kind.ident {
            Parsed::Ok(node) => {
                if let Some(t) = context
                    .table
                    .get_type_by_name(node.value.intern(&mut context.pool))
                {
                    if is_numeric_type(t) {
                        t
                    } else {
                        has_error = true;
                        context.diag.report_err(SemanticError::ForbiddenType {
                            span: node.span.into(),
                        })
                    }
                } else {
                    has_error = true;
                    context.diag.report_err(SemanticError::ForbiddenType {
                        span: node.span.into(),
                    })
                }
            }
            &Parsed::Broken(span) => {
                has_error = true;
                context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: "identifier",
                    span: span.into(),
                });
                recover_bitset_value_repr_from_width(width)
            }
        };

        if width > repr.size().value() * 8 && !has_error {
            context
                .diag
                .report_err::<()>(SemanticError::BitsetValueExceedsRepr {
                    actual: width,
                    repr: get_builtin_type_name(repr)
                        .resolve(&context.pool)
                        .to_string(),
                    max_possible: repr.size().value() * 8,
                    span: root.kind.span.into(),
                });
            total_bits += 1;
        } else {
            total_bits += width;
        }
        values.push(BitsetValueSymbol {
            ident: root.ident.value.intern(&mut context.pool),
            repr,
            width: width as u8,
        });
    }

    let bytes = total_bits.div_ceil(8);
    let values = if bytes > MAX_PAYLOAD {
        Box::default()
    } else {
        values.into_boxed_slice()
    };

    context.pop_scope();

    (bytes, values)
}

fn resolve_bitsets(context: &mut Context, nodes: &[BitsetNode<'_>]) {
    for root in nodes {
        let ident = get_ident_or!(&root.ident, context, continue);
        if context.contains_name_in_scope(ident) {
            continue;
        }

        let (bytes, values) = resolve_bitset_values(context, &root.values);
        let meta = TypeMeta::try_new(bytes, 1).or_recover(&mut context.diag);
        let meta = if meta.size().value() > MAX_PAYLOAD {
            context.diag.report_err(SemanticError::InvalidSize {
                actual: meta.size().value(),
            })
        } else {
            meta
        };
        context.table.register_type(
            meta,
            Type::Bitset(BitsetSymbol {
                ident: ident.value.intern(&mut context.pool),
                values,
            }),
        );
    }
}

fn resolve_field(context: &mut Context, node: &FieldNode, is_object: bool) -> FieldSymbol {
    let mut heap_ref = false;
    let kind = match &node.kind {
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

            FieldType::Type(
                context
                    .table
                    .get_type_by_name(ident.intern(&mut context.pool))
                    .inspect(|id| {
                        if let Type::Object(s) = context.table.get_type(*id)
                            && s.metadata.heap_ref
                        {
                            heap_ref = true;
                        }
                    })
                    .unwrap_or_else(|| panic!("type {ident} not found")),
            )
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
            let number = match &node.size {
                Parsed::Ok(node) => node.value,
                &Parsed::Broken(span) => {
                    context.diag.report_err::<()>(SyntaxError::UnexpectedToken {
                        expected: "number",
                        span: span.into(),
                    });
                    "0"
                }
            };
            let kind = context
                .table
                .get_type_by_name(ident.intern(&mut context.pool))
                .unwrap();
            let size = number.parse::<u64>().unwrap();
            let len = Size::try_new(size).or_recover(&mut context.diag);
            FieldType::StaticArray(ArraySymbol { kind, len })
        }
        TypeRefNode::DynamicArray(node) => {
            if !is_object {
                todo!("report err")
            }

            let ident = match node.ident() {
                Parsed::Ok(node) => node.value,
                &Parsed::Broken(span) => {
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
            FieldType::HeapArray(HeapArraySymbol { kind })
        }
    };
    FieldSymbol {
        ident: node.ident.value.intern(&mut context.pool),
        kind,
        metadata: FieldMetadata {
            heap_ref,
            padding: false,
        },
    }
}

fn resolve_fields(
    context: &mut Context,
    header: &[FieldSymbol],
    nodes: &[FieldNode],
    max_align: Option<u8>,
    is_object: bool,
) -> Box<[FieldSymbol]> {
    let mut fields = Vec::with_capacity(nodes.len() + header.len());
    let calc = LayoutCalculator::new(
        max_align,
        header
            .iter()
            .copied()
            .chain(nodes.iter().map(|f| resolve_field(context, f, is_object)))
            .collect::<Vec<_>>()
            .into_iter(),
    );

    for (item, _) in calc {
        let symbol = match item {
            LayoutItem::Field(s) => s,
            LayoutItem::Padding { index, size } => FieldSymbol {
                ident: context.pool.get_id_or_add(&format!("__padding{index}")),
                kind: FieldType::StaticArray(ArraySymbol {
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

    fields.into_boxed_slice()
}

fn resolve_struct(context: &mut Context, node: &StructNode) {
    let ident = get_ident_or!(&node.ident, context, return);

    let attributes = resolve_attribute_list(context, &node.attributes);
    //TODO: attributes support
    let fields = resolve_fields(context, &[], &node.fields, None, false);
    let meta = get_meta(None, &fields).or_recover(&mut context.diag);
    if meta.size().value() > 24 {
        context.diag.report_err::<()>(SemanticError::InvalidSize {
            actual: meta.size().value(),
        });
    }
    let s = StructSymbol {
        ident: ident.value.intern(&mut context.pool),
        fields,
        builtin: attributes.builtin,
    };
    context.table.register_type(meta, Type::Struct(s));
}

fn is_heap_ref_field(context: &Context, f: &FieldSymbol) -> bool {
    match &f.kind {
        FieldType::Type(id) => {
            if let Type::Object(s) = context.table.get_type(*id) {
                s.metadata.heap_ref
            } else {
                false
            }
        }
        FieldType::StaticArray(_) | FieldType::Special(_) => false,
        FieldType::HeapArray(_) => true,
    }
}

fn collect_object_metadata(
    context: &mut Context,
    fields: &[FieldSymbol],
    attributes: &[AttributeListNode],
) -> ObjectMetadata {
    let mut metadata = ObjectMetadata::default();
    let attributes = resolve_attribute_list(context, attributes);

    metadata.builtin = attributes.builtin;
    metadata.heap_ref = fields.iter().any(|f| is_heap_ref_field(context, f));

    metadata
}

fn prepare_fields_for_object_view(context: &Context, fields: &mut [FieldSymbol]) {
    for field in fields {
        field.kind = match field.kind {
            t @ FieldType::Type(id) => {
                if let Type::Object(s) = context.table.get_type(id) {
                    FieldType::Type(s.view)
                } else {
                    t
                }
            }
            FieldType::HeapArray(_) => FieldType::Special(SpecialType::Array),
            o => o,
        };
    }
}

fn create_object_view(context: &mut Context, node: &ObjectNode, ident: &str) -> TypeId {
    let mut fields = resolve_fields(context, &[], &node.fields, None, true);
    prepare_fields_for_object_view(context, &mut fields);

    let meta = get_meta(None, &fields).or_recover(&mut context.diag);
    context.table.register_type(
        meta,
        Type::ObjectView(ObjectViewSymbol {
            ident: format!("{ident}View").intern(&mut context.pool),
            fields,
        }),
    )
}

fn resolve_object(context: &mut Context, node: &ObjectNode) {
    let ident = get_ident_or!(&node.ident, context, return);
    let view = create_object_view(context, node, ident.value);
    let fields = resolve_fields(context, &[], &node.fields, None, true);
    let fields = create_original_fields(&fields);
    let metadata = collect_object_metadata(context, &fields, &node.attributes);

    let s = ObjectSymbol {
        ident: ident.value.intern(&mut context.pool),
        metadata,
        fields,
        view,
    };

    context.table.register_type(view.meta(), Type::Object(s));
}

fn resolve_message_modififer(diag: &mut Diagnostics, modifier: &ModifierNode) -> Direction {
    let ident = match &modifier.ident {
        Parsed::Ok(IdentifierNode { value, .. }) => value,
        &Parsed::Broken(span) => {
            diag.report_err::<()>(SyntaxError::UnexpectedToken {
                expected: "identifier",
                span: span.into(),
            });
            "I"
        }
    };

    let span = match &modifier.ident {
        Parsed::Ok(node) => node.span,
        &Parsed::Broken(span) => span,
    };

    match Direction::from_str(ident) {
        Ok(d) => d,
        Err(()) => diag.report_err(SemanticError::UnknownMessageModifier { span: span.into() }),
    }
}

pub fn get_meta(max_size: Option<u8>, fields: &[FieldSymbol]) -> Result<TypeMeta, SemanticError> {
    let mut max_align = 1u64;
    let mut total_size = compute_layout(max_size, fields, |_, l| {
        if l.align > max_align {
            max_align = l.align;
        }
    });

    let tail_padding = (max_align - (total_size % max_align)) % max_align;
    total_size += tail_padding;

    TypeMeta::try_new(total_size, max_align)
}

const MESSAGE_SIZE: u64 = 32;

fn calculate_layout_range(fields: &[FieldSymbol]) -> SerializationLayout {
    let mut layout = SerializationLayout::default();
    let mut array_write = vec![];

    let mut to = 0;

    for field in fields {
        match field.kind {
            FieldType::Type(s) => {
                to += s.size().value();
            }
            FieldType::StaticArray(s) => {
                to += s.total_size();
            }
            FieldType::HeapArray(s) => {
                if to != 0 {
                    layout.push(LayoutEntry::Slice { to, kind: s.kind });
                }

                layout.push(LayoutEntry::ArrayLength { name: field.ident });
                array_write.push(LayoutEntry::ArrayWrite { name: field.ident });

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
    attributes: &Attributes,
) -> StreamMetadata {
    let mut metadata = StreamMetadata::default();

    if attributes.builtin {
        todo!("unsupported attribute");
    }

    for s in fields {
        match s.kind {
            FieldType::Type(id) => {
                let kind = context.table.get_type(id);
                if let Type::Object(o) = kind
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
    let mut fields = resolve_fields(context, &[], &node.fields, None, true);
    prepare_fields_for_object_view(context, &mut fields);

    StreamView {
        ident: format!("{ident}View").intern(&mut context.pool),
        fields,
    }
}

fn resolve_message(context: &mut Context, node: &MessageNode) {
    let ident = get_ident_or!(&node.ident, context, return);
    let attributes = resolve_attribute_list(context, &node.attributes);
    let api = attributes.get_api_status(context);
    let symbol = match node.kind {
        MessageNodeType::Single => {
            let header = message_header(context);
            let fields = resolve_fields(context, &header, &node.fields, Some(32), false);
            let meta = get_meta(Some(MESSAGE_SIZE as u8), &fields).or_recover(&mut context.diag);

            if meta.size().value() > MESSAGE_SIZE {
                context.diag.report_err::<()>(SemanticError::InvalidSize {
                    actual: meta.size().value(),
                });
            }

            MessageSymbol {
                ident: ident.value.intern(&mut context.pool),
                fields,
                direction: resolve_message_modififer(&mut context.diag, &node.modifier),
                kind: 0,
                api,
                message_type: MessageSymbolType::Single,
            }
        }
        MessageNodeType::Stream => {
            let view = create_stream_view(context, node, ident.value);

            let basic_fields = stream_message_fields(context);
            let fields = resolve_fields(context, &[], &node.fields, None, true);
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

    context.messages.push(symbol);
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
                    ComplexType::Object(n) => resolve_object(context, n),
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
                DefineValueNode::String(n) => {
                    name = Some(n.value.to_string());
                }
                DefineValueNode::Number(_) => {
                    todo!("unexpected expression")
                }
            },
            "name" if name.is_some() => {
                todo!("attribute defined multiple times");
            }
            "version" if version.is_none() => match &root.value {
                DefineValueNode::String(n) => {
                    version = Some(parse_version(&mut context.diag, n.value, n.span));
                }
                DefineValueNode::Number(_) => {
                    todo!("unexpected expression")
                }
            },
            "version" if version.is_some() => {
                todo!("attribute defined multiple times");
            }
            "access" if access.is_none() => match &root.value {
                DefineValueNode::String(n) => {
                    access = Some(Access::from_str(n.value).unwrap());
                }
                DefineValueNode::Number(_) => {
                    todo!("unexpected expression")
                }
            },
            "access" if access.is_some() => {
                todo!("attribute defined multiple times");
            }
            "schema" if schema.is_none() => match &root.value {
                DefineValueNode::String(_) => {
                    todo!("unexpected expression")
                }
                DefineValueNode::Number(n) => {
                    schema = Some(n.value.parse::<u32>().unwrap());
                }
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
    pub fn compile(source: &str) -> Result<Self, Diagnostics> {
        let mut diag = Diagnostics::default();
        let tree: SyntaxTree = SyntaxTreeBuilder::new(source).run(&mut diag);
        //if diag.has_errors() {
        //    return Err(diag);
        //}

        let mut context = Context::new(tree.type_count() as u16, diag);
        let directives = resolve_directive_list(&mut context, &tree.directives);
        resolve_flags(&mut context, &tree.flags);
        resolve_enums(&mut context, &tree.enums);
        resolve_bitsets(&mut context, &tree.bitsets);
        resolve_complex_types(&tree, &mut context);

        // Sort by name and API type
        context.messages.sort_by(|a, b| {
            a.ident
                .resolve(&context.pool)
                .cmp(b.ident.resolve(&context.pool))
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

        if context.diag.has_errors() {
            return Err(context.diag);
        }

        Ok(Self {
            name: directives.name,
            version: directives.version,
            access: directives.access,
            schema: directives.schema,
            table: context.table.finish(),
            stable,
            extension,
            experimental,
            pool: context.pool,
        })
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
        match super::SemanticModel::compile(SAMPLE) {
            Ok(model) => {
                dbg!(model);
            }
            Err(d) => {
                d.print(SAMPLE_PATH, SAMPLE);
                panic!();
            }
        }
    }
}
