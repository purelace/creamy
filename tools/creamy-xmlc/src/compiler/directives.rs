use std::str::FromStr;

use semver::Version;

use crate::{
    Diagnostics, Span,
    ast::{DefineValueNode, DirectiveNode, Parsed},
    error::{Fallback, ProtocolErrorExt, SemanticError, SyntaxError},
    get_ident_or,
    utils::Access,
};

#[derive(Debug)]
#[allow(unused)]
pub struct DirectiveSymbol<T> {
    pub value: T,
    pub value_span: Span,
    pub full_span: Span,
}

impl Fallback for DirectiveSymbol<Access> {
    fn fallback() -> Self {
        Self {
            value: Access::Private,
            value_span: Span::default(),
            full_span: Span::default(),
        }
    }
}

impl Fallback for DirectiveSymbol<Version> {
    fn fallback() -> Self {
        Self {
            value: Version::new(0, 0, 1),
            value_span: Span::default(),
            full_span: Span::default(),
        }
    }
}

impl Fallback for DirectiveSymbol<u32> {
    fn fallback() -> Self {
        Self {
            value: 1,
            value_span: Span::default(),
            full_span: Span::default(),
        }
    }
}

impl Fallback for DirectiveSymbol<String> {
    fn fallback() -> Self {
        Self {
            value: "@placeholder".to_string(),
            value_span: Span::default(),
            full_span: Span::default(),
        }
    }
}

fn resolve_name(diag: &mut Diagnostics, root: &DirectiveNode) -> DirectiveSymbol<String> {
    match &root.value {
        Parsed::Ok(DefineValueNode::String(node)) => DirectiveSymbol {
            value: node.value.to_string(),
            value_span: node.span,
            full_span: root.span,
        },
        Parsed::Ok(DefineValueNode::Number(node)) => {
            diag.report_err(SemanticError::InvalidDirectiveValue {
                expected: "string",
                span: node.span.into(),
            })
        }
        Parsed::Broken(span) => diag.report_err(SyntaxError::UnexpectedToken {
            expected: "string",
            span: (*span).into(),
        }),
    }
}

fn resolve_version(diag: &mut Diagnostics, root: &DirectiveNode) -> DirectiveSymbol<Version> {
    match &root.value {
        Parsed::Ok(DefineValueNode::String(node)) => DirectiveSymbol {
            value: parse_version(diag, node.value, node.span),
            value_span: node.span,
            full_span: root.span,
        },
        Parsed::Ok(DefineValueNode::Number(node)) => {
            diag.report_err(SemanticError::InvalidDirectiveValue {
                expected: "string",
                span: node.span.into(),
            })
        }
        Parsed::Broken(span) => diag.report_err(SyntaxError::UnexpectedToken {
            expected: "string",
            span: (*span).into(),
        }),
    }
}

fn resolve_access(diag: &mut Diagnostics, root: &DirectiveNode) -> DirectiveSymbol<Access> {
    match &root.value {
        Parsed::Ok(DefineValueNode::String(node)) => DirectiveSymbol {
            value: Access::resolve(node.value, node.span).or_recover(diag),
            value_span: node.span,
            full_span: root.span,
        },
        Parsed::Ok(DefineValueNode::Number(node)) => {
            diag.report_err(SemanticError::InvalidDirectiveValue {
                expected: "string",
                span: node.span.into(),
            })
        }
        Parsed::Broken(span) => diag.report_err(SyntaxError::UnexpectedToken {
            expected: "string",
            span: (*span).into(),
        }),
    }
}

fn resolve_schema(diag: &mut Diagnostics, root: &DirectiveNode) -> DirectiveSymbol<u32> {
    match &root.value {
        Parsed::Ok(DefineValueNode::String(node)) => {
            diag.report_err(SemanticError::InvalidDirectiveValue {
                expected: "number",
                span: node.span.into(),
            })
        }
        Parsed::Ok(DefineValueNode::Number(node)) => DirectiveSymbol {
            value: node.value.parse::<u32>().unwrap(),
            value_span: node.span,
            full_span: root.span,
        },
        Parsed::Broken(span) => diag.report_err(SyntaxError::UnexpectedToken {
            expected: "number",
            span: (*span).into(),
        }),
    }
}

fn parse_version(diag: &mut Diagnostics, value: &str, span: Span) -> Version {
    Version::from_str(value)
        .map_err(|_| SemanticError::InvalidVersionFormat { span: span.into() })
        .or_recover(diag)
}

pub struct Directives {
    pub name: DirectiveSymbol<String>,
    pub version: DirectiveSymbol<Version>,
    pub access: DirectiveSymbol<Access>,
    pub schema: DirectiveSymbol<u32>,
}

pub fn resolve_directive_list(diag: &mut Diagnostics, nodes: &[DirectiveNode]) -> Directives {
    let mut name = None;
    let mut version = None;
    let mut access = None;
    let mut schema = None;

    for root in nodes {
        let ident = get_ident_or!(&root.ident, diag, continue);
        match ident.value {
            "name" if name.is_none() => {
                name = Some(resolve_name(diag, root));
            }
            "name" if name.is_some() => {
                diag.report_err::<()>(SemanticError::ItemDefinedMultipleTimes {
                    name: "name".to_string(),
                    span: root.span.into(),
                });
            }
            "version" if version.is_none() => {
                version = Some(resolve_version(diag, root));
            }
            "version" if version.is_some() => {
                diag.report_err::<()>(SemanticError::ItemDefinedMultipleTimes {
                    name: "version".to_string(),
                    span: root.span.into(),
                });
            }
            "access" if access.is_none() => {
                access = Some(resolve_access(diag, root));
            }
            "access" if access.is_some() => {
                diag.report_err::<()>(SemanticError::ItemDefinedMultipleTimes {
                    name: "access".to_string(),
                    span: root.span.into(),
                });
            }
            "schema" if schema.is_none() => {
                schema = Some(resolve_schema(diag, root));
            }
            "schema" if schema.is_some() => {
                diag.report_err::<()>(SemanticError::ItemDefinedMultipleTimes {
                    name: "schema".to_string(),
                    span: root.span.into(),
                });
            }
            _ => {
                diag.report_err::<()>(SemanticError::UnknownDirective {
                    span: ident.span.into(),
                });
            }
        }
    }

    let name = if let Some(name) = name {
        name
    } else {
        diag.report_err(SemanticError::MissingDirective { name: "name" })
    };

    let version = if let Some(version) = version {
        version
    } else {
        diag.report_err(SemanticError::MissingDirective { name: "version" })
    };

    let access = if let Some(access) = access {
        access
    } else {
        diag.report_err(SemanticError::MissingDirective { name: "access" })
    };

    let schema = if let Some(schema) = schema {
        schema
    } else {
        diag.report_err(SemanticError::MissingDirective { name: "schema" })
    };

    Directives {
        name,
        version,
        access,
        schema,
    }
}
