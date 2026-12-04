use okinawa_scope_slots_tls::RecomposeScopeSlotGroupExt;
use okinawa_slots::SlotGroupSession;
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_protocol as __protocol;

/// Remembers a calculation with all changing data supplied through its input.
/// The function pointer rejects hidden captures, including `Copy` locals.
#[doc(hidden)]
pub fn scope<I, R>(
    slots: &mut SlotGroupSession,
    input: I,
    calculation: fn(I, &mut SlotGroupSession) -> R,
) -> R
where
    I: Clone + PartialEq + 'static,
    R: Clone + PartialEq + 'static,
{
    slots.remember_called_recompose_scope(input, calculation)
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_scope_plugin {
    (context $env:tt payload {
        run $run:tt captures $captures:tt entry $entry:tt contexts $contexts:tt body $body:tt
    }) => {
        $crate::__context::__otaru_capture_context! {
            context $env captures $contexts then [$crate::__okinawa_scope_plugin]
            state { context $env run $run captures $captures entry $entry body $body }
        }
    };
    (@captured {
        context $env:tt run $run:tt captures $captures:tt entry $entry:tt body $body:tt
    } $contexts:tt) => {
        $crate::__okinawa_scope_plugin! {
            @find $env $contexts { context $env run $run captures $captures entry $entry body $body }
        }
    };
    (@find [("okinawa::Slots" [$slots:ident] $pass:tt $save:tt $restore:tt) $($rest:tt)*]
     $contexts:tt $plan:tt) => {
        $crate::__okinawa_scope_plugin!(@emit [$slots] [$pass $save $restore] $contexts $plan)
    };
    (@find [$head:tt $($rest:tt)*] $contexts:tt $plan:tt) => {
        $crate::__okinawa_scope_plugin!(@find [$($rest)*] $contexts $plan)
    };
    (@find [] $contexts:tt $plan:tt) => { ::core::compile_error!("scope requires the Slots context key") };
    (
        @emit [$parent:ident] [$slot_pass:tt $slot_save:tt $slot_restore:tt]
        [$( ($key:tt [$name:ident] $pass:tt [$($save:tt)+] [$($restore:tt)+]) )*]
        { context $env:tt run [$($run:tt)+] captures [$( [$capture:ident] $value:tt )*]
          entry { $($entry:tt)* } body $body:tt }
    ) => {{
        let __input = (
            $($crate::__protocol::render!(context $env plan $value),)*
            $($($save)+!($name),)*
        );
        $($run)+(&mut *$parent, __input, |($($capture,)* $($name,)*), __child_slots| {
            $($entry)*
            $(let $name = $($restore)+!($name);)*
            $crate::__protocol::render! {
                context [
                    ("okinawa::Slots" [__child_slots] $slot_pass $slot_save $slot_restore)
                    $( ($key [$name] $pass [$($save)+] [$($restore)+]) )*
                ]
                plan $body
            }
        })
    }};
}
