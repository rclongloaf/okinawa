use std::rc::Rc;

use okinawa_dsl::{
    Composable,
    Providers,
    Slots,
    compose,
};
use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};
use okinawa_rc_recomposer::{
    RcRecomposer,
    ResultRecomposer,
};
use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
use otaru::prelude::context::{
    context,
    ctx_args,
    ctx_trait,
};
use typed_tls::typed_tls;

struct Number;

impl ProviderKey for Number {
    type Value = u32;
}

typed_tls!(Events: dyn RcStateListener);
impl RcStateChannel for Events {}

mod widgets {
    use super::{
        Composable,
        Number,
        Providers,
        Slots,
        compose,
        context,
        ctx_args,
    };

    #[context(Providers + Slots)]
    pub fn panel(number: u32, body: ctx_args!(Composable, impl FnOnce(u32) -> u32)) -> u32 {
        compose! {
            let child = #Providers.with_binding::<Number>(number);
            with_context { Providers: &child } { call(Composable) body(3) }
        }
    }

    #[context(Providers)]
    pub fn caption(value: u32) -> u32 {
        compose! { value + #Providers.binding::<Number>() }
    }

    #[context(Slots)]
    pub fn footer() -> u32 {
        compose! { remember [] { 100 } }
    }
}

use widgets::{
    caption,
    footer,
    panel as show,
};

#[context(Providers + Slots)]
fn application(offset: u32) -> (u32, u32, u32) {
    compose! {
        let before = #Providers.binding::<Number>();
        let result = restartable {
            let title = call(Composable) show(11) with ctx(Providers + Slots) |index| {
                restartable { call(Providers) caption(index + offset) }
            };
            title + call(Slots) footer()
        };
        (before, result, #Providers.binding::<Number>())
    }
}

#[test]
fn scopes_restore_captures_and_calls_select_their_own_context() {
    let providers = ProviderMap::new().with_binding::<Number>(1);
    let offset = ScopedRcState::<u32, Events>::new(7);
    let input = offset.clone();
    let root_slots = TrackedSlotGroup::new();
    ResultRecomposer::<Events, _>::start_with_observation(
        move || root_slots.enter(|slots| application(input.get(), &providers, slots)),
        |recomposer| {
            assert_eq!(recomposer.recompose(), (1, 121, 1));
            offset.set(9);
            assert_eq!(recomposer.recompose(), (1, 123, 1));
        },
    );
}

#[test]
fn scope_also_accepts_a_rust_block_with_only_slots_available() {
    let offset = 7_u32;
    let root_slots = TrackedSlotGroup::new();
    RcRecomposer::<Events>::start_with_observation(
        move || {
            root_slots.enter(|slots| {
                compose!(context { Slots: slots }, [offset], {
                    restartable {
                        let step = #Slots.remember(|| 2_u32);
                        offset * step
                    }
                })
            })
        },
        |_, result| assert_eq!(result, 14),
    );
}

#[test]
fn with_appends_values_and_closures_to_an_ordinary_call() {
    fn sum(value: u32, first: u32, second: impl FnOnce(u32) -> u32) -> u32 {
        first + second(value)
    }

    let result = compose!(context {}, {
        sum(3) with 11 with |value| { value * 2 }
    });
    assert_eq!(result, 17);
    let result = compose!(context {}, {
        sum(40) with u32::default() with move |value| -> u32 { value + { 2 } }
    });
    assert_eq!(result, 42);
}

#[test]
fn with_evaluates_block_arguments_before_the_call() {
    use std::cell::Cell;

    struct Guard<'a>(&'a Cell<bool>);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    fn check(dropped: &Cell<bool>, value: u32) -> u32 {
        assert!(dropped.get());
        value
    }

    fn double(value: u32) -> u32 {
        2 * value
    }

    fn make_handler() -> impl FnOnce(u32) -> u32 {
        |value| value + 1
    }

    fn apply(value: u32, body: impl FnOnce(u32) -> u32) -> u32 {
        body(value)
    }

    let dropped = Cell::new(false);
    let result = compose!(context {}, {
        let value = check(&dropped) with {
            let _guard = Guard(&dropped);
            2 + 3
        };
        (value, double() with u32::default() + 1, apply(value) with make_handler())
    });
    assert_eq!(result, (5, 1, 6));
}

#[context(Slots)]
fn conditional_slots(input: Option<u32>) -> (u32, Rc<()>) {
    compose! {
        let value = match input {
            Some(value) => restartable { value * #Slots.remember(|| 2) },
            None => remember [] { 7 },
        };
        (value, #Slots.remember(|| Rc::new(())))
    }
}

#[test]
fn branch_switches_keep_the_parent_slot_cursor_and_pattern_captures() {
    let selected = ScopedRcState::<Option<u32>, Events>::new(Some(3));
    let input = selected.clone();
    let root_slots = TrackedSlotGroup::new();
    ResultRecomposer::<Events, _>::start_with_observation(
        move || root_slots.enter(|slots| conditional_slots(input.get(), slots)),
        |recomposer| {
            let (value, first_tail) = recomposer.recompose();
            assert_eq!(value, 6);

            selected.set(None);
            let (value, current_tail) = recomposer.recompose();
            assert_eq!(value, 7);
            assert!(Rc::ptr_eq(&first_tail, &current_tail));
        },
    );
}

#[test]
fn remember_all_saves_the_context_key_it_reads() {
    let slots = okinawa_dsl::SlotGroup::new();
    let first = ProviderMap::new().with_binding::<Number>(7);
    let second = first.with_binding::<Number>(9);
    fn run(providers: &ProviderMap, slots: &mut okinawa_dsl::SlotGroupSession) -> Rc<u32> {
        compose!(context { Providers: providers, Slots: slots }, {
            remember all { Rc::new(#Providers.binding::<Number>()) }
        })
    }
    let value = slots.enter(|slots| run(&first, slots));
    assert!(Rc::ptr_eq(&value, &slots.enter(|slots| run(&first, slots))));
    assert_eq!(*slots.enter(|slots| run(&second, slots)), 9);
}

ctx_trait!(trait ProviderCallback = Providers, FnOnce(u32) -> u32);

#[context(Providers)]
fn named_callback<F: ProviderCallback>(value: u32, callback: F) -> u32 {
    compose! { call(Providers) callback(value) }
}

#[test]
fn context_read_preserves_rust_attributes_and_at_patterns() {
    let map = ProviderMap::new().with_binding::<Number>(7);
    let value = compose!(context { Providers: &map }, {
        #[cfg(any())]
        let _ = unavailable();
        match #Providers.binding::<Number>() {
            number @ 1..=10 => number + 1,
            _ => 0,
        }
    });
    assert_eq!(value, 8);
}

#[test]
fn ordinary_names_and_generic_callback_bounds_keep_their_rust_meaning() {
    let providers = 4_u32;
    let map = ProviderMap::new().with_binding::<Number>(10);
    let result = compose!(context { Providers: &map }, {
        call(Providers) named_callback(providers, ctx(Providers) |slots| { slots + #Providers.binding::<Number>() })
    });
    assert_eq!(result, 14);
}

#[test]
fn pure_rust_scope_allows_control_transfer_to_its_own_loops() {
    let value = 7_u32;
    let root_slots = TrackedSlotGroup::new();
    RcRecomposer::<Events>::start_with_observation(
        move || {
            root_slots.enter(|slots| {
                compose!(context { Slots: slots }, [value], {
                    restartable {
                        let mut total = 0;
                        'items: for current in 0..value {
                            if current >= 3 { break 'items; }
                            total += current;
                        }
                        total
                    }
                })
            })
        },
        |_, result| assert_eq!(result, 3),
    );
}

#[context(Providers)]
fn condition(value: u32) -> bool {
    compose! { value == #Providers.binding::<Number>() }
}

#[context(Slots)]
fn invoke_with_slots(body: ctx_args!(Slots, impl FnOnce() -> u32)) -> u32 {
    compose! { call(Slots) body() }
}

#[context(Providers)]
fn invoke_without_slots(body: impl FnOnce() -> u32) -> u32 {
    body()
}

#[context(Providers + Slots)]
fn flow_with_mixed_call_schemas() -> (u32, u32, u32) {
    compose! {
        let mut sum = 0;
        for number in [1, 2, 3] {
            use widgets::caption as label;
            if !(call(Providers) condition(number)) {
                sum += call(Providers) label(number);
            } else {
                continue;
            }
        }
        for number in [1, 2] {
            key(call(Providers) caption(number)) {
                sum += remember [number] { number };
            }
        }
        let via_match = match 2 {
            found if call(Providers) condition(found) => call(Providers) caption(found),
            _ => call(Slots) footer(),
        };
        let via_callback = if call(Providers) condition(2) {
            call(Slots) invoke_with_slots(ctx(Slots) || { call(Slots) footer() })
        } else {
            call(Providers) invoke_without_slots(|| call(Slots) footer())
        };
        (sum, via_match, via_callback)
    }
}

#[test]
fn explicit_schemas_work_in_control_flow_and_callback_bodies() {
    let slots = okinawa_dsl::SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(2);
    assert_eq!(
        slots.enter(|slots| flow_with_mixed_call_schemas(&providers, slots)),
        (11, 4, 100)
    );
}

#[test]
fn disabled_calls_are_never_probed_and_control_heads_keep_plain_rust() {
    let slots = okinawa_dsl::SlotGroup::new();
    fn get(slots: &mut okinawa_dsl::SlotGroupSession, visible: bool) -> u32 {
        compose!(context { Slots: slots }, {
            for _ in [()] {
                #[cfg(any())]
                call(Slots) unavailable();
            }
            macro_rules! sentinel {
                (#Slots) => { 10 };
            }
            if visible {
                call(Slots) footer()
            } else {
                sentinel!(#Slots)
            }
        })
    }
    assert_eq!(slots.enter(|slots| get(slots, true)), 100);
    assert_eq!(slots.enter(|slots| get(slots, false)), 10);
}

#[context(Providers + Slots)]
fn shadowed_imports_in_branches(show_caption: bool) -> u32 {
    use Slots as BranchContext;
    use widgets::footer as label;
    compose! {
        let result = if show_caption {
            use Providers as BranchContext;
            use widgets::caption as label;
            call(BranchContext) label(1)
        } else {
            call(BranchContext) label()
        };
        let tail = remember [] { 10 };
        result + tail
    }
}

#[test]
fn branch_local_metadata_aliases_do_not_shadow_other_branches() {
    let slots = okinawa_dsl::SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(2);
    assert_eq!(
        slots.enter(|slots| shadowed_imports_in_branches(true, &providers, slots)),
        13
    );
    assert_eq!(
        slots.enter(|slots| shadowed_imports_in_branches(false, &providers, slots)),
        110
    );
}

mod foreign {
    macro_rules! compose {
        ($value:expr) => {
            $value + 100
        };
    }
    pub(super) use compose;
}

#[test]
fn sibling_dsl_blocks_and_qualified_rust_macros_are_allowed() {
    use foreign as okinawa_dsl;

    #[context()]
    fn call() -> (u32, u32, u32, u32, u32) {
        let before = compose! { 2 };
        let qualified = ::okinawa_dsl::compose! { 3 };
        compose! {
            macro_rules! compose {
                ($value:expr) => { $value + 200 };
            }
            (foreign::compose!(1), before, qualified, okinawa_dsl::compose!(4), compose!(5))
        }
    }
    assert_eq!(call(), (101, 2, 3, 104, 205));
}

#[test]
fn dsl_resolves_conditional_macro_shadows_in_source_order() {
    #[context()]
    fn run() -> (u32, u32, u32, u32) {
        let before = compose! { 1 };
        #[cfg(any())]
        macro_rules! compose {
            ($value:expr) => {
                $value + 100
            };
        }
        let inactive = compose! { 42 };
        compose! {
            {
                #[cfg_attr(all(), cfg(all()))]
                macro_rules! compose {
                    (declare $name:ident) => { let $name = 7; };
                    (only this macro accepts these tokens) => { 20 };
                }
                compose!(declare declared);
                (before, inactive, declared, compose! { only this macro accepts these tokens })
            }
        }
    }

    assert_eq!(run(), (1, 42, 7, 20));
}

#[test]
fn cfg_does_not_shadow_a_dsl_tail_with_a_disabled_macro() {
    #[context()]
    fn run() -> u32 {
        #[cfg(any())]
        use foreign::compose;
        #[cfg_attr(all(), cfg(any()))]
        macro_rules! compose {
            ($value:expr) => {
                $value + 100
            };
        }
        compose! { 42 }
    }

    #[context()]
    fn with_import() -> u32 {
        let value = compose!(7);
        #[cfg(test)]
        use foreign::compose;
        value
    }

    assert_eq!(run(), 42);
    assert_eq!(with_import(), 107);
}

#[test]
fn cfg_can_remove_nested_dsl_invocations() {
    let result = compose!(context {}, {
        #[cfg(any())]
        compose! { ignored_statement }
        #[cfg_attr(all(), cfg(any()))]
        let _ignored = ::okinawa_dsl::compose! { ignored_expression };
        42
    });

    assert_eq!(result, 42);
}

#[context(Providers)]
fn numbers() -> [u32; 2] {
    [2, 4]
}

#[test]
fn ordinary_and_keyed_loops_accept_composable_iterables() {
    #[context(Providers + Slots)]
    fn sum() -> (u32, u32) {
        compose! {
            let mut plain = 0;
            let mut keyed = 0;
            for number in call(Providers) numbers() {
                plain += number;
            }
            for number in call(Providers) numbers() {
                key(number) {
                    keyed += remember [number] { number };
                }
            }
            (plain, keyed)
        }
    }

    let slots = okinawa_dsl::SlotGroup::new();
    let providers = ProviderMap::new();
    assert_eq!(slots.enter(|slots| sum(&providers, slots)), (6, 6));
}

#[context()]
fn passthrough(number: u32) -> u32 {
    number
}

#[context()]
fn optional_number(present: bool) -> Option<u32> {
    present.then_some(10)
}

#[test]
fn let_else_keeps_the_binding_and_the_diverging_dsl_in_scope() {
    #[context()]
    fn read(present: bool) -> u32 {
        compose! {
            let Some(number) = optional_number(present) else {
                return passthrough(4);
            };
            passthrough(number)
        }
    }

    assert_eq!(read(true), 10);
    assert_eq!(read(false), 4);

    #[context()]
    fn update(value: &mut Option<String>) {
        compose! {
            let Some(ref mut text) = *value else {
                passthrough(4);
                return;
            };
            text.push('!');
        }
    }

    let mut value = Some(String::from("a"));
    update(&mut value);
    assert_eq!(value.as_deref(), Some("a!"));

    #[context()]
    fn update_indexed(values: &mut [Option<String>]) {
        compose! {
            let Some(ref mut text) = values[passthrough(0) as usize] else {
                return;
            };
            text.push('?');
        }
    }

    let mut values = [value];
    update_indexed(&mut values);
    assert_eq!(values[0].as_deref(), Some("a!?"));
}

#[test]
fn match_arm_keeps_the_entire_expression_after_a_composable_call() {
    #[context()]
    fn answer(value: u32) -> u32 {
        compose! {
            match value {
                0 => passthrough(4) + 2,
                1 => optional_number(true).unwrap_or_default(),
                2 => passthrough(3),
                | 3 if value == 3 => passthrough(5),
                _ => 0,
            }
        }
    }

    assert_eq!([0, 1, 2, 3, 4].map(answer), [6, 10, 3, 5, 0]);
}

#[test]
fn sibling_calls_and_repeated_schema_queries_fit_the_default_recursion_limit() {
    macro_rules! sibling_calls {
        ($($number:literal),+) => {
            #[context()]
            fn many_siblings() -> u32 {
                compose! {
                    let mut sum = 0;
                    {
                        $(sum += std::convert::identity(passthrough($number));)+
                    }
                    sum
                }
            }

            #[context(Providers + Slots)]
            fn one_branch(visible: bool) -> u32 {
                compose! {
                    let mut sum = 0;
                    if visible {
                        $(sum += call(Providers) caption($number);)+
                    }
                    sum
                }
            }
        };
    }

    sibling_calls!(
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40
    );
    let slots = okinawa_dsl::SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(2);
    assert_eq!(many_siblings(), 820);
    assert_eq!(
        slots.enter(|slots| one_branch(true, &providers, slots)),
        900
    );
}

#[test]
fn repeated_call_schemas_fit_the_default_recursion_limit() {
    macro_rules! distinct_calls {
        ($($name:ident),+) => {
            $(
                #[context(Providers)]
                fn $name() -> u32 {
                    compose! { #Providers.binding::<Number>() }
                }
            )+

            #[context(Providers + Slots)]
            fn sums(visible: bool) -> (u32, u32) {
                compose! {
                    let mut sum = 0;
                    if visible {
                        $(sum += call(Providers) $name();)+
                    }
                    let mut mixed = 0;
                    if visible {
                        $(mixed += call(Providers) $name();)+
                        mixed += call(Slots) footer();
                        mixed += passthrough(3);
                    }
                    (sum, mixed)
                }
            }
        };
    }

    distinct_calls!(
        a01, a02, a03, a04, a05, a06, a07, a08, a09, a10, a11, a12, a13, a14, a15, a16, a17, a18,
        a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36,
        a37, a38, a39, a40
    );
    let slots = okinawa_dsl::SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(2);
    slots.enter(|slots| {
        assert_eq!(sums(false, &providers, slots), (0, 0));
    });
    slots.enter(|slots| {
        assert_eq!(sums(true, &providers, slots), (80, 183));
    });
}

#[test]
fn rust_macros_can_use_the_same_names_as_internal_markers() {
    macro_rules! __dsl_operation {
        (0) => {
            10
        };
    }
    macro_rules! __dsl_emission {
        (0) => {
            100
        };
    }

    #[context()]
    fn call() -> u32 {
        compose! {
            let first = passthrough(1);
            first + __dsl_operation!(0) + __dsl_emission!(0)
        }
    }
    assert_eq!(call(), 111);
}

#[test]
fn cfg_can_remove_a_call_to_a_contextual_fn_once() {
    #[context(Providers)]
    fn forward(callback: ctx_args!(Providers, impl FnOnce() -> u32)) -> u32 {
        compose! {
            #[cfg(any())]
            call(Providers) callback();
            call(Providers) callback()
        }
    }

    assert_eq!(forward(|_| 10, &ProviderMap::new()), 10);
}

#[test]
fn remember_all_tracks_context_passed_to_a_local_callback() {
    #[context(Providers + Slots)]
    fn cached(body: ctx_args!(Providers, fn() -> u32)) -> Rc<u32> {
        compose! { remember all { Rc::new(call(Providers) body()) } }
    }

    let slots = okinawa_dsl::SlotGroup::new();
    let first = ProviderMap::new().with_binding::<Number>(1);
    let second = first.with_binding::<Number>(2);
    let lookup = |providers: &ProviderMap| providers.binding::<Number>();
    let a = slots.enter(|slots| cached(lookup, &first, slots));
    let b = slots.enter(|slots| cached(lookup, &first, slots));
    let c = slots.enter(|slots| cached(lookup, &second, slots));
    assert_eq!((*a, *b, *c), (1, 1, 2));
    assert!(Rc::ptr_eq(&a, &b));
}

#[test]
fn remember_all_ignores_context_reads_of_a_replaced_binding() {
    #[context(Providers + Slots)]
    fn cached() -> Rc<u32> {
        compose! {
            remember all {
                let local = ProviderMap::new().with_binding::<Number>(99);
                with_context { Providers: &local } {
                    Rc::new(#Providers.binding::<Number>())
                }
            }
        }
    }

    let slots = okinawa_dsl::SlotGroup::new();
    let first = ProviderMap::new().with_binding::<Number>(1);
    let second = first.with_binding::<Number>(2);
    let a = slots.enter(|slots| cached(&first, slots));
    let b = slots.enter(|slots| cached(&second, slots));
    assert_eq!(*a, 99);
    assert!(Rc::ptr_eq(&a, &b));
}

#[test]
fn callback_shadowing_follows_let_chains_and_rust_configuration() {
    #[context(Providers)]
    fn render(
        value: Option<fn() -> u32>,
        callback: ctx_args!(Providers, impl FnOnce() -> u32),
    ) -> u32 {
        compose! {
            #[cfg(any())]
            let callback = || 0;
            if let Some(callback) = value && callback() == 3 {
                callback()
            } else {
                call(Providers) callback()
            }
        }
    }

    let providers = ProviderMap::new();
    assert_eq!(render(Some(|| 3), |_| 1, &providers), 3);
    assert_eq!(render(None, |_| 1, &providers), 1);
}

#[test]
fn a_cached_constructor_uses_the_context_required_by_a_composable_call() {
    #[context(Providers)]
    fn lookup() -> u32 {
        compose! { #Providers.binding::<Number>() }
    }

    #[context(Providers + Slots)]
    fn cached() -> Rc<u32> {
        compose! { remember all { Rc::new(call(Providers) lookup()) } }
    }

    let slots = okinawa_dsl::SlotGroup::new();
    let first = ProviderMap::new().with_binding::<Number>(1);
    let second = first.with_binding::<Number>(2);
    let a = slots.enter(|slots| cached(&first, slots));
    let b = slots.enter(|slots| cached(&first, slots));
    let c = slots.enter(|slots| cached(&second, slots));
    assert_eq!((*a, *b, *c), (1, 1, 2));
    assert!(Rc::ptr_eq(&a, &b));
}

#[test]
fn a_loop_can_reuse_several_keys_per_iteration_after_reordering() {
    fn render(items: &[u32], slots: &mut okinawa_dsl::SlotGroupSession) -> Vec<Rc<u32>> {
        compose!(context { Slots: slots }, {
            let mut rows = Vec::new();
            for &item in items {
                key((item, "header")) {
                    rows.push(remember [] { Rc::new(item) });
                }
                key((item, "detail")) {
                    rows.push(remember [] { Rc::new(item + 10) });
                }
            }
            rows
        })
    }

    let slots = okinawa_dsl::SlotGroup::new();
    let first = slots.enter(|slots| render(&[1, 2], slots));
    let second = slots.enter(|slots| render(&[2, 1], slots));
    assert!(
        first[0..2]
            .iter()
            .zip(&second[2..4])
            .all(|(a, b)| Rc::ptr_eq(a, b))
    );
    assert!(
        first[2..4]
            .iter()
            .zip(&second[0..2])
            .all(|(a, b)| Rc::ptr_eq(a, b))
    );
}

#[test]
#[should_panic(expected = "duplicate key in one keyed group")]
fn equal_keys_conflict_across_blocks_in_the_same_loop() {
    let slots = okinawa_dsl::SlotGroup::new();
    slots.enter(|slots| {
        compose!(context { Slots: slots }, {
            for id in [1] {
                key(id) { remember [] { 1 }; }
                key(id) { remember [] { 2 }; }
            }
        })
    });
}

#[test]
fn keyed_blocks_preserve_values_and_control_transfers_in_rust_loops() {
    fn run(early: bool, slots: &mut okinawa_dsl::SlotGroupSession) -> Result<u32, &'static str> {
        compose!(context { Slots: slots }, {
            let mut sum = 0;
            let mut index = 0;
            while index < 3 {
                index += 1;
                key(index) {
                    if index == 1 { continue; }
                    sum += remember [] { index };
                }
            }
            let mut values = [6, 8].into_iter();
            while let Some(value) = values.next() {
                sum += key(value) { remember [] { value } };
            }
            let last = loop {
                key(()) {
                    if early { Err("early")?; }
                    break remember [] { 23_u32 };
                }
            };
            for value in [7_u32].iter() {
                key(*value) {
                    return Ok(sum + last + remember [] { *value });
                }
            }
            Ok(0)
        })
    }

    let slots = okinawa_dsl::SlotGroup::new();
    assert_eq!(slots.enter(|slots| run(true, slots)), Err("early"));
    assert_eq!(slots.enter(|slots| run(false, slots)), Ok(49));
}

#[test]
fn ordinary_calls_accept_suffixes_after_type_arguments() {
    fn apply<T>(body: impl FnOnce() -> T) -> T {
        body()
    }

    assert_eq!(compose!(context {}, { apply::<u32>() with || { 5 } }), 5);
}

#[test]
fn a_disabled_key_does_not_require_a_group_or_a_key_type() {
    let count = compose!(context {}, {
        let mut count = 0;
        for value in [1, 2] {
            #[cfg(any())]
            key(unavailable()) {
                remember [] { 42 };
            }
            #[cfg(any())]
            let _slot = key(unavailable()) { remember [] { value } };
            #[cfg_attr(all(), cfg(any()))]
            let _slot = key(unavailable()) { remember [] { value } };
            count += value;
        }
        count
    });
    assert_eq!(count, 3);
}

#[test]
fn disabled_rust_expressions_do_not_enable_slot_groups() {
    let count = compose!(context {}, {
        let mut count = 0;
        for value in [1, 2] {
            #[cfg(any())]
            if value > 0 {
                key(value) { remember [] { value } };
            }
            #[cfg_attr(all(), cfg(any()))]
            std::hint::black_box(key(value) { remember [] { value } });
            #[cfg(any())]
            {
                remember [] { value };
            }
            let _ = Empty {
                #[cfg(any())]
                slot: key(value) { remember [] { value } },
            };
            count += value;
        }
        count
    });

    struct Empty {}
    assert_eq!(count, 3);
}
