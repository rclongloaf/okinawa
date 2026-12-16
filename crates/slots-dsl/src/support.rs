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
pub use otaru_context_dsl as __context_dsl;
#[doc(hidden)]
pub use otaru_protocol as __protocol;

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_borrow_slots {
    ($lookup:tt) => {
        $crate::__context::__otaru_with_binding! {
            lookup $lookup then [$crate::__okinawa_borrow_slots] state {}
        }
    };
    (binding [$slots:ident] state {}) => {
        &mut *$slots
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_remember_plugin {
    (payload { check $check:tt error $error:tt constructor $constructor:tt }) => {
        $crate::__protocol::test! { predicate $check then [$crate::__okinawa_remember_plugin]
            state { @constructor error $error body $constructor } }
    };
    (result yes state { @constructor error $error:tt body $constructor:tt }) => { $error };
    (result no state { @constructor error $error:tt body $constructor:tt }) => {
        $crate::__okinawa_remember_plugin! { payload $constructor }
    };
    (payload { slots $slots:tt explicit [] body $body:tt }) => {
        $crate::__okinawa_borrow_slots!($slots).remember(||
            $crate::__protocol::render!(plan $body))
    };
    (payload { slots $slots:tt explicit [$($key:tt),+] body $body:tt }) => {
        $crate::__okinawa_borrow_slots!($slots).remember_keyed(
            ($(::core::clone::Clone::clone(&$key),)+),
            || {
                $(#[allow(unused_variables)] let $key = ::core::clone::Clone::clone(&$key);)+
                $crate::__protocol::render!(plan $body)
            },
        )
    };
    (payload { slots $slots:tt all $plan:tt contexts $contexts:tt body $body:tt }) => {
        $crate::__context::capture_locals! {
            plan $plan then [$crate::__okinawa_remember_plugin]
            state { slots $slots contexts $contexts body $body }
        }
    };
    (@local_captures [$($key:ident)*] state { slots $slots:tt contexts $contexts:tt body $body:tt }) => {
        $crate::__context_dsl::__otaru_capture_context! {
            captures $contexts then [$crate::__okinawa_remember_plugin]
            state { slots $slots keys [$($key),*] body $body }
        }
    };
    (@captured { slots $slots:tt keys [$($capture:ident),*] body $body:tt }
     [$( ($key:tt [$name:ident] {$witness:ident}) )*]) => {{
        $(let $name = $crate::__context::__otaru_save($witness, &$name);)*
        $crate::__remember_captured!(
            $crate::__okinawa_borrow_slots!($slots),
            [$($capture,)* $($name,)*] => {
                $(#[allow(unused_mut)] let mut $name = $crate::__context::__otaru_restore($witness, &$name);)*
                $crate::__context::with_context! {
                    @bindings new [$(($key [$name] {$witness}))*]
                    body {
                        $crate::__context::__otaru_with_visible_locals! {
                            [$] locals [$($capture)*] body { $crate::__protocol::render! { plan $body } }
                        }
                    }
                }
            }
        )
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_reset_plugin {
    (payload { slots $slots:tt key $key:tt body $body:tt }) => {
        $crate::__context::__otaru_current_record! {
            lookup $slots then [$crate::__okinawa_reset_plugin]
            state { lookup $slots key $key body $body }
        }
    };
    (@selected { lookup $lookup:tt key $key:tt body $body:tt }
     [($id:tt [$previous:ident] $witness:tt)]) => {{
        let __key = $crate::__protocol::render!(plan $key);
        let __group = (&mut *$previous).remember_keyed(__key, $crate::SlotGroup::new);
        let mut __session = __group.open();
        #[allow(unused_mut)]
        let mut __slots = &mut __session;
        $crate::__context::with_context! {
            @bindings merge [($id [__slots] $witness)]
            body { $crate::__protocol::render! { plan $body } }
        }
    }};
    (@selected $state:tt []) => { ::core::compile_error!("reset requires Slots") };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_match_group {
    (payload { lookup $lookup:tt mode [$mode:ident]
      guard $guard:tt guard_error $guard_error:tt uses $uses:tt
      body $body:tt }) => {
        $crate::__context::__otaru_current_record! {
            lookup $lookup then [$crate::__okinawa_match_group]
            state { mode [$mode] guard $guard guard_error $guard_error uses $uses body $body }
        }
    };
    (@selected { mode [$mode:ident] guard $guard:tt guard_error $guard_error:tt
                 uses $uses:tt body $body:tt } []) => {
        $crate::__okinawa_match_group! { @render no mode [$mode] body $body }
    };
    (@selected { mode [$mode:ident] guard $guard:tt guard_error $guard_error:tt
                 uses $uses:tt body $body:tt } [$entry:tt]) => {
        $crate::__protocol::test! { predicate $guard then [$crate::__okinawa_match_group]
            state { @guard mode [$mode] guard_error $guard_error uses $uses body $body } }
    };
    (result yes state { @guard mode [$mode:ident] guard_error $guard_error:tt
                        uses $uses:tt body $body:tt }) => { $guard_error };
    (result no state { @guard mode [$mode:ident] guard_error $guard_error:tt
                       uses $uses:tt body $body:tt }) => {
        $crate::__protocol::test! { predicate $uses then [$crate::__okinawa_match_group]
            state { @body mode [$mode] body $body } }
    };
    (result yes state { @body mode [$mode:ident] body $body:tt }) => {
        $crate::__okinawa_match_group! { @render yes mode [$mode] body $body }
    };
    (result no state { @body mode [$mode:ident] body $body:tt }) => {
        $crate::__okinawa_match_group! { @render no mode [$mode] body $body }
    };
    (@render $grouped:ident mode [$mode:ident] body $body:tt) => {{
        $crate::__okinawa_match_group! { @define [$] $mode $grouped }
        $crate::__protocol::render! { plan $body }
    }};
    (@define [$d:tt] $mode:ident no) => {
        macro_rules! $mode {
            (payload { lookup $d lookup:tt index $d index:tt body $d body:tt }) => {
                $crate::__protocol::render! { plan $d body }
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
    (payload { lookup $lookup:tt index $index:tt body $body:tt }) => {
        $crate::__context::__otaru_current_record! {
            lookup $lookup then [$crate::__okinawa_case]
            state { lookup $lookup index $index body $body }
        }
    };
    (@selected { lookup $lookup:tt index [$index:expr] body $body:tt }
     [($id:tt [$previous:ident] $witness:tt)]) => {{
        let mut __cases = (&mut *$previous).match_group().open();
        let mut __session = __cases.open_case($index);
        #[allow(unused_mut)]
        let mut __slots = &mut __session;
        $crate::__context::with_context! {
            @bindings merge [($id [__slots] $witness)]
            body { $crate::__protocol::render! { plan $body } }
        }
    }};
    (@selected $state:tt []) => {
        ::core::compile_error!("missing slot context in branch")
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_check_loop {
    (payload { predicate $predicate:tt error $error:tt body $body:tt }) => {
        $crate::__protocol::test! { predicate $predicate then [$crate::__okinawa_check_loop]
        state { error $error body $body } }
    };
    (result yes state { error $error:tt body $body:tt }) => {
        $error
    };
    (result no state { error $error:tt body $body:tt }) => {
        $crate::__protocol::render! { plan $body }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_open_keyed {
    (payload { lookup $lookup:tt }) => {
        $crate::__okinawa_borrow_slots!($lookup)
            .keyed_group()
            .open()
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_mask_slots {
    (payload { lookup $lookup:tt body $body:tt }) => {
        $crate::__context::with_context! {
            @without lookup $lookup body { $crate::__protocol::render! { plan $body } }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_key_entry {
    (payload {
        group [$group:ident] guard [$guard:ident] slots [$slots:ident] lookup $lookup:tt
        binding $binding:tt key $key:tt body $body:tt
    }) => {{
        let mut $guard = $group.open_key($crate::__protocol::render! { plan $key });
        #[allow(unused_mut)]
        let mut $slots = &mut $guard;
        $crate::__context::with_context! {
            @bindings merge [$binding] body { $crate::__protocol::render! { plan $body } }
        }
    }};
}
