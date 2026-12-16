use std::{
    cell::{
        Cell,
        RefCell,
    },
    rc::Rc,
};

use okinawa_dsl::{
    Composable,
    ProviderMap,
    Providers,
    SlotGroup,
    compose,
};
use okinawa_lifecycle::LifecycleObserver;
use okinawa_node_tls::ScopedNode;
use okinawa_provider::ProviderKey;
use okinawa_rc_recomposer::{
    RcRecomposer,
    ResultRecomposer,
};
use okinawa_rc_state_tls::ScopedRcState;
use okinawa_rc_state_tls_default::DefaultChannel;
use okinawa_rc_state_tls_relay_slotmap::RcStateEventRelay;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
use otaru::prelude::context::{
    context,
    ctx_args,
};
use slotmap::{
    DefaultKey,
    SlotMap,
};
use tokio::task::{
    JoinHandle,
    LocalSet,
};

#[context(Composable)]
fn sum_lists(
    a: ScopedRcState<Vec<u32>, DefaultChannel>,
    b: ScopedRcState<Vec<u32>, DefaultChannel>,
) -> u32 {
    compose! {
        let sum_a = restartable { a.get().into_iter().sum::<u32>() };
        let sum_b = restartable { b.get().into_iter().sum::<u32>() };
        sum_a + sum_b
    }
}

fn run_sum_lists() {
    let a = ScopedRcState::<_, DefaultChannel>::new(vec![1, 2]);
    let b = ScopedRcState::<_, DefaultChannel>::new(vec![10, 20]);
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    let runs = Rc::new(Cell::new(0));
    let (recomposer, initial_sum) = ResultRecomposer::<DefaultChannel, _>::start_subscribed({
        let a = a.clone();
        let runs = runs.clone();
        move || {
            runs.set(runs.get() + 1);
            root_slots.enter(|slots| sum_lists(a.clone(), b.clone(), &providers, slots))
        }
    });

    assert_eq!(initial_sum, 33);
    assert_eq!(runs.get(), 1);

    a.set(vec![1, 3]);
    let updated_sum = recomposer.recompose();
    assert_eq!(runs.get(), 2);
    assert_eq!(updated_sum, 34);

    a.set(vec![3, 1]);
    let reordered_sum = recomposer.recompose();
    assert_eq!(runs.get(), 2);
    assert_eq!(reordered_sum, 34);

    println!("List total: {initial_sum} → {updated_sum}");
}

#[context(Composable)]
fn doubled(count: ScopedRcState<u32, DefaultChannel>) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node_value { Some(count.get() * 2) }
    }
}

#[context(Composable)]
fn collect_doubled(count: ScopedRcState<u32, DefaultChannel>) -> Vec<u32> {
    compose! {
        let output = call(Composable) doubled(count);
        restartable { output.iter().collect::<Vec<_>>() }
    }
}

fn run_output() {
    let count = ScopedRcState::<_, DefaultChannel>::new(0);
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    let observed = count.clone();
    let (recomposer, initial) =
        ResultRecomposer::<DefaultChannel, _>::start_subscribed(move || {
            root_slots.enter(|slots| collect_doubled(observed.clone(), &providers, slots))
        });

    assert_eq!(initial, [0]);
    count.set(1);
    let values = recomposer.recompose();
    assert_eq!(values, [2]);
    println!("Doubled count: {values:?}");
}

struct Item {
    id: u32,
    name: String,
}

impl Item {
    fn new(id: u32, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

#[context(Composable)]
fn row_label(name: String) -> Rc<String> {
    compose! {
        remember [name] { Rc::new(name.to_uppercase()) }
    }
}

#[context(Composable)]
fn rows(items: &[Item]) -> Vec<Rc<String>> {
    compose! {
        let mut result = Vec::new();
        for item in items {
            key(item.id) {
                result.push(call(Composable) row_label(item.name.clone()));
            }
        }
        result
    }
}

fn run_rows() {
    let group = SlotGroup::new();
    let providers = ProviderMap::new();
    let mut items = [Item::new(1, "apple"), Item::new(2, "pear")];
    let first = group.enter(|slots| rows(&items, &providers, slots));

    items.swap(0, 1);
    let reordered = group.enter(|slots| rows(&items, &providers, slots));
    assert!(Rc::ptr_eq(&first[0], &reordered[1]));
    assert!(Rc::ptr_eq(&first[1], &reordered[0]));

    items[0].name = "plum".into();
    let edited = group.enter(|slots| rows(&items, &providers, slots));
    assert_eq!(edited[0].as_str(), "PLUM");
    assert!(Rc::ptr_eq(&reordered[1], &edited[1]));
    println!("Rows reuse their cache across reordering");
}

struct PageVisit(String);

impl LifecycleObserver for PageVisit {
    fn on_activated(&mut self) {
        println!("{}", self.0);
    }
}

#[context(Composable)]
fn page_visit(page: ScopedRcState<String, DefaultChannel>) {
    compose! {
        let page = page.get();
        lifecycle [page] {
            let message = "Opened ".to_owned() + &page;
            PageVisit(message)
        };
    }
}

fn run_page_visit() {
    let page = ScopedRcState::<_, DefaultChannel>::new("Home".to_owned());
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    let observed = page.clone();
    RcRecomposer::<DefaultChannel>::start_with_observation(
        move || root_slots.enter(|slots| page_visit(observed.clone(), &providers, slots)),
        |recomposer, ()| {
            page.set("Settings".into());
            recomposer.recompose();
        },
    );
}

type FeedListener = Rc<dyn Fn(u32)>;

#[derive(Clone, Default)]
struct Feed(Rc<RefCell<SlotMap<DefaultKey, FeedListener>>>);

impl Feed {
    fn subscribe(&self, listener: impl Fn(u32) + 'static) -> FeedSubscription {
        let id = self.0.borrow_mut().insert(Rc::new(listener));
        FeedSubscription {
            feed: self.clone(),
            id,
        }
    }

    fn publish(&self, value: u32) {
        let listeners: Vec<_> = self.0.borrow().values().cloned().collect();
        for listener in listeners {
            listener(value);
        }
    }
}

impl PartialEq for Feed {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct FeedSubscription {
    feed: Feed,
    id: DefaultKey,
}

impl Drop for FeedSubscription {
    fn drop(&mut self) {
        let listener = self.feed.0.borrow_mut().remove(self.id);
        drop(listener);
    }
}

struct Subscription {
    feed: Feed,
    count: ScopedRcState<u32, DefaultChannel>,
    guard: Option<FeedSubscription>,
}

impl Subscription {
    fn new(feed: Feed, count: ScopedRcState<u32, DefaultChannel>) -> Self {
        Self {
            feed,
            count,
            guard: None,
        }
    }
}

impl LifecycleObserver for Subscription {
    fn on_activated(&mut self) {
        let count = self.count.clone();
        self.guard = Some(self.feed.subscribe(move |_| {
            count.set(count.get() + 1);
        }));
    }

    fn on_deactivated(&mut self) {
        drop(self.guard.take());
    }
}

#[context(Composable)]
fn subscription(enabled: ScopedRcState<bool, DefaultChannel>, feed: Feed) -> Option<u32> {
    compose! {
        let count = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_u32) };
        if enabled.get() {
            lifecycle [] {
                Subscription::new(feed.clone(), count.clone())
            };
            Some(count.get())
        } else {
            None
        }
    }
}

fn run_subscription() {
    let enabled = ScopedRcState::<_, DefaultChannel>::new(true);
    let feed = Feed::default();
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    let (recomposer, initial_count) = ResultRecomposer::<DefaultChannel, _>::start_subscribed({
        let enabled = enabled.clone();
        let feed = feed.clone();
        move || {
            root_slots.enter(|slots| subscription(enabled.clone(), feed.clone(), &providers, slots))
        }
    });
    assert_eq!(initial_count, Some(0));

    feed.publish(10);
    assert_eq!(recomposer.recompose(), Some(1));

    enabled.set(false);
    assert_eq!(recomposer.recompose(), None);
    feed.publish(20);

    enabled.set(true);
    assert_eq!(recomposer.recompose(), Some(1));
    feed.publish(30);
    let visible_count = recomposer.recompose().expect("the panel is open");
    assert_eq!(visible_count, 2);
    println!("Feed events received: {visible_count}");
}

struct PreviewTask {
    id: u32,
    loaded: ScopedRcState<Option<String>, DefaultChannel>,
    task: Option<JoinHandle<()>>,
}

impl PreviewTask {
    fn new(id: u32, loaded: ScopedRcState<Option<String>, DefaultChannel>) -> Self {
        Self {
            id,
            loaded,
            task: None,
        }
    }
}

impl LifecycleObserver for PreviewTask {
    fn on_activated(&mut self) {
        let id = self.id;
        let loaded = self.loaded.clone();
        self.task = Some(tokio::task::spawn_local(async move {
            let preview = load_preview(id).await;
            loaded.set(Some(preview));
        }));
    }

    fn on_deactivated(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

async fn load_preview(id: u32) -> String {
    tokio::task::yield_now().await;
    format!("Preview {id}")
}

#[context(Composable)]
fn preview(selected: ScopedRcState<u32, DefaultChannel>) -> Option<String> {
    compose! {
        let id = selected.get();
        let loaded = remember [id] { ScopedRcState::<_, DefaultChannel>::new(None) };
        match loaded.get() {
            Some(preview) => Some(preview),
            None => {
                lifecycle [id] {
                    PreviewTask::new(id, loaded.clone())
                };
                None
            }
        }
    }
}

fn run_preview() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut tasks = LocalSet::new();
    let _local_context = tasks.enter();
    let selected = ScopedRcState::<_, DefaultChannel>::new(1);
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    let (recomposer, initial_preview) = ResultRecomposer::<DefaultChannel, _>::start_subscribed({
        let selected = selected.clone();
        move || root_slots.enter(|slots| preview(selected.clone(), &providers, slots))
    });
    assert_eq!(initial_preview, None);

    selected.set(2);
    assert_eq!(recomposer.recompose(), None);
    runtime.block_on(&mut tasks);
    let visible_preview = recomposer.recompose().expect("the preview has loaded");
    assert_eq!(visible_preview, "Preview 2");
    println!("{visible_preview}");

    selected.set(3);
    assert_eq!(recomposer.recompose(), None);

    selected.set(2);
    assert_eq!(recomposer.recompose(), None);
    runtime.block_on(&mut tasks);
    assert_eq!(recomposer.recompose().as_deref(), Some("Preview 2"));
}

struct Locale;

impl ProviderKey for Locale {
    type Value = &'static str;
}

#[context(Providers)]
fn greeting() -> &'static str {
    compose! {
        match #Providers.binding::<Locale>() {
            "ru" => "Привет",
            _ => "Hello",
        }
    }
}

#[context(Providers)]
fn with_locale(
    locale: &'static str,
    body: ctx_args!(Providers, impl FnOnce() -> &'static str),
) -> &'static str {
    compose! {
        let child = #Providers.with_binding::<Locale>(locale);
        with_context { Providers: &child } { call(Providers) body() }
    }
}

#[context(Providers)]
fn greetings() -> (&'static str, &'static str) {
    compose! {
        let inherited = call(Providers) greeting();
        let localized = call(Providers) with_locale("ru") with ctx(Providers) || { call(Providers) greeting() };
        (inherited, localized)
    }
}

fn run_greeting() {
    let providers = ProviderMap::new().with_binding::<Locale>("en");
    let (inherited, localized) = greetings(&providers);
    assert_eq!((inherited, localized), ("Hello", "Привет"));
    assert_eq!(providers.binding::<Locale>(), "en");
    println!("Greetings: {inherited}, {localized}");
}

fn main() {
    let relay = RcStateEventRelay::<DefaultChannel>::new();
    relay.with_installed(|| {
        run_sum_lists();
        run_output();
        run_subscription();
        run_preview();
    });
    run_rows();
    run_page_visit();
    run_greeting();
}
