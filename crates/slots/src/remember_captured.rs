/// Remembers a container built from explicit captures, using those captures as keys.
///
/// Captures are identifiers implementing `Clone + PartialEq + 'static`. Their
/// clones form the `remember_keyed` key; on a cache miss they are cloned again
/// into same-named locals for `value`. The original bindings are not moved.
/// `value` runs only on a miss and must produce a `Clone + 'static` value. The
/// macro adds no callback wrapper, allocation, TLS access or scope of its own.
/// An empty capture list uses ordinary positional `remember`.
///
/// For callbacks, put the owning container constructor in `value`, for example
/// `UiAction::new(move || ...)` or `Rc::new(move || ...)`. The cached value and
/// returned clone are that container, not a separately stored inner closure.
///
/// All local captures must be listed, including values used only to construct
/// the container. The constructor is coerced to a function pointer and receives
/// the listed captures as arguments, so any additional local capture is a
/// compile error (even for `Copy` values or an empty capture list). Functions,
/// constants and statics remain accessible: they are not local captures.
/// The captures determine when the initializer runs again. State reads
/// and other actions performed by the initializer happen on cache misses.
///
/// ```
/// use okinawa_slots::{SlotGroup, remember_captured};
/// use std::rc::Rc;
///
/// let group = SlotGroup::new();
/// let label = String::from("hello");
/// let callback = group.enter(|slots| {
///     remember_captured!(slots, [label] => Rc::new(move || label.clone()))
/// });
/// assert_eq!(callback(), "hello");
/// assert_eq!(label, "hello"); // The caller still owns its capture.
/// ```
///
/// Unlisted captures in a nested callback are rejected, including `Copy` values:
///
/// ```compile_fail,E0308
/// use okinawa_slots::{SlotGroup, remember_captured};
/// use std::rc::Rc;
/// let key = 1usize;
/// let omitted = 2usize;
/// SlotGroup::new().enter(|slots| {
///     remember_captured!(slots, [key] => Rc::new(move || key + omitted))
/// });
/// ```
///
/// An empty list cannot capture outside locals either:
///
/// ```compile_fail,E0308
/// use okinawa_slots::{SlotGroup, remember_captured};
/// use std::rc::Rc;
/// let omitted = String::from("outside");
/// SlotGroup::new().enter(|slots| {
///     remember_captured!(slots, [] => Rc::new(move || omitted.clone()))
/// });
/// ```
///
/// Reading an unlisted local in the container constructor is also rejected:
///
/// ```compile_fail,E0308
/// use okinawa_slots::{SlotGroup, remember_captured};
/// use std::rc::Rc;
/// let key = 1usize;
/// let omitted = String::from("outside");
/// SlotGroup::new().enter(|slots| {
///     remember_captured!(slots, [key] => {
///         let label = omitted.clone();
///         Rc::new(move || (key, label.clone()))
///     })
/// });
/// ```
#[macro_export]
macro_rules! remember_captured {
    ($slots:expr, [] => $value:expr $(,)?) => {
        ($slots).remember({
            let constructor: fn() -> _ = || $value;

            constructor
        })
    };
    ($slots:expr, [$($capture:ident),+ $(,)?] => $value:expr $(,)?) => {
        ($slots).remember_keyed(
            ($(::core::clone::Clone::clone(&$capture),)+),
            || {
                fn construct<C, V>(captures: C, constructor: fn(C) -> V) -> V {
                    constructor(captures)
                }
                construct(
                    ($(::core::clone::Clone::clone(&$capture),)+),
                    |($($capture,)+)| $value,
                )
            },
        )
    };
}
