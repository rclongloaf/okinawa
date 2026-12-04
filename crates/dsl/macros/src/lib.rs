//! Proc-macro entry points for the standard dialect.
#![forbid(unsafe_code)]

use okinawa_dsl_standard::{
    standard_for_caller,
    standard_for_library_caller,
};
use otaru_context::frontend;
use otaru_engine::{
    Engine,
    finish,
};
use proc_macro::TokenStream;

fn dialect(factory: fn() -> syn::Result<Engine>) -> syn::Result<Engine> {
    #[cfg(feature = "profiling")]
    {
        let mut engine = factory()?;
        let facade = otaru_context::compiler::support_path(&engine)?;
        engine.set_profile_hook(syn::parse_quote!(#facade::__okinawa_profile));
        Ok(engine)
    }

    #[cfg(not(feature = "profiling"))]
    factory()
}

macro_rules! entry_points {
    ($(#[$attr:meta])* $attribute:ident, $block:ident, $factory:path) => {
        $(#[$attr])*
        #[proc_macro_attribute]
        pub fn $attribute(attrs: TokenStream, item: TokenStream) -> TokenStream {
            finish(dialect($factory).and_then(|engine| {
                frontend::expand_function(&engine, "composable", "compose", attrs.into(), item.into())
            }))
            .into()
        }

        $(#[$attr])*
        #[proc_macro]
        pub fn $block(input: TokenStream) -> TokenStream {
            finish(dialect($factory).and_then(|engine| {
                frontend::expand_block(&engine, "compose", input.into())
            }))
            .into()
        }
    };
}

entry_points!(composable, compose, standard_for_caller);
entry_points!(
    #[doc(hidden)]
    __library_composable,
    __library_compose,
    standard_for_library_caller
);
