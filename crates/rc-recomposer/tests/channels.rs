mod support;

use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;
use std::cell::Cell;
use std::rc::Rc;
use support::TestRecomposer as RcRecomposer;
use typed_tls::typed_tls;

typed_tls!(Domain: dyn RcStateListener);
impl RcStateChannel for Domain {}

typed_tls!(Data: dyn RcStateListener);
impl RcStateChannel for Data {}

typed_tls!(Presentation: dyn RcStateListener);
impl RcStateChannel for Presentation {}

#[test]
fn domain_outputs_invalidate_data_and_presentation_consumers() {
    let producer = RcRecomposer::<Domain>::new();
    let data_consumer = RcRecomposer::<Data>::new();
    let presentation_consumer = RcRecomposer::<Presentation>::new();
    let domain = ScopedRcState::<_, Domain>::new(1);
    let data = ScopedRcState::<_, Data>::new(0);
    let presentation = ScopedRcState::<_, Presentation>::new(0);
    let observed_data = Rc::new(Cell::new(0));
    let observed_presentation = Rc::new(Cell::new(0));
    let state = data.clone();
    let observed = observed_data.clone();
    let data_root = RestartableScopeHolder::new(move |()| observed.set(state.get()));
    let state = presentation.clone();
    let observed = observed_presentation.clone();
    let presentation_root = RestartableScopeHolder::new(move |()| observed.set(state.get()));

    data_consumer.run_initial(|| data_root.call(()));
    presentation_consumer.run_initial(|| presentation_root.call(()));

    producer.with_observation(|| {
        data_consumer.with_observation(|| {
            presentation_consumer.with_observation(|| {
                let input = domain.clone();
                let root = RestartableScopeHolder::new(move |()| {
                    let value = input.get();

                    data.set(value * 10);
                    presentation.set(value + 100);
                });

                producer.run_initial(|| root.call(()));

                data_consumer.recompose();
                presentation_consumer.recompose();

                domain.set(2);

                producer.recompose();
                assert_eq!(observed_data.get(), 10);
                data_consumer.recompose();
                presentation_consumer.recompose();
                assert_eq!(observed_data.get(), 20);
                assert_eq!(observed_presentation.get(), 102);
            });
        });
    });
}
