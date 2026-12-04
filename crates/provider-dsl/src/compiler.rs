use otaru_context::compiler::{
    ContextCompile,
    ContextKey,
    contexts,
    support_path,
    uses_keys,
};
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
use std::collections::HashSet;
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

pub fn register_key(engine: &mut Engine, support: &syn::Path) -> Result<()> {
    let context = support_path(engine)?.clone();
    contexts(engine).register_key(ContextKey {
        name: parse_quote!(Providers),
        id: parse_quote!("okinawa::Providers"),
        ty: parse_quote!(&#support::ProviderMap),
        lookup: parse_quote!(#support::__okinawa_providers),
        pass: parse_quote!(#context::__otaru_shared),
        save: parse_quote!(#support::__okinawa_save_providers),
        restore: parse_quote!(#context::__otaru_borrow_saved),
    })
}

pub fn install(engine: &mut Engine, support: syn::Path) -> Result<()> {
    engine.register_prefix(Provide { support })?;
    Ok(())
}

struct Provide {
    support: syn::Path,
}

#[derive(Clone)]
struct Provision {
    bindings: Vec<(Type, Expr)>,
    body: Block,
}

impl Plugin for Provide {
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
                values.push((key, bindings.parse::<Expr>()?));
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
            .chain(std::iter::once(Fragment::block(&body)))
            .collect::<Vec<_>>();
        Ok(Some(uses_keys(
            Operation::new(Provision { bindings, body }).with_fragments(fragments),
            &["okinawa::Slots", "okinawa::Providers"],
        )))
    }

    fn lower(&self, operation: Provision, cx: &mut CompileContext) -> Result<Expr> {
        let providers = cx.context_key(&parse_quote!(Providers))?;
        let slots = cx.context_key(&parse_quote!(Slots))?;
        let child = generated("provided");
        let entry = providers.binding(&child);
        let parent_lookup = &providers.lookup;
        let slots_lookup = &slots.lookup;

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
        let facade = &self.support;
        cx.emit(
            &parse_quote!(#facade::__okinawa_provide_plugin),
            quote! {
                parent [#parent_lookup] slots [#slots_lookup]
                bindings [#(#bindings)*] values [#values]
                child [#child] entry #entry body #body
            },
        )
    }
}
