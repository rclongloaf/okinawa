//! Proc-macro entry points for the standard dialect.
#![forbid(unsafe_code)]

use okinawa_dsl_keys::{
    Providers,
    Slots,
};
use okinawa_dsl_standard::{
    standard_for_caller,
    standard_for_library_caller,
};
use otaru_context_dsl::frontend;
use otaru_engine::{
    Engine,
    finish,
};
use proc_macro::TokenStream;
#[cfg(feature = "profiling")]
use syn::parse_quote;

otaru_context::declare_context_key!(Providers);
otaru_context::declare_context_key!(Slots);

fn dialect(factory: fn() -> syn::Result<Engine>) -> syn::Result<Engine> {
    #[cfg(feature = "profiling")]
    {
        let mut engine = factory()?;
        let facade = otaru_context_dsl::compiler::facade_path(&engine)?;
        engine.set_profile_hook(parse_quote!(#facade::__okinawa_profile));
        Ok(engine)
    }

    #[cfg(not(feature = "profiling"))]
    factory()
}

#[proc_macro]
pub fn compose(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_caller)
            .and_then(|engine| frontend::expand_block(&engine, input.into())),
    )
    .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __library_compose(input: TokenStream) -> TokenStream {
    finish(
        dialect(standard_for_library_caller)
            .and_then(|engine| frontend::expand_block(&engine, input.into())),
    )
    .into()
}
