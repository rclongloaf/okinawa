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
use otaru_engine::finish;
use proc_macro::TokenStream;

otaru_context::declare_context_key!(Providers);
otaru_context::declare_context_key!(Slots);

#[proc_macro]
pub fn compose(input: TokenStream) -> TokenStream {
    finish(standard_for_caller().and_then(|engine| frontend::expand_block(&engine, input.into())))
        .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __library_compose(input: TokenStream) -> TokenStream {
    finish(
        standard_for_library_caller()
            .and_then(|engine| frontend::expand_block(&engine, input.into())),
    )
    .into()
}
