//! Aligned inline storage for heterogeneous values with checked positional access.

use std::alloc::{
    Layout,
    alloc,
    dealloc,
    handle_alloc_error,
};
use std::any::TypeId;
use std::cmp;
use std::mem::{
    align_of,
    size_of,
};
use std::ptr::{
    self,
    NonNull,
};

const MIN_CAPACITY: usize = 64;

type DropRecord = unsafe fn(*mut u8);

#[derive(Clone, Copy)]
#[repr(C)]
struct RecordHeader {
    drop_started: bool,
    value_type: TypeId,
    record_len: usize,
    drop_record: DropRecord,
}

#[derive(Clone, Copy)]
struct RecordLayout {
    value_offset: usize,
    end: usize,
    alignment: usize,
}

impl RecordLayout {
    fn record_len(self, start: usize) -> usize {
        self.end
            .checked_sub(start)
            .expect("buffer record end follows its start")
    }
}

/// One allocation containing a positional sequence of arbitrary typed values.
pub(super) struct SlotBuffer {
    pointer: NonNull<u8>,
    len: usize,
    capacity: usize,
    alignment: usize,
}

impl Default for SlotBuffer {
    fn default() -> Self {
        Self {
            pointer: NonNull::dangling(),
            len: 0,
            capacity: 0,
            alignment: align_of::<RecordHeader>(),
        }
    }
}

impl SlotBuffer {
    /// Returns the next stored value, or `None` when the cursor is at the end.
    ///
    /// A present record advances the byte cursor. A concrete type mismatch is
    /// a positional collection contract error and panics before forming `&T`.
    pub(super) fn next<T>(&self, cursor: &mut usize) -> Option<&T>
    where
        T: 'static,
    {
        if *cursor == self.len {
            return None;
        }

        if *cursor > self.len {
            panic!("okinawa_slots.buffer.contract: cursor passed the buffer end");
        }

        let layout = record_layout::<T>(*cursor);

        self.validate_record::<T>(*cursor, layout);

        let value = unsafe {
            // SAFETY: type, bounds, and alignment were validated above.
            &*self.pointer.as_ptr().add(layout.value_offset).cast::<T>()
        };

        *cursor = layout.end;

        Some(value)
    }

    /// Appends a value at an end cursor and advances it past the new record.
    pub(super) fn push<T>(&mut self, cursor: &mut usize, value: T)
    where
        T: 'static,
    {
        if *cursor != self.len {
            panic!("okinawa_slots.buffer.contract: append cursor is not at the buffer end");
        }

        let start = *cursor;
        let layout = record_layout::<T>(start);

        self.reserve(layout.end, layout.alignment);

        let header = RecordHeader {
            drop_started: false,
            value_type: TypeId::of::<T>(),
            record_len: layout.record_len(start),
            drop_record: drop_value::<T>,
        };

        unsafe {
            // SAFETY: reserve established capacity and alignment for both writes.
            ptr::write(
                self.pointer.as_ptr().add(start).cast::<RecordHeader>(),
                header,
            );
            ptr::write(
                self.pointer.as_ptr().add(layout.value_offset).cast::<T>(),
                value,
            );
        }

        self.len = layout.end;
        *cursor = layout.end;
    }

    /// Replaces the value beginning at `start` with another value of the same type.
    pub(super) fn replace<T>(&mut self, start: usize, value: T)
    where
        T: 'static,
    {
        let layout = record_layout::<T>(start);
        let old_header = self.validate_record::<T>(start, layout);
        let drop_started_header = RecordHeader {
            drop_started: true,
            value_type: old_header.value_type,
            record_len: old_header.record_len,
            drop_record: drop_nothing,
        };

        unsafe {
            // SAFETY: validation proved that `start` is this record's header.
            ptr::write(
                self.pointer.as_ptr().add(start).cast::<RecordHeader>(),
                drop_started_header,
            );

            // SAFETY: the copied header describes the initialized old value.
            (old_header.drop_record)(self.pointer.as_ptr().add(start));

            ptr::write(
                self.pointer.as_ptr().add(layout.value_offset).cast::<T>(),
                value,
            );
            ptr::write(
                self.pointer.as_ptr().add(start).cast::<RecordHeader>(),
                RecordHeader {
                    drop_started: false,
                    value_type: TypeId::of::<T>(),
                    record_len: layout.record_len(start),
                    drop_record: drop_value::<T>,
                },
            );
        }
    }

    /// Drops all records beginning at `new_len` and shortens the buffer.
    pub(super) fn truncate(&mut self, new_len: usize) {
        if new_len > self.len {
            panic!("okinawa_slots.buffer.contract: truncation passed the buffer end");
        }

        if new_len == self.len {
            return;
        }

        self.assert_record_boundary(new_len);

        let old_len = self.len;

        // Removed bytes become unreachable before user destructors are called.
        // A panicking destructor may leak the remaining suffix, but it cannot
        // make that suffix observable or droppable a second time.
        self.len = new_len;

        let mut offset = new_len;

        while offset < old_len {
            let header = self.read_header_with_limit(offset, old_len);
            let next = offset
                .checked_add(header.record_len)
                .filter(|next| *next <= old_len)
                .unwrap_or_else(|| panic!("okinawa_slots.buffer.contract: corrupt record length"));

            if !header.drop_started {
                unsafe {
                    // SAFETY: the header owns the initialized record at `offset`.
                    (header.drop_record)(self.pointer.as_ptr().add(offset));
                }
            }

            offset = next;
        }
    }

    pub(super) fn clear(&mut self) {
        self.truncate(0);
    }

    fn validate_record<T>(&self, start: usize, layout: RecordLayout) -> RecordHeader
    where
        T: 'static,
    {
        if start >= self.len {
            panic!("okinawa_slots.buffer.contract: cursor passed the buffer end");
        }

        let header = self.read_header_with_limit(start, self.len);

        if header.drop_started {
            panic!("okinawa_slots.buffer.contract: record destructor has already started");
        }

        if header.value_type != TypeId::of::<T>() {
            panic!("okinawa_slots.buffer.contract: positional value type changed");
        }

        if header.record_len != layout.record_len(start) || layout.end > self.len {
            panic!("okinawa_slots.buffer.contract: positional value layout changed");
        }

        header
    }

    fn read_header_with_limit(&self, offset: usize, limit: usize) -> RecordHeader {
        if !offset.is_multiple_of(align_of::<RecordHeader>())
            || offset
                .checked_add(size_of::<RecordHeader>())
                .is_none_or(|end| end > limit)
        {
            panic!("okinawa_slots.buffer.contract: invalid record boundary");
        }

        unsafe {
            // SAFETY: bounds and header alignment were checked above.
            ptr::read(self.pointer.as_ptr().add(offset).cast::<RecordHeader>())
        }
    }

    fn assert_record_boundary(&self, target: usize) {
        let mut offset = 0;

        while offset < target {
            let header = self.read_header_with_limit(offset, self.len);

            offset = offset
                .checked_add(header.record_len)
                .filter(|next| *next <= target)
                .unwrap_or_else(|| {
                    panic!("okinawa_slots.buffer.contract: cursor is not a record boundary")
                });
        }

        if offset != target {
            panic!("okinawa_slots.buffer.contract: cursor is not a record boundary");
        }
    }

    fn reserve(&mut self, required_capacity: usize, required_alignment: usize) {
        let new_alignment = cmp::max(self.alignment, required_alignment);

        if required_capacity <= self.capacity && new_alignment == self.alignment {
            return;
        }

        let new_capacity = if required_capacity <= self.capacity {
            self.capacity
        } else {
            cmp::max(
                MIN_CAPACITY,
                required_capacity
                    .checked_next_power_of_two()
                    .unwrap_or_else(|| {
                        panic!("okinawa_slots.buffer.contract: buffer is too large")
                    }),
            )
        };

        let new_layout = allocation_layout(new_capacity, new_alignment);
        let raw = unsafe {
            // SAFETY: the layout has non-zero size and valid alignment.
            alloc(new_layout)
        };
        let new_pointer = NonNull::new(raw).unwrap_or_else(|| handle_alloc_error(new_layout));

        if self.len != 0 {
            unsafe {
                // SAFETY: both allocations cover `len` bytes and do not overlap.
                ptr::copy_nonoverlapping(self.pointer.as_ptr(), new_pointer.as_ptr(), self.len);
            }
        }

        if self.capacity != 0 {
            let old_layout = allocation_layout(self.capacity, self.alignment);

            unsafe {
                // SAFETY: this pointer was allocated with exactly `old_layout`.
                dealloc(self.pointer.as_ptr(), old_layout);
            }
        }

        self.pointer = new_pointer;
        self.capacity = new_capacity;
        self.alignment = new_alignment;
    }
}

impl Drop for SlotBuffer {
    fn drop(&mut self) {
        self.clear();

        if self.capacity != 0 {
            let layout = allocation_layout(self.capacity, self.alignment);

            unsafe {
                // SAFETY: this is the live allocation owned by the buffer.
                dealloc(self.pointer.as_ptr(), layout);
            }
        }
    }
}

fn record_layout<T>(start: usize) -> RecordLayout {
    let value_offset = align_up(
        checked_add(start, size_of::<RecordHeader>()),
        align_of::<T>(),
    );
    let end = align_up(
        checked_add(value_offset, size_of::<T>()),
        align_of::<RecordHeader>(),
    );

    RecordLayout {
        value_offset,
        end,
        alignment: cmp::max(align_of::<RecordHeader>(), align_of::<T>()),
    }
}

fn checked_add(left: usize, right: usize) -> usize {
    left.checked_add(right)
        .unwrap_or_else(|| panic!("okinawa_slots.buffer.contract: record layout overflow"))
}

fn align_up(value: usize, alignment: usize) -> usize {
    debug_assert!(alignment.is_power_of_two());

    checked_add(value, alignment - 1) & !(alignment - 1)
}

fn align_pointer(pointer: *mut u8, alignment: usize) -> *mut u8 {
    pointer.map_addr(|address| align_up(address, alignment))
}

fn allocation_layout(size: usize, alignment: usize) -> Layout {
    Layout::from_size_align(size, alignment)
        .unwrap_or_else(|_| panic!("okinawa_slots.buffer.contract: invalid allocation layout"))
}

unsafe fn drop_value<T>(record: *mut u8) {
    let after_header = unsafe {
        // SAFETY: every record contains an initialized header prefix.
        record.add(size_of::<RecordHeader>())
    };
    let value_pointer = align_pointer(after_header, align_of::<T>()).cast::<T>();

    unsafe {
        // SAFETY: the matching type header initialized one `T` here.
        ptr::drop_in_place(value_pointer);
    }
}

unsafe fn drop_nothing(_record: *mut u8) {}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::{
        AssertUnwindSafe,
        catch_unwind,
    };
    use std::rc::Rc;

    use super::SlotBuffer;

    struct DropValue(Rc<Cell<usize>>);

    impl Drop for DropValue {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[derive(Clone)]
    #[repr(align(64))]
    struct AlignedValue(u64);

    struct MaybePanickingDrop {
        panic_on_drop: bool,
    }

    impl Drop for MaybePanickingDrop {
        fn drop(&mut self) {
            assert!(!self.panic_on_drop, "drop panic");
        }
    }

    #[test]
    fn stores_mixed_values_and_preserves_alignment_after_growth() {
        let mut buffer = SlotBuffer::default();
        let mut cursor = 0;

        buffer.push(&mut cursor, 7_u8);
        buffer.push(&mut cursor, String::from("value"));
        buffer.push(&mut cursor, AlignedValue(11));

        let mut cursor = 0;

        assert_eq!(buffer.next::<u8>(&mut cursor).copied(), Some(7));
        assert_eq!(
            buffer.next::<String>(&mut cursor).map(String::as_str),
            Some("value")
        );
        assert_eq!(
            buffer
                .next::<AlignedValue>(&mut cursor)
                .map(|value| value.0),
            Some(11)
        );
        assert!(buffer.next::<u32>(&mut cursor).is_none());
    }

    #[test]
    fn replaces_a_value_without_interpreting_it() {
        let mut buffer = SlotBuffer::default();
        let mut cursor = 0;
        let start = cursor;

        buffer.push(&mut cursor, String::from("old"));
        buffer.replace(start, String::from("new"));

        let mut cursor = 0;

        assert_eq!(
            buffer.next::<String>(&mut cursor).map(String::as_str),
            Some("new")
        );
    }

    #[test]
    fn truncation_drops_only_removed_values() {
        let drops = Rc::new(Cell::new(0));
        let mut buffer = SlotBuffer::default();
        let mut cursor = 0;

        buffer.push(&mut cursor, DropValue(Rc::clone(&drops)));

        let first_end = cursor;

        buffer.push(&mut cursor, DropValue(Rc::clone(&drops)));

        buffer.truncate(first_end);

        assert_eq!(drops.get(), 1);

        buffer.clear();

        assert_eq!(drops.get(), 2);
    }

    #[test]
    fn panicking_replacement_marks_the_record_drop_as_started() {
        let mut buffer = SlotBuffer::default();
        let mut cursor = 0;
        let start = cursor;

        buffer.push(
            &mut cursor,
            MaybePanickingDrop {
                panic_on_drop: true,
            },
        );

        assert!(
            catch_unwind(AssertUnwindSafe(|| buffer.replace(
                start,
                MaybePanickingDrop {
                    panic_on_drop: false,
                }
            )))
            .is_err()
        );

        let mut cursor = 0;

        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = buffer.next::<MaybePanickingDrop>(&mut cursor);
            }))
            .is_err()
        );
    }

    #[test]
    #[should_panic(expected = "positional value type changed")]
    fn changed_positional_type_panics_before_casting() {
        let mut buffer = SlotBuffer::default();
        let mut cursor = 0;

        buffer.push(&mut cursor, 1_u32);

        let mut cursor = 0;
        let _ = buffer.next::<String>(&mut cursor);
    }
}
