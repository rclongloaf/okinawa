use okinawa_scope_dsl::compiler::{
    Boundary,
    lower_boundary,
    parse_boundary,
};
use otaru_context::compiler::uses_keys;
use otaru_engine::{
    CompileContext,
    Engine,
    Fragment,
    Operation,
    ParseContext,
    Plugin,
    generated,
};
use quote::quote;
use syn::{
    Error,
    Expr,
    Result,
    parse::ParseStream,
    parse_quote,
};

pub fn install(engine: &mut Engine, support: syn::Path, scope_support: syn::Path) -> Result<()> {
    for kind in [
        NodeKind::Children,
        NodeKind::ChildrenWithResult,
        NodeKind::Value,
        NodeKind::ValueWithResult,
    ] {
        engine.register_prefix(Node {
            kind,
            support: support.clone(),
            scope_support: scope_support.clone(),
        })?;
    }
    engine.register_prefix(EmitChild { support })?;
    Ok(())
}

struct Children(syn::Ident);

struct Node {
    kind: NodeKind,
    support: syn::Path,
    scope_support: syn::Path,
}

#[derive(Clone, Copy)]
enum NodeKind {
    Children,
    ChildrenWithResult,
    Value,
    ValueWithResult,
}

impl Plugin for Node {
    type Parsed = Boundary;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        match self.kind {
            NodeKind::Children => "node",
            NodeKind::ChildrenWithResult => "node_with_result",
            NodeKind::Value => "node_value",
            NodeKind::ValueWithResult => "node_value_with_result",
        }
    }

    fn parse(
        &self,
        input: ParseStream,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<Boundary>>> {
        parse_boundary(input, cx).map(|op| op.map(|op| uses_keys(op, &["okinawa::Slots"])))
    }

    fn lower(&self, operation: Boundary, cx: &mut CompileContext) -> Result<Expr> {
        let callee = match self.kind {
            NodeKind::Children | NodeKind::Value => "node",
            NodeKind::ChildrenWithResult | NodeKind::ValueWithResult => "node_with_result",
        };
        let support = &self.support;
        let scope = &self.scope_support;
        let callee = syn::Ident::new(callee, proc_macro2::Span::call_site());
        lower_boundary(
            operation,
            cx,
            &parse_quote!(#scope::__okinawa_scope_plugin),
            &parse_quote!(#support::#callee),
            |cx, body| {
                let payload = match self.kind {
                    NodeKind::Children | NodeKind::ChildrenWithResult => {
                        let children = generated("node_children");
                        let body = cx.with_local_binding(Children(children.clone()), |cx| {
                            cx.block_plan(body)
                        })?;
                        let kind = match self.kind {
                            NodeKind::Children => quote!(children),
                            _ => quote!(children_with_result),
                        };
                        quote!(#kind [#children] body #body)
                    }
                    NodeKind::Value => {
                        let body = cx.block_plan(body)?;
                        quote!(value body #body)
                    }
                    NodeKind::ValueWithResult => {
                        let body = cx.block_plan(body)?;
                        quote!(value_with_result body #body)
                    }
                };
                let facade = &self.support;
                let body = cx.emit(&parse_quote!(#facade::__okinawa_node_body), payload)?;
                cx.expression_plan(body)
            },
        )
    }
}

struct EmitChild {
    support: syn::Path,
}

impl Plugin for EmitChild {
    type Parsed = Expr;
    fn keyword(&self) -> &'static str {
        "emit"
    }

    fn parse(&self, input: ParseStream, cx: &ParseContext<'_>) -> Result<Option<Operation<Expr>>> {
        let value = if input.peek(syn::token::Brace) {
            let block = cx.block(input)?;
            parse_quote!(#block)
        } else if let Some(operation) = cx.operation(input)? {
            operation
        } else {
            return Ok(None);
        };
        let fragment = Fragment::expression(&value);
        Ok(Some(Operation::new(value).with_fragments([fragment])))
    }

    fn lower(&self, value: Expr, cx: &mut CompileContext) -> Result<Expr> {
        emit_child(value, cx, &self.support)
    }
}

fn emit_child(value: Expr, cx: &mut CompileContext, support: &syn::Path) -> Result<Expr> {
    let children = cx
        .local_binding::<Children>()
        .map(|children| children.0.clone())
        .ok_or_else(|| {
            Error::new_spanned(
                &value,
                "emit requires an enclosing node block in the same scope",
            )
        })?;
    let value = cx.expression_plan(value)?;
    cx.emit(
        &parse_quote!(#support::__okinawa_emit_child),
        quote!(children [#children] value #value),
    )
}
