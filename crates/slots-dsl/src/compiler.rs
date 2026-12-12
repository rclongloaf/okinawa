use std::collections::HashSet;

use okinawa_dsl_keys::Slots;
use otaru_context_dsl::compiler::{
    ContextCompile,
    ContextEffects,
    ContextFragmentExt,
    ContextKeyRef,
    capture_plan,
};
use otaru_engine::{
    CompileContext,
    Engine,
    Fragment,
    Operation,
    ParseContext,
    PluginId,
    PrefixPlugin,
    binding_name,
    generated,
    take_word,
};
use proc_macro2::{
    TokenStream,
    TokenTree,
};
use quote::quote;
use syn::{
    Block,
    Error,
    Expr,
    Ident,
    Result,
    Token,
    bracketed,
    parenthesized,
    parse::ParseStream,
    parse_quote,
    punctuated::Punctuated,
};

mod control_flow;
mod keyed;
pub use control_flow::install_control_flow;
pub use keyed::{
    KeyedContext,
    install_key,
    install_keyed_loops,
};

pub fn install(engine: &mut Engine, facade: syn::Path, runtime: syn::Path) -> Result<PluginId> {
    let slots = ContextKeyRef::of::<Slots>(parse_quote!(#facade::Slots));
    engine.register_prefix(Remember {
        slots: slots.clone(),
        runtime: runtime.clone(),
    })?;
    engine.register_prefix(Lifecycle {
        slots: slots.clone(),
        runtime: runtime.clone(),
    })?;
    engine.register_prefix(Reset {
        slots: slots.clone(),
        runtime: runtime.clone(),
    })?;
    install_key(engine, slots.clone(), runtime.clone())?;
    install_keyed_loops(engine, slots.clone(), runtime.clone());
    Ok(install_control_flow(engine, slots, runtime))
}

#[derive(Clone)]
struct CachedBody {
    keys: RememberKeys,
    body: Block,
}

#[derive(Clone)]
enum RememberKeys {
    All,
    Explicit(Vec<Ident>),
}

struct Remember {
    slots: ContextKeyRef,
    runtime: syn::Path,
}

impl PrefixPlugin for Remember {
    type Parsed = CachedBody;
    fn keyword(&self) -> &'static str {
        "remember"
    }
    fn block_form(&self) -> bool {
        true
    }

    fn parse(
        &self,
        input: ParseStream,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<CachedBody>>> {
        parse_cached(input, cx)
    }

    fn lower(&self, operation: CachedBody, cx: &mut CompileContext) -> Result<Expr> {
        lower_cached(operation, cx, &self.slots, &self.runtime, false)
    }
}

fn parse_cached(
    input: ParseStream,
    cx: &ParseContext<'_>,
) -> Result<Option<Operation<CachedBody>>> {
    let prefix = input.fork();
    if prefix.peek(syn::token::Bracket) {
        let _: TokenTree = prefix.parse()?;
    } else if !take_word(&prefix, "all")? {
        return Ok(None);
    }
    if !prefix.peek(syn::token::Brace) {
        return Ok(None);
    }
    let keys = if take_word(input, "all")? {
        RememberKeys::All
    } else {
        let content;
        bracketed!(content in input);
        RememberKeys::Explicit(
            Punctuated::<Ident, Token![,]>::parse_terminated(&content)?
                .into_iter()
                .collect(),
        )
    };
    let body = cx.block(input)?;
    let mut fragments = match &keys {
        RememberKeys::Explicit(names) => names
            .iter()
            .map(|name| Fragment::expression(&parse_quote!(#name)))
            .collect(),
        RememberKeys::All => Vec::new(),
    };
    fragments.push(Fragment::block(&body).in_callback());
    Ok(Some(
        Operation::new(CachedBody { keys, body })
            .with_fragments(fragments)
            .annotate(ContextEffects::new().reads::<Slots>()),
    ))
}

fn lower_cached(
    operation: CachedBody,
    cx: &mut CompileContext,
    slots: &ContextKeyRef,
    runtime: &syn::Path,
    lifecycle: bool,
) -> Result<Expr> {
    let CachedBody { keys, body } = operation;
    let all = matches!(keys, RememberKeys::All);
    let keys = match keys {
        RememberKeys::All => {
            let analysis = cx.captures(&body).require_complete()?;
            if let Some((name, _)) = analysis.writes.first() {
                return Err(Error::new(
                    name.span(),
                    "cannot mutate an outer binding from a memoized constructor",
                ));
            }
            analysis.bindings
        }
        RememberKeys::Explicit(keys) => keys,
    };
    let mut seen = HashSet::new();
    for key in &keys {
        if !seen.insert(binding_name(key)) {
            return Err(Error::new(key.span(), "duplicate remember key"));
        }
    }

    cx.check_boundary(&body)?;
    let expression: Expr = parse_quote!(#body);
    let uses_slots = cx.context_use(&expression, slots);
    let invalid = Error::new_spanned(
        expression,
        "remember constructors cannot use slots from the enclosing session",
    );
    if uses_slots.known_value() == Some(true) {
        return Err(invalid);
    }
    let captures = if all {
        capture_plan(cx, &body, &[slots.id()])
    } else {
        TokenStream::new()
    };
    let body = if lifecycle {
        parse_quote!({ #runtime::__LifecycleObserverHolder::new(#body) })
    } else {
        body
    };
    let body = cx.without_local_bindings(|cx| cx.block_plan(body))?;
    let diagnostic = invalid.into_compile_error();
    let predicate = uses_slots.prepare(cx);
    let payload = if all {
        quote!(all [#(#keys),*] contexts #captures body #body)
    } else {
        quote!(explicit [#(#keys),*] body #body)
    };
    let lookup = slots.lookup();
    let remembered = cx.emit(
        &parse_quote!(#runtime::__okinawa_remember_plugin),
        quote!(check #predicate error {#diagnostic} constructor { slots [#lookup] #payload }),
    )?;
    if lifecycle {
        let name = generated("observer");
        Ok(parse_quote!({
            let #name = #remembered;
            #runtime::__LifecycleOccurrence::occur(&#name);
            #name
        }))
    } else {
        Ok(remembered)
    }
}

struct Lifecycle {
    slots: ContextKeyRef,
    runtime: syn::Path,
}

impl PrefixPlugin for Lifecycle {
    type Parsed = CachedBody;
    fn keyword(&self) -> &'static str {
        "lifecycle"
    }
    fn block_form(&self) -> bool {
        true
    }

    fn parse(
        &self,
        input: ParseStream,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<CachedBody>>> {
        parse_cached(input, cx)
    }

    fn lower(&self, operation: CachedBody, cx: &mut CompileContext) -> Result<Expr> {
        lower_cached(operation, cx, &self.slots, &self.runtime, true)
    }
}

#[derive(Clone)]
struct KeyBlock {
    key: Expr,
    body: Block,
}

fn parse_key_block(input: ParseStream, cx: &ParseContext<'_>) -> Result<Option<KeyBlock>> {
    let fork = input.fork();
    if !fork.peek(syn::token::Paren) {
        return Ok(None);
    }
    let _: TokenTree = fork.parse()?;
    if !fork.peek(syn::token::Brace) {
        return Ok(None);
    }
    let key;
    parenthesized!(key in input);
    let key = cx.expression(key.parse::<TokenStream>()?)?;
    let body = cx.block(input)?;
    Ok(Some(KeyBlock { key, body }))
}

struct Reset {
    slots: ContextKeyRef,
    runtime: syn::Path,
}

impl PrefixPlugin for Reset {
    type Parsed = KeyBlock;
    fn keyword(&self) -> &'static str {
        "reset"
    }
    fn block_form(&self) -> bool {
        true
    }

    fn parse(
        &self,
        input: ParseStream,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<KeyBlock>>> {
        Ok(parse_key_block(input, cx)?.map(|block| {
            let fragments = [
                Fragment::expression(&block.key),
                Fragment::block(&block.body).rebinds_key(&self.slots),
            ];
            Operation::new(block)
                .with_fragments(fragments)
                .annotate(ContextEffects::new().reads::<Slots>())
        }))
    }

    fn lower(&self, operation: KeyBlock, cx: &mut CompileContext) -> Result<Expr> {
        let key = cx.expression_plan(operation.key)?;
        let body = cx.block_plan(operation.body)?;
        let runtime = &self.runtime;
        let lookup = self.slots.lookup();
        cx.emit(
            &parse_quote!(#runtime::__okinawa_reset_plugin),
            quote!(slots [#lookup] key #key body #body),
        )
    }
}
