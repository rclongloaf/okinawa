#[doc(hidden)]
pub use okinawa_slots_dsl as __slots_dsl;
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_context_dsl as __context_dsl;
#[doc(hidden)]
pub use otaru_protocol as __protocol;

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_scope_boundary {
    (payload {
        slots $lookup:tt child $child:tt binding $binding:tt
        run $run:tt captures [inferred $plan:tt] entry $entry:tt contexts $contexts:tt body $body:tt
    }) => {
        $crate::__context::capture_locals! {
            plan $plan then [$crate::__okinawa_scope_boundary]
            state { slots $lookup child $child binding $binding run $run entry $entry contexts $contexts body $body }
        }
    };
    (@local_captures [$($capture:ident)*] state {
        slots $lookup:tt child $child:tt binding $binding:tt
        run $run:tt entry $entry:tt contexts $contexts:tt body $body:tt
    }) => {
        $crate::__context_dsl::__otaru_capture_context! {
            captures $contexts then [$crate::__okinawa_scope_boundary]
            state {
                slots $lookup child $child binding $binding run $run
                captures [$(
                    [$capture] [raw { ::core::clone::Clone::clone(&$capture) }]
                )*] entry $entry body $body
            }
        }
    };
    (payload {
        slots $lookup:tt child $child:tt binding $binding:tt
        run $run:tt captures [explicit [$($captures:tt)*]] entry $entry:tt contexts $contexts:tt body $body:tt
    }) => {
        $crate::__context_dsl::__otaru_capture_context! {
            captures $contexts then [$crate::__okinawa_scope_boundary]
            state { slots $lookup child $child binding $binding run $run captures [$($captures)*] entry $entry body $body }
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
                body {
                    $crate::__context::__otaru_with_visible_locals! {
                        [$] locals [$($capture)*] body { $crate::__protocol::render! { plan $body } }
                    }
                }
            }
        })
    }};
}
