//! Proc-macro entry points for the standard dialect.
#![forbid(unsafe_code)]

use okinawa_dsl_keys::{
    Providers,
    Slots,
};
use okinawa_dsl_standard::{
    facades_for_caller,
    facades_for_library_caller,
    standard_for_caller,
    standard_for_library_caller,
};
use otaru_context_dsl::frontend;
use otaru_engine::{
    Engine,
    finish,
};
use proc_macro::{
    TokenStream,
    TokenTree,
};
use proc_macro2::TokenStream as Tokens;
use quote::quote;

otaru_context::declare_context_key!(Providers);
otaru_context::declare_context_key!(Slots);

/// Declare the context of a function or method.
#[proc_macro_attribute]
pub fn context(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(facades_for_caller().map(|(facade, _)| forward_context(facade, args, item))).into()
}

#[doc(hidden)]
#[proc_macro_attribute]
pub fn __library_context(args: TokenStream, item: TokenStream) -> TokenStream {
    finish(facades_for_library_caller().map(|(facade, _)| forward_context(facade, args, item)))
        .into()
}

fn forward_context(facade: syn::Path, args: TokenStream, item: TokenStream) -> Tokens {
    let mut leading = args.clone().into_iter();
    let has_option = matches!(leading.next(), Some(TokenTree::Ident(_)))
        && matches!(leading.next(), Some(TokenTree::Punct(token)) if token.as_char() == '=');
    let args: Tokens = args.into();
    let args = if has_option {
        args
    } else {
        let comma = (!args.is_empty()).then(|| quote!(,));
        quote!(support = #facade::__context_support, facade = #facade #comma #args)
    };
    let item: Tokens = item.into();
    quote!(#[#facade::__context_support::context(#args)] #item)
}

fn dialect(factory: fn() -> syn::Result<Engine>) -> syn::Result<Engine> {
    #[cfg(feature = "profiling")]
    {
        let mut engine = factory()?;
        let facade = otaru_context_dsl::compiler::facade_path(&engine)?;
        engine.set_profile_hook(syn::parse_quote!(#facade::__okinawa_profile));
        Ok(engine)
    }

    #[cfg(not(feature = "profiling"))]
    factory()
}

#[proc_macro]
pub fn compose(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_caller)
            .and_then(|engine| frontend::expand_block(&engine, "compose", input.into())),
    )
    .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __library_compose(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_library_caller)
            .and_then(|engine| frontend::expand_block(&engine, "compose", input.into())),
    )
    .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __okinawa_context_host(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_caller)
            .and_then(|engine| frontend::expand_host(&engine, "compose", input.into())),
    )
    .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __library_context_host(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_library_caller)
            .and_then(|engine| frontend::expand_host(&engine, "compose", input.into())),
    )
    .into()
}
