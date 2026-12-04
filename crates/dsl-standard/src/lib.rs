//! Standard dialect of Okinawa.
#![forbid(unsafe_code)]

use otaru::prelude::context::compiler::contexts;
use otaru::prelude::{
    Engine,
    PluginId,
    closure,
    context,
};
use proc_macro_crate::{
    FoundCrate,
    crate_name,
};
use syn::{
    Error,
    Ident,
    Path,
    Result,
    parse_quote,
};

/// Handles for replacing or ordering extensions installed by the standard dialect.
#[derive(Clone, Copy, Default)]
struct StandardPlugins {
    installed: Option<InstalledPlugins>,
}

#[derive(Clone, Copy)]
pub struct InstalledPlugins {
    pub scope: PluginId,
    pub slot_control_flow: PluginId,
}

pub fn installed_plugins(engine: &Engine) -> Result<InstalledPlugins> {
    engine
        .config::<StandardPlugins>()
        .and_then(|plugins| plugins.installed)
        .ok_or_else(|| {
            Error::new(
                proc_macro2::Span::call_site(),
                "the standard dialect is not installed",
            )
        })
}

/// Build the standard dialect against a facade exporting its emitters.
pub fn standard(facade: Path) -> Result<Engine> {
    let protocol = parse_quote!(#facade::__protocol);
    let mut engine = Engine::new(protocol);
    engine.reserve(&[
        "call",
        "scope",
        "remember",
        "lifecycle",
        "key",
        "reset",
        "node",
        "node_with_result",
        "node_value",
        "node_value_with_result",
        "emit",
        "provide",
        "with_context",
    ]);

    context::compiler::install(&mut engine, facade.clone())?;
    okinawa_provider_dsl::compiler::register_key(&mut engine, &facade)?;
    okinawa_slots_dsl::compiler::register_key(&mut engine, &facade)?;
    contexts(&mut engine).register_schema("Composition", &["Providers", "Slots"])?;
    contexts(&mut engine).register_schema("ProvidersOnly", &["Providers"])?;
    contexts(&mut engine).register_schema("SlotsOnly", &["Slots"])?;
    contexts(&mut engine).register_schema("Empty", &[])?;
    contexts(&mut engine).set_default_schema("Composition")?;

    closure::install(&mut engine)?;
    okinawa_provider_dsl::compiler::install(&mut engine, facade.clone())?;
    let scope = okinawa_scope_dsl::compiler::install(&mut engine, facade.clone())?;
    okinawa_node_dsl::compiler::install(&mut engine, facade.clone(), facade.clone())?;
    let slot_control_flow = okinawa_slots_dsl::compiler::install(&mut engine, facade)?;
    engine.config_mut::<StandardPlugins>().installed = Some(InstalledPlugins {
        scope,
        slot_control_flow,
    });
    Ok(engine)
}

/// Find the standard facade under either the full library or the DSL package.
pub fn standard_for_caller() -> Result<Engine> {
    standard_from_dependencies("okinawa-dsl", "okinawa")
}

/// Prefer the full facade for the macro entry points exported by `okinawa`.
#[doc(hidden)]
pub fn standard_for_library_caller() -> Result<Engine> {
    standard_from_dependencies("okinawa", "okinawa-dsl")
}

fn standard_from_dependencies(primary: &str, secondary: &str) -> Result<Engine> {
    let (facade, alias) = match (caller_facade(primary)?, caller_facade(secondary)?) {
        (Some(facade), alias) => (facade, alias),
        (None, Some(facade)) => (facade, None),
        (None, None) => {
            return Err(Error::new(
                proc_macro2::Span::call_site(),
                "add a dependency on okinawa or okinawa-dsl to use the standard DSL",
            ));
        }
    };
    let mut engine = standard(facade)?;
    if let Some(alias) = alias {
        contexts(&mut engine).add_block_macro_facade(alias);
    }
    Ok(engine)
}

fn caller_facade(package: &str) -> Result<Option<Path>> {
    let name = match crate_name(package) {
        Ok(FoundCrate::Itself) => package.replace('-', "_"),
        Ok(FoundCrate::Name(name)) => name,
        Err(proc_macro_crate::Error::CrateNotFound { .. }) => return Ok(None),
        Err(error) => return Err(Error::new(proc_macro2::Span::call_site(), error)),
    };
    let name: Ident = syn::parse_str(&name)?;
    Ok(Some(parse_quote!(::#name)))
}
