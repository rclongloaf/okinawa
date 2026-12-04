#[doc(hidden)]
pub use okinawa_lifecycle::LifecycleObserverHolder as __LifecycleObserverHolder;
#[doc(hidden)]
pub use okinawa_lifecycle_tls::LifecycleOccurrenceExt as __LifecycleOccurrence;
#[doc(hidden)]
pub use okinawa_slots::remember_captured as __remember_captured;
pub use okinawa_slots::{
    SlotGroup,
    SlotGroupSession,
};
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_protocol as __protocol;

otaru_context::declare_context_key!(
    __okinawa_slots_lookup as __okinawa_slots,
    Slots,
    "okinawa::Slots"
);

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_remember_plugin {
    (context $env:tt payload { check $check:tt error $error:tt constructor $constructor:tt }) => {
        $crate::__protocol::test! { context $env predicate $check then [$crate::__okinawa_remember_plugin]
            state { @constructor context $env error $error body $constructor } }
    };
    (result yes state { @constructor context $env:tt error $error:tt body $constructor:tt }) => { $error };
    (result no state { @constructor context $env:tt error $error:tt body $constructor:tt }) => {
        $crate::__okinawa_remember_plugin! { context $env payload $constructor }
    };
    (context $env:tt payload { explicit [] body $body:tt }) => {
        $crate::__context::__otaru_read! { context $env payload { lookup [$crate::__okinawa_slots] } }.remember(||
            $crate::__protocol::render!(context $env plan $body))
    };
    (context $env:tt payload { explicit [$($key:tt),+] body $body:tt }) => {
        $crate::__context::__otaru_read! { context $env payload { lookup [$crate::__okinawa_slots] } }.remember_keyed(
            ($(::core::clone::Clone::clone(&$key),)+),
            || {
                $(#[allow(unused_variables)] let $key = ::core::clone::Clone::clone(&$key);)+
                $crate::__protocol::render!(context $env plan $body)
            },
        )
    };
    (context $env:tt payload { all $keys:tt contexts $contexts:tt body $body:tt }) => {
        $crate::__context::__otaru_capture_context! {
            context $env captures $contexts then [$crate::__okinawa_remember_plugin]
            state { context $env keys $keys body $body }
        }
    };
    (@captured { context $env:tt keys [$($capture:ident),*] body $body:tt }
     [$( ($key:tt [$name:ident] $pass:tt [$($save:tt)+] [$($restore:tt)+]) )*]) => {{
        $(let $name = $($save)+!($name);)*
        $crate::__remember_captured!(
            $crate::__context::__otaru_read! { context $env payload { lookup [$crate::__okinawa_slots] } },
            [$($capture,)* $($name,)*] => {
                $(let $name = $($restore)+!($name);)*
                $crate::__protocol::render! {
                    context [$( ($key [$name] $pass [$($save)+] [$($restore)+]) )*]
                    plan $body
                }
            }
        )
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_reset_plugin {
    (context $env:tt payload { key $key:tt body $body:tt }) => {{
        let __key = $crate::__protocol::render!(context $env plan $key);
        let __group = $crate::__context::__otaru_read! { context $env payload { lookup [$crate::__okinawa_slots] } }
            .remember_keyed(__key, $crate::SlotGroup::new);
        let mut __session = __group.open();
        let __slots = &mut __session;
        $crate::__okinawa_slots! {
            @remove [$crate::__okinawa_slots] $env kept [] then [$crate::__okinawa_render_in_slots]
            args { slots [__slots] body $body }
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_render_in_slots {
    (context [$($remaining:tt)*] payload { slots [$slots:ident] body $body:tt }) => {
        $crate::__protocol::render! {
            context [
                ("okinawa::Slots" [$slots] [$crate::__context::__otaru_mut] [$crate::__context::__otaru_no_snapshot] [$crate::__context::__otaru_no_snapshot])
                $($remaining)*
            ]
            plan $body
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_match_group {
    (context $env:tt payload { lookup [$($lookup:tt)+] mode [$mode:ident]
      guard $guard:tt guard_error $guard_error:tt uses $uses:tt
      body $body:tt }) => {
        $($lookup)+! { @record [$($lookup)+] $env then [$crate::__okinawa_match_group]
            state { context $env mode [$mode] guard $guard guard_error $guard_error
                    uses $uses body $body } }
    };
    (@selected { context $env:tt mode [$mode:ident] guard $guard:tt guard_error $guard_error:tt
                 uses $uses:tt body $body:tt } []) => {
        $crate::__okinawa_match_group! { @render no context $env mode [$mode] body $body }
    };
    (@selected { context $env:tt mode [$mode:ident] guard $guard:tt guard_error $guard_error:tt
                 uses $uses:tt body $body:tt } [$entry:tt]) => {
        $crate::__protocol::test! { context $env predicate $guard then [$crate::__okinawa_match_group]
            state { @guard context $env mode [$mode] guard_error $guard_error
                    uses $uses body $body } }
    };
    (result yes state { @guard context $env:tt mode [$mode:ident] guard_error $guard_error:tt
                        uses $uses:tt body $body:tt }) => { $guard_error };
    (result no state { @guard context $env:tt mode [$mode:ident] guard_error $guard_error:tt
                       uses $uses:tt body $body:tt }) => {
        $crate::__protocol::test! { context $env predicate $uses then [$crate::__okinawa_match_group]
            state { @body context $env mode [$mode] body $body } }
    };
    (result yes state { @body context $env:tt mode [$mode:ident] body $body:tt }) => {
        $crate::__okinawa_match_group! { @render yes context $env mode [$mode] body $body }
    };
    (result no state { @body context $env:tt mode [$mode:ident] body $body:tt }) => {
        $crate::__okinawa_match_group! { @render no context $env mode [$mode] body $body }
    };
    (@render $grouped:ident context $env:tt mode [$mode:ident] body $body:tt) => {{
        $crate::__okinawa_match_group! { @define [$] $mode $grouped }
        $crate::__protocol::render! { context $env plan $body }
    }};
    (@define [$d:tt] $mode:ident no) => {
        macro_rules! $mode {
            (context $d env:tt payload { lookup $d lookup:tt index $d index:tt body $d body:tt }) => {
                $crate::__protocol::render! { context $d env plan $d body }
            };
        }
    };
    (@define [$d:tt] $mode:ident yes) => {
        macro_rules! $mode {
            ($d($d tokens:tt)*) => { $crate::__okinawa_case! { $d($d tokens)* } };
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_case {
    (context $env:tt payload { lookup [$($lookup:tt)+] index [$index:expr] body $body:tt }) => {
        $($lookup)+! { @record [$($lookup)+] $env then [$crate::__okinawa_case]
            state { context $env lookup [$($lookup)+] index [$index] body $body } }
    };
    (@selected { context $env:tt lookup [$($lookup:tt)+] index [$index:expr] body $body:tt }
     [($key:tt [$previous:ident] $pass:tt $save:tt $restore:tt)]) => {{
        let mut __cases = (&mut *$previous).match_group().open();
        let mut __session = __cases.open_case($index);
        let __slots = &mut __session;
        $($lookup)+! { @remove [$($lookup)+] $env kept [] then [$crate::__okinawa_case]
            args { binding ($key [__slots] $pass $save $restore) body $body } }
    }};
    (context [$($rest:tt)*] payload { binding $binding:tt body $body:tt }) => {
        $crate::__protocol::render! { context [$binding $($rest)*] plan $body }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_check_loop {
    (context $env:tt payload { predicate $predicate:tt error $error:tt body $body:tt }) => {
        $crate::__protocol::test! { context $env predicate $predicate then [$crate::__okinawa_check_loop]
            state { context $env error $error body $body } }
    };
    (result yes state { context $env:tt error $error:tt body $body:tt }) => { $error };
    (result no state { context $env:tt error $error:tt body $body:tt }) => {
        $crate::__protocol::render! { context $env plan $body }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_open_keyed {
    (context $env:tt payload { lookup $lookup:tt }) => {
        $crate::__context::__otaru_read! { context $env payload { lookup $lookup } }
            .keyed_group()
            .open()
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_mask_slots {
    (context $env:tt payload { lookup [$($lookup:tt)+] body $body:tt }) => {
        $($lookup)+! {
            @remove [$($lookup)+] $env kept [] then [$crate::__okinawa_mask_slots] args { body $body }
        }
    };
    (context $env:tt payload { body $body:tt }) => {
        $crate::__protocol::render! { context $env plan $body }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_key_entry {
    (context [$($env:tt)*] payload {
        group [$group:ident] guard [$guard:ident] slots [$slots:ident] binding $binding:tt key $key:tt body $body:tt
    }) => {{
        let mut $guard = $group.open_key($crate::__protocol::render! { context [$($env)*] plan $key });
        let $slots = &mut $guard;
        $crate::__protocol::render! { context [$binding $($env)*] plan $body }
    }};
}
