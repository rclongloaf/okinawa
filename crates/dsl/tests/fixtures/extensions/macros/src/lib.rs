use extension_keys::{
    ExtraSlots,
    Locale,
};
use otaru::prelude::context_dsl::compiler::{
    ContextFragmentExt,
    ContextKeyRef,
};
use otaru::prelude::{
    CompileContext,
    Engine,
    ExprTransformPlugin,
    Fragment,
    Operation,
    ParseContext,
    PrefixPlugin,
    TransformContext,
    context_dsl as context,
    finish,
};
use proc_macro::TokenStream;
use quote::quote;

otaru_context::declare_context_key!(ExtraSlots);
otaru_context::declare_context_key!(Locale);
use syn::{
    Block,
    Expr,
    Result,
    parse::ParseStream,
    parse_quote,
};

struct PlusOne;

impl PrefixPlugin for PlusOne {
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
        cx.emit(&parse_quote!(crate::__widget_runtime::emit), quote!(#body))
    }
}

struct SplitContext;

impl PrefixPlugin for SplitContext {
    type Parsed = (Block, Block);

    fn block_form(&self) -> bool {
        true
    }

    fn keyword(&self) -> &'static str {
        "split_context"
    }

    fn parse(
        &self,
        input: ParseStream<'_>,
        cx: &ParseContext<'_>,
    ) -> Result<Option<Operation<Self::Parsed>>> {
        if !input.peek(syn::token::Brace) {
            return Ok(None);
        }
        let left = cx.block(input)?;
        let right = cx.block(input)?;
        let fragments = [
            Fragment::block(&left).rebinds::<ExtraSlots>(),
            Fragment::block(&right).rebinds::<Locale>(),
        ];
        Ok(Some(
            Operation::new((left, right)).with_fragments(fragments),
        ))
    }

    fn lower(&self, (left, right): Self::Parsed, cx: &mut CompileContext<'_>) -> Result<Expr> {
        let left = cx.block_plan(left)?;
        let right = cx.block_plan(right)?;
        cx.emit(
            &parse_quote!(crate::__split_runtime::emit),
            quote!(left #left right #right),
        )
    }
}

struct TraceBranches;

impl ExprTransformPlugin for TraceBranches {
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
    let slots = okinawa_dsl_standard::installed_plugins(&engine)?.slot_control_flow;
    let trace = engine.register_transform(TraceBranches);
    engine.before(trace, slots)?;
    engine.register_prefix(PlusOne)?;
    engine.register_prefix(SplitContext)?;
    Ok(engine)
}

context::declare_context_block_macro!(engine, custom_dsl);

#[doc(hidden)]
#[proc_macro]
pub fn __extension_context_host(input: TokenStream) -> TokenStream {
    finish(
        engine()
            .and_then(|engine| context::frontend::expand_host(&engine, "custom_dsl", input.into())),
    )
    .into()
}

struct InlineScope;

impl PrefixPlugin for InlineScope {
    type Parsed = syn::Block;

    fn block_form(&self) -> bool {
        true
    }
    fn keyword(&self) -> &'static str {
        "restartable"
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

fn inline_scope_engine() -> Result<Engine> {
    let mut engine = engine()?;
    let scope = okinawa_dsl_standard::installed_plugins(&engine)?.restartable;
    engine.replace_prefix(scope, InlineScope)?;
    Ok(engine)
}

context::declare_context_block_macro!(inline_scope_engine, inline_scope);

fn two_slot_keys() -> Result<Engine> {
    let mut engine = engine()?;
    let slots = okinawa_dsl_standard::installed_plugins(&engine)?.slot_control_flow;
    let facade = context::compiler::facade_path(&engine)?;
    let slots_runtime = parse_quote!(#facade::__slots_dsl);
    let extra = ContextKeyRef::of::<ExtraSlots>(parse_quote!(crate::ExtraSlots));
    let extra =
        okinawa_slots_dsl::compiler::install_control_flow(&mut engine, extra, slots_runtime);
    engine.before(slots, extra)?;
    Ok(engine)
}

context::declare_context_block_macro!(two_slot_keys, view_with_two_slot_keys);
