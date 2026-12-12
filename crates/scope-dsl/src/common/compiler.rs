use okinawa_dsl_keys::Slots;
use otaru_context_dsl::compiler::{
    ContextEffects,
    ContextKeyRef,
    capture_plan,
    facade_path,
};
use std::collections::HashSet;

use otaru_engine::{
    CompileContext,
    Fragment,
    Operation,
    ParseContext,
    PrefixPlugin,
    binding_name,
};
use quote::{
    quote,
    quote_spanned,
};
use syn::{
    Block,
    Error,
    Expr,
    Ident,
    Result,
    Token,
    parse::{
        ParseStream,
        Parser,
    },
    parse_quote,
    spanned::Spanned,
};

pub(crate) struct ScopeBoundary {
    pub(crate) runtime: syn::Path,
    pub(crate) keyword: &'static str,
}

impl PrefixPlugin for ScopeBoundary {
    type Parsed = Boundary;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        self.keyword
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
        let runtime = &self.runtime;
        let runner = Ident::new(self.keyword, proc_macro2::Span::call_site());
        lower_boundary(
            operation,
            cx,
            &parse_quote!(#runtime::__okinawa_scope_boundary),
            &parse_quote!(#runtime::#runner),
            |cx, body| cx.block_plan(body),
        )
    }
}

#[derive(Clone)]
pub struct Boundary {
    body: Block,
    inputs: Option<Vec<(Ident, Expr)>>,
}

/// Parse a boundary with inferred or explicit inputs.
pub fn parse_boundary(
    input: ParseStream,
    cx: &ParseContext<'_>,
) -> Result<Option<Operation<Boundary>>> {
    if input.peek(syn::token::Brace) {
        let body = cx.block(input)?;
        let fragment = Fragment::block(&body).in_callback();
        return Ok(Some(
            Operation::new(Boundary { body, inputs: None }).with_fragments([fragment]),
        ));
    }
    let fork = input.fork();
    if !fork.peek(syn::token::Paren) {
        return Ok(None);
    }
    let _: proc_macro2::TokenTree = fork.parse()?;
    if !fork.peek(syn::token::Brace) {
        return Ok(None);
    }
    let input_tokens = cx.normalize_parenthesized(input)?;
    let inputs = (|content: ParseStream| {
        let mut inputs = Vec::<(Ident, Expr)>::new();
        while !content.is_empty() {
            let name = content.parse::<Ident>()?;
            content.parse::<Token![=]>()?;
            inputs.push((name, cx.rewrite_expression(content.parse()?)?));
            if !content.is_empty() {
                content.parse::<Token![,]>()?;
            }
        }
        Ok(inputs)
    })
    .parse2(input_tokens)?;
    let body = cx.block(input)?;
    let names = inputs.iter().map(|(name, _)| parse_quote!(#name));
    let fragments = inputs
        .iter()
        .map(|(_, expr)| Fragment::expression(expr))
        .chain(std::iter::once(
            Fragment::block(&body).with_bindings(names).in_callback(),
        ))
        .collect::<Vec<_>>();
    Ok(Some(
        Operation::new(Boundary {
            body,
            inputs: Some(inputs),
        })
        .with_fragments(fragments),
    ))
}

/// Plan a recomposable boundary with the caller's body lowering.
pub fn lower_boundary(
    operation: Boundary,
    cx: &mut CompileContext,
    emitter: &syn::Path,
    runner: &syn::Path,
    lower_body: impl FnOnce(&mut CompileContext<'_>, Block) -> Result<otaru_engine::Plan>,
) -> Result<Expr> {
    let Boundary { body, inputs } = operation;
    let inherit_bindings = inputs.is_none();
    let (captures, values) = if let Some(inputs) = inputs {
        let mut seen = HashSet::new();
        let mut captures = Vec::new();
        let mut values = Vec::new();
        for (name, value) in inputs {
            if !seen.insert(binding_name(&name)) {
                return Err(Error::new(name.span(), "duplicate scope input"));
            }
            captures.push(name);
            values.push(cx.expression_plan(value)?);
        }
        (captures, values)
    } else {
        let analysis = cx.captures(&body).require_complete()?;
        if let Some((name, _)) = analysis.writes.first() {
            return Err(Error::new(
                name.span(),
                "cannot mutate an outer binding from a recomposable scope",
            ));
        }
        let values = analysis
            .bindings
            .iter()
            .map(|name| otaru_engine::Plan::raw(quote!(::core::clone::Clone::clone(&#name))))
            .collect();
        (analysis.bindings, values)
    };
    let span = body.span();
    cx.check_boundary(&body)?;
    let facade = facade_path(cx.engine())?;
    let slots = ContextKeyRef::of::<Slots>(parse_quote!(#facade::Slots));
    let contexts = capture_plan(cx, &body, &[slots.id()]);
    let child = cx.fresh_ident("scope_slots");
    let binding = slots.binding(&child);
    let lookup = slots.lookup();
    let body = cx.with_limited_names(&captures, inherit_bindings, |cx| lower_body(cx, body))?;
    let entry = cx.profile_entry(
        quote_spanned!(span=> concat!("scope ", file!(), ":", line!(), ":", column!())),
    );
    cx.emit(
        emitter,
        quote! {
            slots [#lookup] child [#child] binding #binding
            run [#runner] captures [#([#captures] #values)*] entry { #entry } contexts #contexts body #body
        },
    )
}
