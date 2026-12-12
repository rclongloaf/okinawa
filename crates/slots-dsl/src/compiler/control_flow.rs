use otaru_context_dsl::compiler::{
    ContextCompile,
    ContextKeyRef,
};
use otaru_engine::{
    CompileContext,
    Engine,
    ExprTransformPlugin,
    PluginId,
    Predicate,
    TransformContext,
    condition_names,
    pattern_names,
};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Block,
    Error,
    Expr,
    Ident,
    Result,
    parse_quote,
};

/// Apply slot isolation rules to the binding of this specific context key.
pub fn install_control_flow(
    engine: &mut Engine,
    key: ContextKeyRef,
    runtime: syn::Path,
) -> PluginId {
    engine.register_transform(SlotControlFlow { key, runtime })
}

struct SlotControlFlow {
    key: ContextKeyRef,
    runtime: syn::Path,
}

impl ExprTransformPlugin for SlotControlFlow {
    fn name(&self) -> &'static str {
        "slot control flow"
    }

    fn accepts(&self, expr: &Expr, _cx: &CompileContext<'_>) -> bool {
        matches!(expr, Expr::If(_) | Expr::Match(_))
    }

    fn transform(&self, expr: &mut Expr, transform: &mut TransformContext<'_, '_>) -> Result<()> {
        let cx = transform.analysis();
        let key = &self.key;
        let key_lookup = key.lookup();
        let runtime = self.runtime.clone();

        let (body_uses, guard_uses, message) = match expr {
            Expr::If(value) => {
                let then = &value.then_branch;
                let mut names = Vec::new();
                condition_names(&value.cond, &mut names);
                let mut uses = cx.context_use_in(&parse_quote!(#then), key, &names, &[]);
                let guard_uses = cx.context_use(&value.cond, key);
                if let Some((_, other)) = &value.else_branch {
                    uses.or(cx.context_use(other, key));
                }
                (
                    uses,
                    guard_uses,
                    "evaluate slot-dependent conditions before if",
                )
            }
            Expr::Match(value) => {
                let mut uses = Predicate::known(false);
                let mut guards = Predicate::known(false);
                for arm in &value.arms {
                    let mut names = Vec::new();
                    pattern_names(&arm.pat, &mut names);
                    uses.or(cx.context_use_in(&arm.body, key, &names, &arm.attrs));
                    if let syn::Pat::Guard(pattern) = &arm.pat {
                        guards.or(cx.context_use_in(&pattern.guard, key, &names, &arm.attrs));
                    }
                }
                (uses, guards, "match guards cannot use the slot context")
            }
            _ => return Ok(()),
        };

        if body_uses.known_value() == Some(false) && guard_uses.known_value() == Some(false) {
            return Ok(());
        }

        let guard_error = Error::new_spanned(expr, message).into_compile_error();
        transform.decorate(move |expr, cx| {
            let mode = cx.fresh_ident("case_mode");
            let expr = decorate_cases(expr, cx, &key_lookup, &mode)?;
            let wrap = move |mut expr: Expr, cx: &mut CompileContext<'_>| {
                let attributes = take_control_attributes(&mut expr);
                let body = cx.lowered_expression(&expr);
                let guard_uses = guard_uses.prepare(cx);
                let body_uses = body_uses.prepare(cx);
                let emitted = cx.emit(
                    &parse_quote!(#runtime::__okinawa_match_group),
                    quote! {
                        lookup [#key_lookup] mode [#mode] guard #guard_uses guard_error { #guard_error }
                        uses #body_uses body #body
                    },
                )?;
                Ok(with_attributes(emitted, attributes))
            };
            Ok((expr, wrap))
        });
        Ok(())
    }
}

fn decorate_cases(
    mut expr: Expr,
    cx: &mut CompileContext<'_>,
    lookup: &TokenStream,
    mode: &Ident,
) -> Result<Expr> {
    match &mut expr {
        Expr::If(value) => {
            let then = case(cx, lookup, mode, 0, value.then_branch.clone())?;
            value.then_branch = parse_quote!({ #then });
            let (token, branch) = value
                .else_branch
                .take()
                .unwrap_or_else(|| (Default::default(), Box::new(parse_quote!({}))));
            let block = match *branch {
                Expr::Block(inner) if inner.attrs.is_empty() && inner.label.is_none() => {
                    inner.block
                }
                other => parse_quote!({ #other }),
            };
            let other = case(cx, lookup, mode, 1, block)?;
            value.else_branch = Some((token, Box::new(parse_quote!({ #other }))));
        }
        Expr::Match(value) => {
            for (index, arm) in value.arms.iter_mut().enumerate() {
                let body = &arm.body;
                *arm.body = case(cx, lookup, mode, index, parse_quote!({ #body }))?;
                arm.comma = Some(Default::default());
            }
        }
        _ => {
            return Err(Error::new_spanned(
                expr,
                "expected if or match before wrapping slot branches",
            ));
        }
    }
    Ok(expr)
}

fn case(
    cx: &mut CompileContext<'_>,
    lookup: &TokenStream,
    mode: &Ident,
    index: usize,
    block: Block,
) -> Result<Expr> {
    let plan = cx.lowered_block(&block);
    cx.emit(
        &parse_quote!(#mode),
        quote!(lookup [#lookup] index [#index] body #plan),
    )
}

fn take_control_attributes(expr: &mut Expr) -> Vec<syn::Attribute> {
    let attributes = match expr {
        Expr::If(value) => &mut value.attrs,
        Expr::Match(value) => &mut value.attrs,
        Expr::ForLoop(value) => &mut value.attrs,
        Expr::While(value) => &mut value.attrs,
        Expr::Loop(value) => &mut value.attrs,
        Expr::Macro(value) => &mut value.attrs,
        _ => return Vec::new(),
    };
    std::mem::take(attributes)
}

fn with_attributes(mut expr: Expr, attributes: Vec<syn::Attribute>) -> Expr {
    if let Expr::Macro(value) = &mut expr {
        value.attrs = attributes;
    }
    expr
}
