use otaru::prelude::context::compiler::{
    ContextKey,
    contexts,
};
use otaru::prelude::{
    CompileContext,
    Engine,
    ExprTransform,
    Fragment,
    Operation,
    ParseContext,
    Plugin,
    TransformContext,
    context,
    finish,
};
use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Expr,
    Result,
    parse::ParseStream,
    parse_quote,
};

struct PlusOne;

impl Plugin for PlusOne {
    type Parsed = syn::Block;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        "plus_one"
    }

    fn parse(
        &self,
        input: ParseStream<'_>,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<Self::Parsed>>> {
        if !input.peek(syn::token::Brace) {
            return Ok(None);
        }
        let body = cx.block(input)?;
        let fragment = Fragment::block(&body);
        Ok(Some(Operation::new(body).with_fragments([fragment])))
    }

    fn lower(&self, body: Self::Parsed, cx: &mut CompileContext<'_>) -> Result<Expr> {
        let body = cx.block_plan(body)?;
        cx.emit(&parse_quote!(crate::__fixture_plus_one), quote!(#body))
    }
}

struct TraceBranches;

impl ExprTransform for TraceBranches {
    fn name(&self) -> &'static str {
        "fixture.trace_branches"
    }

    fn accepts(&self, expr: &Expr, _cx: &CompileContext<'_>) -> bool {
        matches!(expr, Expr::If(value) if matches!(value.cond.as_ref(),
            Expr::Path(path) if path.path.is_ident("traced")
        ))
    }

    fn transform(&self, expr: &mut Expr, _: &mut TransformContext<'_, '_>) -> Result<()> {
        if let Expr::If(branch) = expr {
            branch
                .then_branch
                .stmts
                .insert(0, parse_quote!(events.push(0);));
            if let Some((_, other)) = &mut branch.else_branch
                && let Expr::Block(other) = other.as_mut()
            {
                other.block.stmts.insert(0, parse_quote!(events.push(1);));
            }
        }
        Ok(())
    }
}

fn engine() -> Result<Engine> {
    let mut engine = okinawa_dsl_standard::standard_for_caller()?;
    contexts(&mut engine).register_key(ContextKey {
        name: parse_quote!(Locale),
        id: parse_quote!("fixture::Locale"),
        ty: parse_quote!(&str),
        lookup: parse_quote!(crate::__fixture_locale),
        pass: parse_quote!(crate::__locale_pass),
        save: parse_quote!(crate::__locale_save),
        restore: parse_quote!(crate::__locale_restore),
    })?;
    let framework = context::compiler::support_path(&engine)?.clone();
    contexts(&mut engine).register_key(ContextKey {
        name: parse_quote!(ExtraSlots),
        id: parse_quote!("fixture::ExtraSlots"),
        ty: parse_quote!(&mut #framework::SlotGroupSession),
        lookup: parse_quote!(crate::__fixture_extra_slots),
        pass: parse_quote!(#framework::__otaru_mut),
        save: parse_quote!(#framework::__otaru_no_snapshot),
        restore: parse_quote!(#framework::__otaru_no_snapshot),
    })?;
    contexts(&mut engine).register_schema("WithExtraSlots", &["Slots", "ExtraSlots", "Locale"])?;
    contexts(&mut engine).register_schema("ExtraSlotsOnly", &["ExtraSlots"])?;
    let slots = okinawa_dsl_standard::installed_plugins(&engine)?.slot_control_flow;
    let trace = engine.register_transform(TraceBranches);
    engine.before(trace, slots)?;
    contexts(&mut engine).register_schema("Localized", &["Locale", "Slots"])?;
    contexts(&mut engine).register_schema("LocaleOnly", &["Locale"])?;
    engine.register_prefix(PlusOne)?;
    Ok(engine)
}

context::declare_macros!(engine, attribute_name = widget, block_name = view);

struct InlineScope;

impl Plugin for InlineScope {
    type Parsed = syn::Block;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        "scope"
    }

    fn parse(
        &self,
        input: ParseStream<'_>,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<Self::Parsed>>> {
        if !input.peek(syn::token::Brace) {
            return Ok(None);
        }
        let body = cx.block(input)?;
        let fragment = Fragment::block(&body);
        Ok(Some(Operation::new(body).with_fragments([fragment])))
    }

    fn lower(&self, body: Self::Parsed, cx: &mut CompileContext<'_>) -> Result<Expr> {
        let body = cx.block_plan(body)?;
        cx.emit(&parse_quote!(crate::__fixture_inline_scope), quote!(#body))
    }
}

#[proc_macro_attribute]
pub fn inline_scope(attributes: TokenStream, item: TokenStream) -> TokenStream {
    finish(engine().and_then(|mut engine| {
        let scope = okinawa_dsl_standard::installed_plugins(&engine)?.scope;
        engine.replace_prefix(scope, InlineScope)?;
        contexts(&mut engine).set_default_schema("Empty")?;
        context::frontend::expand_function(
            &engine,
            "inline_scope",
            "view",
            attributes.into(),
            item.into(),
        )
    }))
    .into()
}

#[proc_macro_attribute]
pub fn widget_with_two_slot_keys(attributes: TokenStream, item: TokenStream) -> TokenStream {
    finish((|| {
        let mut engine = engine()?;
        let slots = okinawa_dsl_standard::installed_plugins(&engine)?.slot_control_flow;
        let extra = contexts(&mut engine).key(&parse_quote!(ExtraSlots))?;
        let support = context::compiler::support_path(&engine)?.clone();
        let extra = okinawa_slots_dsl::compiler::install_control_flow(&mut engine, extra, support);
        engine.before(slots, extra)?;
        context::frontend::expand_function(
            &engine,
            "widget_with_two_slot_keys",
            "view",
            attributes.into(),
            item.into(),
        )
    })())
    .into()
}
