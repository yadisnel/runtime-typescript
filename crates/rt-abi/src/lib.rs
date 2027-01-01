//! The values of compiled programs and the entry points the code generator calls: the layout of every kind of
//! value (`contracts/layouts.md`), the strings and number conversions, `bigint` and the bits of `decimal`.
//! The object header and the core context are those of `rt-gc`, which stands below this crate.

pub mod alloc;
pub mod array;
pub mod backtrace;
pub mod bigint;
pub mod bigint_entry;
pub mod byte_search;
pub mod bytes;
pub mod bytes_entry;
pub mod calls;
pub mod clone_entry;
pub mod compression_entry;
pub mod comptime_entry;
pub mod console_entry;
pub mod constant_entry;
pub mod context_entry;
pub mod crypto_entry;
pub mod date_entry;
pub mod debugger;
pub mod decimal;
pub mod decimal_entry;
pub mod decimal_math;
pub mod dynamic;
pub mod encoded_entry;
pub mod encoding_entry;
pub mod entry;
pub mod error;
pub mod fail;
pub mod ffi_entry;
pub mod figures;
pub mod hash_entry;
pub mod image;
pub mod intl_entry;
pub mod jobs;
pub mod json_entry;
mod json_paths;
pub mod json_read;
pub mod json_write;
pub mod layouts;
pub mod lifecycle;
pub mod log_entry;
mod lsda;
pub mod math_entry;
pub mod microtasks;
pub mod num_format;
pub mod num_parse;
pub mod number_entry;
pub mod parcel;
pub mod preempt;
pub mod process_entry;
pub mod promise;
pub mod regex_entry;
mod regex_text;
pub mod rejection;
pub mod request_entry;
#[cfg(not(miri))]
pub mod settled;
pub mod shared_bytes;
pub mod smp_entry;
pub mod stack;
pub mod stray;
pub mod string;
mod string_entry;
mod string_methods;
pub mod string_object;
pub mod symbol;
pub mod symbolize;
mod table;
pub mod terminal;
pub mod test_entry;
mod text;
pub mod text_entry;
pub mod time_entry;
pub mod timers;
pub mod trace;
pub mod trace_context;
pub mod turns;
pub mod unicode_entry;
mod unwind;
pub mod uri_entry;
pub mod url_entry;
pub mod value_entry;
pub mod weak_entry;
mod wide;

pub use rt_gc::type_info::{AMBIGUOUS, ERROR, HELD_OPTIONAL, HELD_UNION, LIST, UNKNOWN_LIST};
pub use rt_gc::{core_ctx, header, object};

/// The version of what compiled code and this crate agree on: the layouts of the values, the entry points and their
/// calling convention. It grows by one with every change of them, and an object file or a crate built for
/// another version is refused.
pub const ABI_VERSION: u32 = 38;

/// Prepares the current core, whose heap is made, to run compiled code: the types of the errors, the queue of
/// microtasks, the unhandled rejections, and the roots they hold.
///
/// # Panics
///
/// When the core has no heap.
pub fn start_core() {
    console_entry::start();
    error::register_types();
    microtasks::start();
    rt_gc::Heap::add_root_source(rejection::roots);
    rt_gc::Heap::add_root_source(timers::roots);
    rt_gc::Heap::add_root_source(jobs::roots);
    rt_gc::Heap::add_root_source(smp_entry::roots);
    rt_gc::Heap::add_root_source(ffi_entry::roots);
    rt_gc::Heap::add_root_source(process_entry::roots);
    unwind::start();
}

/// Undoes [`start_core`], before the heap of the core ends.
pub fn stop_core() {
    microtasks::stop();
    rejection::stop();
    stray::stop();
    timers::stop();
    calls::stop();
    jobs::stop();
    smp_entry::stop();
    ffi_entry::stop();
    process_entry::stop();
}
