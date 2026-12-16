#[cfg(test)]
mod tests {
    use framework::prelude::*;
    use otaru::prelude::context::context;

    #[context(framework::Composable)]
    fn doubled(count: ScopedRcState<u32, DefaultChannel>) -> ScopedNode<u32, DefaultChannel> {
        ::framework::compose! {
            node_value { Some(count.get() * 2) }
        }
    }

    #[context(Composable)]
    fn collected(count: ScopedRcState<u32, DefaultChannel>) -> Vec<u32> {
        compose! { (call(Composable) doubled(count)).iter().collect::<Vec<_>>() }
    }

    #[test]
    fn the_prelude_runs_a_relay_and_collects_reactive_nodes() {
        RcStateEventRelay::<DefaultChannel>::new().with_installed(|| {
            let count = ScopedRcState::<_, DefaultChannel>::new(20);
            let input = count.clone();
            let providers = ProviderMap::new();
            let slots = TrackedSlotGroup::new();
            let (recomposer, result) =
                ResultRecomposer::<DefaultChannel, _>::start_subscribed(move || {
                    slots.enter(|session| collected(input.clone(), &providers, session))
                });

            assert_eq!(result, [40]);
            count.set(21);
            assert_eq!(recomposer.recompose(), [42]);
        });
    }

    typed_tls!(Events: dyn RcStateListener);
    impl RcStateChannel for Events {}

    #[test]
    fn the_prelude_supports_custom_channels_and_direct_observation() {
        let count = ScopedRcState::<_, Events>::new(20);
        let input = count.clone();
        ResultRecomposer::<Events, _>::start_with_observation(
            move || compose!(context {}, { input.get() * 2 }),
            |recomposer| {
                assert_eq!(recomposer.recompose(), 40);
                count.set(21);
                assert_eq!(recomposer.recompose(), 42);
            },
        );
    }

    #[test]
    fn context_preserves_an_explicit_profile_with_a_renamed_facade() {
        use std::cell::Cell;

        thread_local! {
            static ACTIVE: Cell<bool> = const { Cell::new(false) };
        }

        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                ACTIVE.set(false);
            }
        }

        fn profile(name: &str) -> Guard {
            assert!(name.ends_with("::profiled"));
            assert!(!ACTIVE.replace(true));
            Guard
        }

        #[context(profile = profile)]
        fn profiled(value: u32) -> u32 {
            assert!(ACTIVE.get());
            compose! { value + 1 }
        }

        assert_eq!(profiled(7), 8);
        assert!(!ACTIVE.get());
    }

    #[cfg(feature = "dialect")]
    #[context()]
    fn both_facades_can_embed_blocks() -> u32 {
        let a = ::dialect::compose! { 20 };
        let b = ::framework::compose! { 22 };
        a + b
    }

    #[cfg(feature = "dialect")]
    #[test]
    fn both_absolute_macro_paths_use_the_same_dialect() {
        assert_eq!(both_facades_can_embed_blocks(), 42);
    }
}
