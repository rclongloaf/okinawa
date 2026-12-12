//! Restartable and cached boundaries for Okinawa DSL blocks.
#![forbid(unsafe_code)]

mod common;

#[cfg(feature = "compiler")]
pub mod compiler {
    use otaru_engine::{
        Engine,
        PluginId,
    };
    use syn::{
        Path,
        Result,
    };

    use crate::common::compiler::ScopeBoundary;
    pub use crate::common::compiler::{
        Boundary,
        lower_boundary,
        parse_boundary,
    };

    pub struct ScopePlugins {
        pub restartable: PluginId,
        pub cached: PluginId,
    }

    pub fn install(engine: &mut Engine, runtime: Path) -> Result<ScopePlugins> {
        let restartable = engine.register_prefix(ScopeBoundary {
            runtime: runtime.clone(),
            keyword: "restartable",
        })?;
        let cached = engine.register_prefix(ScopeBoundary {
            runtime,
            keyword: "cached",
        })?;
        Ok(ScopePlugins {
            restartable,
            cached,
        })
    }
}

#[cfg(feature = "support")]
mod cached;
#[cfg(feature = "support")]
mod restartable;
#[cfg(feature = "support")]
pub use cached::cached;
#[cfg(feature = "support")]
pub use common::support::*;
#[cfg(feature = "support")]
pub use restartable::restartable;
