use otaru_context::compiler::{
    ContextCompile,
    ContextKey,
    rebinds_key,
};
use otaru_engine::{
    CompileContext,
    Engine,
    ExprTransform,
    Fragment,
    FragmentSyntax,
    Operation,
    ParseContext,
    Plugin,
    PluginId,
    Predicate,
    TransformContext,
    condition_names,
    configuration_attributes,
    expression_attributes,
    pattern_names,
};
use quote::quote;
use syn::{
    Attribute,
    Error,
    Expr,
    Ident,
    Meta,
    Result,
    parse::ParseStream,
    parse_quote,
    visit::{
        self,
        Visit,
    },
};

use super::{
    KeyBlock,
    parse_key_block,
};

/// Install the entry operation for blocks that expose a keyed session.
pub fn install_key(engine: &mut Engine, slots: ContextKey, support: syn::Path) -> Result<PluginId> {
    engine.register_prefix(Key { slots, support })
}

/// Install the loop policy that supplies a keyed session and masks the parent
/// slot binding during repeated execution.
pub fn install_keyed_loops(engine: &mut Engine, slots: ContextKey, support: syn::Path) -> PluginId {
    engine.register_transform(Loops { slots, support })
}

/// Compiler binding for the active keyed pass. Extensions may establish this
/// binding when their generated Rust opens a pass outside a loop.
#[derive(Clone)]
pub struct KeyedContext {
    pub session: Ident,
    pub slots: ContextKey,
}

struct Key {
    slots: ContextKey,
    support: syn::Path,
}

struct KeyEntry;

impl Plugin for Key {
    type Parsed = KeyBlock;

    fn keyword(&self) -> &'static str {
        "key"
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
                Fragment::block(&block.body),
            ];
            // The context extension only needs the ID of the slot binding.
            let id = self.slots.id.clone();
            rebinds_key(
                Operation::new(block)
                    .with_fragments(fragments)
                    .annotate(KeyEntry),
                id,
            )
        }))
    }

    fn lower(&self, operation: KeyBlock, cx: &mut CompileContext<'_>) -> Result<Expr> {
        let binding = cx.local_binding::<KeyedContext>().cloned().ok_or_else(|| {
            Error::new_spanned(
                &operation.key,
                "key requires an enclosing loop in the same execution scope",
            )
        })?;
        let key = cx.expression_plan(operation.key)?;
        let body = cx.block_plan(operation.body)?;
        let guard = cx.fresh_ident("key_slots_guard");
        let slots = cx.fresh_ident("key_slots");
        let context = binding.slots.binding(&slots);
        let group = binding.session;
        let facade = &self.support;
        cx.emit(
            &parse_quote!(#facade::__okinawa_key_entry),
            quote! {
                group [#group] guard [#guard] slots [#slots] binding #context key #key body #body
            },
        )
    }
}

struct Loops {
    slots: ContextKey,
    support: syn::Path,
}

impl ExprTransform for Loops {
    fn name(&self) -> &'static str {
        "keyed loops"
    }

    fn accepts(&self, expr: &Expr, _: &CompileContext<'_>) -> bool {
        matches!(expr, Expr::ForLoop(_) | Expr::While(_) | Expr::Loop(_))
    }

    fn transform(&self, expr: &mut Expr, transform: &mut TransformContext<'_, '_>) -> Result<()> {
        let cx = transform.analysis();
        let (body, names, guard) = match &*expr {
            Expr::ForLoop(loop_) => {
                let mut names = Vec::new();
                pattern_names(&loop_.pat, &mut names);
                (&loop_.body, names, None)
            }
            Expr::While(loop_) => {
                let mut names = Vec::new();
                condition_names(&loop_.cond, &mut names);
                (&loop_.body, names, Some(&*loop_.cond))
            }
            Expr::Loop(loop_) => (&loop_.body, Vec::new(), None),
            _ => unreachable!(),
        };

        let slots = self.slots.clone();
        let mut key = FindKey {
            cx,
            found: Predicate::known(false),
            configuration: Vec::new(),
        };
        key.visit_block(body);
        let presence = key.found;
        let has_key = presence.known_value() != Some(false);
        let body = Expr::Block(syn::ExprBlock {
            attrs: Vec::new(),
            label: None,
            block: body.clone(),
        });
        let mut uses = cx.context_use_in(&body, &slots, &names, &[]);
        if let Some(guard) = guard {
            uses.or(cx.context_use(guard, &slots));
        }
        let error = Error::new_spanned(
            &*expr,
            "slots are available in loop iterations only inside key(key) blocks",
        )
        .into_compile_error();
        let binding = KeyedContext {
            session: cx.fresh_ident("keyed_group"),
            slots,
        };
        if has_key {
            transform.bind_local(binding.clone());
        } else {
            transform.hide_local::<KeyedContext>();
        }
        let facade = self.support.clone();
        transform.after_children(move |mut expr, cx| {
            let attributes = take_loop_attributes(&mut expr);
            if has_key {
                let plain =
                    (presence.known_value().is_none()).then(|| cx.lowered_expression(&expr));
                expr = keyed_loop(cx, expr, binding, &facade)?;
                if let Some(plain) = plain {
                    let grouped = cx.lowered_expression(&expr);
                    let plan = cx.choice_plan(presence, grouped, plain);
                    expr = cx.embed(plan)?;
                }
            }
            if uses.known_value() == Some(false) {
                if attributes.is_empty() {
                    return Ok(expr);
                }
                return Ok(parse_quote!(#(#attributes)* { #expr }));
            }
            let body = cx.lowered_expression(&expr);
            let uses = uses.prepare(cx);
            let Expr::Macro(mut emitted) = cx.emit(
                &parse_quote!(#facade::__okinawa_check_loop),
                quote! {
                    predicate #uses error {#error} body #body
                },
            )?
            else {
                unreachable!()
            };
            emitted.attrs = attributes;
            Ok(Expr::Macro(emitted))
        });
        Ok(())
    }
}

struct FindKey<'a, 'engine> {
    cx: &'a CompileContext<'engine>,
    found: Predicate,
    configuration: Vec<Meta>,
}

impl FindKey<'_, '_> {
    fn configured(&mut self, attrs: &[Attribute], visit: impl FnOnce(&mut Self)) {
        let start = self.configuration.len();
        self.configuration.extend(configuration_attributes(attrs));
        visit(self);
        self.configuration.truncate(start);
    }
}

impl<'ast> Visit<'ast> for FindKey<'_, '_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if self.found.known_value() == Some(true)
            || matches!(
                expr,
                Expr::ForLoop(_)
                    | Expr::While(_)
                    | Expr::Loop(_)
                    | Expr::Closure(_)
                    | Expr::Async(_)
                    | Expr::Const(_)
            )
        {
            return;
        }
        self.configured(expression_attributes(expr), |this| {
            visit::visit_expr(this, expr)
        });
    }

    fn visit_item(&mut self, _: &'ast syn::Item) {}

    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.configured(&local.attrs, |this| visit::visit_local(this, local));
    }

    fn visit_stmt_macro(&mut self, stmt: &'ast syn::StmtMacro) {
        self.configured(&stmt.attrs, |this| this.visit_macro(&stmt.mac));
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.configured(&arm.attrs, |this| visit::visit_arm(this, arm));
    }

    fn visit_field_value(&mut self, field: &'ast syn::FieldValue) {
        self.configured(&field.attrs, |this| this.visit_expr(&field.expr));
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if let Some(argument) = self.cx.appended_argument(mac) {
            self.visit_expr(&argument);
            return;
        }
        let Some(operation) = self.cx.parsed_operation(mac) else {
            return;
        };
        if operation.annotation::<KeyEntry>().is_some() {
            let attrs = &self.configuration;
            if attrs.is_empty() {
                self.found = Predicate::known(true);
            } else {
                self.found.or(Predicate::configured(
                    vec![(quote!(#( #[#attrs] )*), Predicate::known(true))],
                    Predicate::known(false),
                ));
            }
        }
        for fragment in operation
            .fragments()
            .iter()
            .filter(|fragment| !fragment.callback)
        {
            match &fragment.syntax {
                FragmentSyntax::Expression(expr) => self.visit_expr(expr),
                FragmentSyntax::Block(block) => self.visit_block(block),
            }
        }
    }
}

fn keyed_loop(
    cx: &mut CompileContext<'_>,
    mut expr: Expr,
    binding: KeyedContext,
    facade: &syn::Path,
) -> Result<Expr> {
    let group = binding.session;
    let lookup = binding.slots.lookup;
    let open = cx.emit(
        &parse_quote!(#facade::__okinawa_open_keyed),
        quote!(lookup [#lookup]),
    )?;

    let mut iterable = None;
    let body = match &mut expr {
        Expr::ForLoop(loop_) => {
            let name = cx.fresh_ident("iterator");
            let input = std::mem::replace(&mut loop_.expr, Box::new(parse_quote!(#name)));
            iterable = Some((name, input));
            &mut loop_.body
        }
        Expr::While(loop_) => &mut loop_.body,
        Expr::Loop(loop_) => &mut loop_.body,
        _ => unreachable!(),
    };
    let plan = cx.lowered_block(body);
    let loop_body = cx.emit(
        &parse_quote!(#facade::__okinawa_mask_slots),
        quote!(lookup [#lookup] body #plan),
    )?;
    body.stmts = vec![syn::Stmt::Expr(loop_body, None)];

    Ok(if let Some((name, input)) = iterable {
        parse_quote! {
            match ::core::iter::IntoIterator::into_iter(#input) {
                #name => {
                    let mut #group = #open;
                    #expr
                }
            }
        }
    } else {
        parse_quote! {{
            let mut #group = #open;
            #expr
        }}
    })
}

fn take_loop_attributes(expr: &mut Expr) -> Vec<Attribute> {
    match expr {
        Expr::ForLoop(value) => std::mem::take(&mut value.attrs),
        Expr::While(value) => std::mem::take(&mut value.attrs),
        Expr::Loop(value) => std::mem::take(&mut value.attrs),
        _ => unreachable!(),
    }
}
