use okinawa_dsl_standard::standard;
use otaru::prelude::{
    ParsedBlock,
    context_dsl as context,
};
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::HashSet;
use syn::{
    Ident,
    parse_quote,
};

fn block(tokens: TokenStream) -> syn::Result<ParsedBlock> {
    standard(parse_quote!(::okinawa_dsl))?.parse_block(tokens)
}

fn lower(tokens: TokenStream, visible: Vec<Ident>) -> syn::Result<TokenStream> {
    let engine = standard(parse_quote!(::okinawa_dsl))?;
    let body = engine.parse_block(tokens)?;
    engine.plan_block(body, visible).map(|plan| quote!(#plan))
}

fn visible(names: &[&str]) -> HashSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn lexical_analysis_distinguishes_shadowing_patterns_and_nested_closures() {
    let body = block(quote! {
        let (alias, _) = (item, 0);
        let value = 10;
        let callback = move |item| alias + item + value + outside;
        match source {
            Some(outside) if outside > threshold => callback(outside),
            _ => callback(fallback),
        }
    })
    .unwrap();
    let names = body
        .captures(visible(&[
            "item",
            "value",
            "outside",
            "source",
            "threshold",
            "fallback",
        ]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(
        names.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["item", "outside", "source", "threshold", "fallback"]
    );
}

#[test]
fn a_let_initializer_reads_the_previous_binding_before_shadowing_it() {
    let body = block(quote! { let item = item + 1; item }).unwrap();
    let names = body
        .captures(visible(&["item"]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(names.len(), 1);
}

#[test]
fn lexical_analysis_reports_opaque_code_and_outer_writes() {
    use otaru_engine::CaptureWrite;
    for tokens in [
        quote! { format!("{value}") },
        quote! { #[cfg(any())] let x = value; },
    ] {
        let body = block(tokens).unwrap();
        assert_eq!(body.captures(visible(&["value"])).opaque.len(), 1);
    }
    for (tokens, write) in [
        (quote! { value = 4; }, CaptureWrite::Assignment),
        (quote! { value += 4; }, CaptureWrite::CompoundAssignment),
        (quote! { consume(&mut value); }, CaptureWrite::MutableBorrow),
    ] {
        let body = block(tokens).unwrap();
        let analysis = body
            .captures(visible(&["value"]))
            .require_complete()
            .unwrap();
        assert_eq!(analysis.writes, [(parse_quote!(value), write)]);
    }
}

#[test]
fn early_transfers_and_unkeyed_composition_loops_are_diagnosed() {
    for (tokens, expected) in [
        (quote! { restartable { return 4; } }, "callback boundary"),
        (
            quote! { restartable { call(Slots) consume(return 4); } },
            "callback boundary",
        ),
        (
            quote! { node { restartable { emit call(Slots) child(); } } },
            "emit requires an enclosing node block in the same scope",
        ),
        (
            quote! { node { remember [] { emit { child }; }; } },
            "emit requires an enclosing node block in the same scope",
        ),
        (
            quote! { remember all { remember [] { 4 } } },
            "cannot use slots",
        ),
    ] {
        let names: Vec<Ident> = vec![parse_quote!(items)];
        let error = lower(tokens, names).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn call_captures_ordinary_arguments_and_preserves_rust_uses_of_the_word() {
    let body = block(quote! {
        let identity = call::identity;
        let plain = call(input);

        call(Slots) widgets::label::<String>(identity(plain), title)
    })
    .unwrap();

    let names = body
        .captures(visible(&["call", "input", "title"]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(
        names.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["call", "input", "title"]
    );
}

#[test]
fn nested_scope_inputs_are_dependencies_of_the_enclosing_scope() {
    let body = block(quote! {
        restartable (alias = value.clone()) {
            restartable { alias + other }
        }
    })
    .unwrap();
    let names = body
        .captures(visible(&["value", "alias", "other"]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(
        names.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["value", "other"]
    );
}

#[test]
fn block_forms_remain_valid_statements_without_semicolons() {
    let body = "if visible {
            with_context { Providers: &new } { consume(#Providers, #Slots); }
        }
        with_context { Providers: &new } { consume(#Providers, #Slots); }
        restartable (value = 1) { consume(value); }
        finish();"
        .parse()
        .unwrap();
    let lowered = lower(body, vec![parse_quote!(visible)]).unwrap();
    assert!(!lowered.is_empty());
}

#[test]
fn field_colons_allow_dsl_but_path_separators_and_methods_do_not() {
    let body = quote! {
        Result { value: remember all { 3 }, other: restartable { call(Providers) produce() } };
        module::remember { value: 1 };
        object.remember(|| 2);
    };
    let lowered = lower(body, vec![]).unwrap();
    let output = quote!(#lowered).to_string();
    assert!(output.contains("__okinawa_remember_plugin"));
    assert!(output.contains("module :: remember"));
    assert!(output.contains("object . remember"));
}

#[test]
fn pure_control_flow_does_not_introduce_callback_boundaries() {
    let body = quote! {
        if missing { return None; }
        let label = match value { Some(value) => value, None => return None };
        Some(label)
    };
    let lowered = lower(body, vec![]).unwrap();
    assert!(
        !quote!(#lowered)
            .to_string()
            .contains("__okinawa_match_group")
    );
}

#[test]
fn profiling_hook_is_opt_in_for_functions_and_scopes() {
    let mut engine = standard(parse_quote!(::okinawa_dsl)).unwrap();
    let function = quote! {
        support [::okinawa_dsl] name [sample] visible []
        body { view! { restartable { 1 } } }
    };
    let unprofiled = context::frontend::expand_host(&engine, "view", function.clone())
        .unwrap()
        .to_string();
    assert!(!unprofiled.contains("profile"));

    engine.set_profile_hook(parse_quote!(crate::record_span));
    let profiled = context::frontend::expand_host(&engine, "view", function)
        .unwrap()
        .to_string();
    assert_eq!(profiled.matches("record_span").count(), 2);
}

#[test]
fn block_forms_allow_match_arms_without_trailing_commas() {
    let body = quote! {
        match value {
            Some(value) => reset(value) {
                with_context { Providers: &new } { restartable { call(Providers) produce(value) } }
            }
            None => remember [] { 0 }
        }
    };
    let lowered = lower(body, vec![]).unwrap();
    assert!(!lowered.is_empty());
}

#[test]
fn macros_with_explicit_slots_keep_their_branch_isolation() {
    let body = "if visible { let slots = #Slots; opaque!(slots, (value)); }"
        .parse()
        .unwrap();
    let lowered = lower(body, vec![]).unwrap();
    assert!(
        quote!(#lowered)
            .to_string()
            .contains("__okinawa_match_group")
    );
}

#[test]
fn cached_forms_require_an_explicit_key_policy() {
    assert!(block(quote! { remember { 1 } }).is_err());
    assert!(block(quote! { lifecycle { observer() } }).is_err());
    let Err(error) = block(quote! { remember [0] { 1 } }) else {
        panic!("expected invalid keys");
    };
    assert!(error.to_string().contains("expected identifier"), "{error}");
}

#[test]
fn enclosing_scope_observes_initial_captures_as_well_as_explicit_keys() {
    let body = block(quote! {
        remember [key] { key + initial }
        remember [] { borrowed }
    })
    .unwrap();
    let names = body
        .captures(visible(&["key", "initial", "borrowed"]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(
        names.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["key", "initial", "borrowed"]
    );
}

#[test]
fn nested_explicit_composition_context_is_an_enclosing_scope_input() {
    let body = block(quote! {
        with_context { Providers: other_providers } {
            restartable { call(Slots) leaf(value) }
        };
    })
    .unwrap();
    let names = body
        .captures(visible(&["other_providers", "value"]))
        .require_complete()
        .unwrap()
        .bindings;
    assert_eq!(
        names.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["other_providers", "value"]
    );
}

#[test]
fn reserved_names_and_argument_suffixes_report_the_conflicting_syntax() {
    for (tokens, keyword) in [
        (quote! { if restartable { 1 } else { 0 } }, "restartable"),
        (quote! { if cached { 1 } else { 0 } }, "cached"),
    ] {
        let Err(error) = block(tokens) else {
            panic!("expected a reserved name diagnostic");
        };
        assert!(
            error
                .to_string()
                .contains(&format!("the name `{keyword}` is reserved")),
            "{error}"
        );
    }

    let Err(error) = block(quote! { let with = true; if with { 1 } else { 0 } }) else {
        panic!("expected a reserved name diagnostic for with");
    };
    assert!(
        error.to_string().contains("the name `with` is reserved"),
        "{error}"
    );

    block(quote! { let with = true; with }).unwrap();

    let Err(error) = lower(quote! { (1, 2) with { 3 } }, vec![]) else {
        panic!("expected an argument suffix diagnostic");
    };
    assert!(
        error
            .to_string()
            .contains("argument suffix must follow a Rust call"),
        "{error}"
    );

    let Err(error) = block(quote! { let call = 12_u16; call as u32 }) else {
        panic!("expected a reserved name diagnostic for call");
    };
    assert!(
        error.to_string().contains("write call(Key + Set)"),
        "{error}"
    );
}

#[test]
fn with_rejects_unbraced_bodies_even_when_the_expression_contains_a_block() {
    for tokens in [
        quote!(apply(40) with |x| x + { 2 }),
        quote!(call(Slots) apply(40) with |x| x + 2),
    ] {
        let Err(error) = block(tokens) else {
            panic!("expected an unbraced closure body diagnostic");
        };
        assert!(
            error.to_string().contains("expected a braced closure body"),
            "{error}"
        );
    }
}
