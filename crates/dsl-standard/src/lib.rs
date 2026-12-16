//! Standard dialect of Okinawa.
#![forbid(unsafe_code)]

use otaru::prelude::{
    Engine,
    PluginId,
    closure,
    context_dsl as context,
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
    pub restartable: PluginId,
    pub cached: PluginId,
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

    context::compiler::install(&mut engine, parse_quote!(#facade::__context_dsl))?;
    context::compiler::set_facade_path(&mut engine, facade.clone());
    closure::install(&mut engine)?;
    okinawa_provider_dsl::compiler::install(
        &mut engine,
        facade.clone(),
        parse_quote!(#facade::__provider_dsl),
    )?;
    let scope_runtime: Path = parse_quote!(#facade::__scope_dsl);
    let scopes = okinawa_scope_dsl::compiler::install(&mut engine, scope_runtime.clone())?;
    okinawa_node_dsl::compiler::install(
        &mut engine,
        parse_quote!(#facade::__node_dsl),
        scope_runtime,
    )?;
    let slots_runtime = parse_quote!(#facade::__slots_dsl);
    let slot_control_flow =
        okinawa_slots_dsl::compiler::install(&mut engine, facade, slots_runtime)?;

    engine.config_mut::<StandardPlugins>().installed = Some(InstalledPlugins {
        restartable: scopes.restartable,
        cached: scopes.cached,
        slot_control_flow,
    });
    Ok(engine)
}

/// Find the standard facade under either the full library or the DSL package.
pub fn standard_for_caller() -> Result<Engine> {
    standard(resolve_facade("okinawa-dsl", "okinawa")?)
}

/// Prefer the full facade for the macro entry points exported by `okinawa`.
#[doc(hidden)]
pub fn standard_for_library_caller() -> Result<Engine> {
    standard(resolve_facade("okinawa", "okinawa-dsl")?)
}

fn resolve_facade(primary: &str, secondary: &str) -> Result<Path> {
    if let Some(facade) = caller_facade(primary)? {
        return Ok(facade);
    }
    caller_facade(secondary)?.ok_or_else(|| {
        Error::new(
            proc_macro2::Span::call_site(),
            "add a dependency on okinawa or okinawa-dsl to use the standard DSL",
        )
    })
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
