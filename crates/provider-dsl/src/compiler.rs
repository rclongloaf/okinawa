use std::collections::HashSet;

use okinawa_dsl_keys::{
    Providers,
    Slots,
};
use otaru_context_dsl::compiler::{
    ContextEffects,
    ContextFragmentExt,
    ContextKeyRef,
};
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
    Block,
    Error,
    Expr,
    Result,
    Token,
    Type,
    braced,
    parse::{
        ParseStream,
        Parser,
    },
    parse_quote,
};

pub fn install(engine: &mut Engine, facade: syn::Path, runtime: syn::Path) -> Result<()> {
    engine.register_prefix(Provide { facade, runtime })?;
    Ok(())
}

struct Provide {
    facade: syn::Path,
    runtime: syn::Path,
}

#[derive(Clone)]
struct Provision {
    bindings: Vec<(Type, Expr)>,
    body: Block,
}

impl PrefixPlugin for Provide {
    type Parsed = Provision;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        "provide"
    }

    fn parse(
        &self,
        input: ParseStream,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<Provision>>> {
        let fork = input.fork();
        if !fork.peek(syn::token::Brace) {
            return Ok(None);
        }
        let _bindings;
        braced!(_bindings in fork);
        if !fork.peek(syn::token::Brace) {
            return Ok(None);
        }

        let bindings = cx.normalize_braced(input)?;
        let bindings = (|bindings: ParseStream| {
            if bindings.is_empty() {
                return Err(bindings.error("expected a provider binding"));
            }
            let mut values = Vec::new();
            let mut seen = HashSet::new();
            while !bindings.is_empty() {
                let key = bindings.parse::<Type>()?;
                if !seen.insert(quote!(#key).to_string()) {
                    return Err(Error::new_spanned(key, "duplicate provider key"));
                }
                bindings.parse::<Token![:]>()?;
                values.push((key, cx.rewrite_expression(bindings.parse()?)?));
                if !bindings.is_empty() {
                    bindings.parse::<Token![,]>()?;
                }
            }
            Ok(values)
        })
        .parse2(bindings)?;
        let body = cx.block(input)?;
        let fragments = bindings
            .iter()
            .map(|(_, value)| Fragment::expression(value))
            .chain(std::iter::once(
                Fragment::block(&body).rebinds::<Providers>(),
            ))
            .collect::<Vec<_>>();
        let effects = ContextEffects::new().reads::<Slots>().reads::<Providers>();
        Ok(Some(
            Operation::new(Provision { bindings, body })
                .with_fragments(fragments)
                .annotate(effects),
        ))
    }

    fn lower(&self, operation: Provision, cx: &mut CompileContext) -> Result<Expr> {
        let facade = &self.facade;
        let runtime = &self.runtime;
        let providers = ContextKeyRef::of::<Providers>(parse_quote!(#facade::Providers));
        let slots = ContextKeyRef::of::<Slots>(parse_quote!(#facade::Slots));
        let child = generated("provided");
        let entry = providers.binding(&child);
        let parent_lookup = providers.lookup();
        let slots_lookup = slots.lookup();

        let mut bindings = Vec::new();
        let mut names = Vec::new();
        for (index, (key, expression)) in operation.bindings.into_iter().enumerate() {
            let name = generated(&format!("provider_value_{index}"));
            let value = cx.expression_plan(expression)?;
            bindings.push(quote!((#name [#key] #value)));
            names.push(name);
        }
        // Nested pairs keep the cache key comparable for any number of bindings.
        let values = names.iter().rev().fold(
            quote!(()),
            |tail, name| quote!((::core::clone::Clone::clone(&#name), #tail)),
        );
        let body = cx.block_plan(operation.body)?;
        cx.emit(
            &parse_quote!(#runtime::__okinawa_provide_plugin),
            quote! {
                parent [#parent_lookup] slots [#slots_lookup]
                bindings [#(#bindings)*] values [#values]
                child [#child] entry #entry body #body
            },
        )
    }
}
