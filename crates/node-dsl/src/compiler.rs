use okinawa_dsl_keys::Slots;
use okinawa_scope_dsl::compiler::{
    Boundary,
    lower_boundary,
    parse_boundary,
};
use otaru_context_dsl::compiler::ContextEffects;
use otaru_engine::{
    CompileContext,
    Engine,
    Fragment,
    Operation,
    ParseContext,
    PrefixPlugin,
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

pub fn install(engine: &mut Engine, runtime: syn::Path, scope_runtime: syn::Path) -> Result<()> {
    for kind in [
        NodeKind::Children,
        NodeKind::ChildrenWithResult,
        NodeKind::Value,
        NodeKind::ValueWithResult,
    ] {
        engine.register_prefix(Node {
            kind,
            runtime: runtime.clone(),
            scope_runtime: scope_runtime.clone(),
        })?;
    }
    engine.register_prefix(EmitChild { runtime })?;
    Ok(())
}

struct Children(syn::Ident);

struct Node {
    kind: NodeKind,
    runtime: syn::Path,
    scope_runtime: syn::Path,
}

#[derive(Clone, Copy)]
enum NodeKind {
    Children,
    ChildrenWithResult,
    Value,
    ValueWithResult,
}

impl PrefixPlugin for Node {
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
        parse_boundary(input, cx)
            .map(|op| op.map(|op| op.annotate(ContextEffects::new().reads::<Slots>())))
    }

    fn lower(&self, operation: Boundary, cx: &mut CompileContext) -> Result<Expr> {
        let callee = match self.kind {
            NodeKind::Children | NodeKind::Value => "node",
            NodeKind::ChildrenWithResult | NodeKind::ValueWithResult => "node_with_result",
        };
        let runtime = &self.runtime;
        let scope = &self.scope_runtime;
        let callee = syn::Ident::new(callee, proc_macro2::Span::call_site());
        lower_boundary(
            operation,
            cx,
            &parse_quote!(#scope::__okinawa_scope_boundary),
            &parse_quote!(#runtime::#callee),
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
                let runtime = &self.runtime;
                let body = cx.emit(&parse_quote!(#runtime::__okinawa_node_body), payload)?;
                cx.expression_plan(body)
            },
        )
    }
}

struct EmitChild {
    runtime: syn::Path,
}

impl PrefixPlugin for EmitChild {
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
        emit_child(value, cx, &self.runtime)
    }
}

fn emit_child(value: Expr, cx: &mut CompileContext, runtime: &syn::Path) -> Result<Expr> {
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
        &parse_quote!(#runtime::__okinawa_emit_child),
        quote!(children [#children] value #value),
    )
}
