#[doc(hidden)]
pub use okinawa_provider::ProviderKey as __ProviderKey;
pub use okinawa_provider::ProviderMap;
#[doc(hidden)]
pub use okinawa_slots_dsl as __slots_dsl;
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_protocol as __protocol;
#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_provide_plugin {
    (payload {
        parent [$($parent:tt)+] slots [$($slots:tt)+]
        bindings [$( ($name:ident [$key:ty] $value:tt) )+] values [$values:expr]
        child [$child:ident] entry $entry:tt body $body:tt
    }) => {{
        $(let $name: <$key as $crate::__ProviderKey>::Value =
            $crate::__protocol::render!(plan $value);)+
        let __parent = $crate::__context::__otaru_read_current! {
            key [$($parent)+]
        };
        #[allow(unused_mut)]
        let mut $child = &$crate::__slots_dsl::__okinawa_borrow_slots!([$($slots)+]).remember_keyed(
            ($crate::ProviderMap::clone(__parent), $values),
            || __parent $(.with_binding::<$key>($name))+,
        );
        $crate::__context::with_context! {
            @bindings merge [$entry]
            body { $crate::__protocol::render! { plan $body } }
        }
    }};
}
