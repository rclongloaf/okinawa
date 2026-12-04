#[doc(hidden)]
pub use okinawa_provider::ProviderKey as __ProviderKey;
pub use okinawa_provider::ProviderMap;
#[doc(hidden)]
pub use otaru_context as __context;
#[doc(hidden)]
pub use otaru_protocol as __protocol;
otaru_context::declare_context_key!(
    __okinawa_providers_lookup as __okinawa_providers,
    Providers,
    "okinawa::Providers"
);

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_save_providers {
    ($name:ident) => {
        $crate::ProviderMap::clone($name)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_provide_plugin {
    (context $env:tt payload {
        parent [$($parent:tt)+] slots [$($slots:tt)+]
        bindings [$( ($name:ident [$key:ty] $value:tt) )+] values [$values:expr]
        child [$child:ident] entry $entry:tt body $body:tt
    }) => {{
        $(let $name: <$key as $crate::__ProviderKey>::Value =
            $crate::__protocol::render!(context $env plan $value);)+
        let __parent = $crate::__context::__otaru_read! {
            context $env payload { lookup [$($parent)+] }
        };
        let $child = &$crate::__context::__otaru_read! {
            context $env payload { lookup [$($slots)+] }
        }.remember_keyed(
            ($crate::ProviderMap::clone(__parent), $values),
            || __parent $(.with_binding::<$key>($name))+,
        );
        $crate::__context::__otaru_overlay! {
            context $env payload { bind [] replace [([$($parent)+] $entry)] body $body }
        }
    }};
}
