use okinawa_scope_slots_tls::RecomposeScopeSlotGroupExt;
use okinawa_slots::SlotGroupSession;
#[doc(hidden)]
pub use okinawa_slots_dsl as __slots_dsl;
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_context_dsl as __context_dsl;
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
    (payload {
        slots $lookup:tt child $child:tt binding $binding:tt
        run $run:tt captures $captures:tt entry $entry:tt contexts $contexts:tt body $body:tt
    }) => {
        $crate::__context_dsl::__otaru_capture_context! {
            captures $contexts then [$crate::__okinawa_scope_plugin]
            state { slots $lookup child $child binding $binding run $run captures $captures entry $entry body $body }
        }
    };
    (@captured {
        slots $lookup:tt child [$child:ident] binding $binding:tt
        run [$($run:tt)+] captures [$( [$capture:ident] $value:tt )*]
        entry { $($entry:tt)* } body $body:tt
    } [$( ($key:tt [$name:ident] {$witness:ident}) )*]) => {{
        let __input = (
            $($crate::__protocol::render!(plan $value),)*
            $($crate::__context::__otaru_save($witness, &$name),)*
        );
        let __slots = $crate::__slots_dsl::__okinawa_borrow_slots!($lookup);
        $($run)+(__slots, __input, |($($capture,)* $($name,)*), $child| {
            #[allow(unused_mut)]
            let mut $child = $child;
            $($entry)*
            $(#[allow(unused_mut)] let mut $name = $crate::__context::__otaru_restore($witness, &$name);)*
            $crate::__context::with_context! {
                @bindings new [$binding $(($key [$name] {$witness}))*]
                body { $crate::__protocol::render! { plan $body } }
            }
        })
    }};
}
