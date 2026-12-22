//! The core context (010 FR-010): one per thread, zero until set, with the offsets generated code uses.

use rt_gc::core_ctx::{self, CoreContext, offset};

#[test]
fn a_new_thread_has_an_empty_context() {
    core_ctx::with(|core| {
        assert_eq!(core.core_id(), 0);
        assert!(!core.has_heap());
        assert!(core.arena().is_null());
        assert_eq!(core.random(), [0, 0]);
        assert_eq!(core.trace(), [0; 4]);
        assert!(core.microtasks().is_null() && core.rejections().is_null() && core.preemption().is_null());
    });
}

#[test]
fn each_thread_has_its_own() {
    core_ctx::with(|core| core.set_core_id(3));
    let mine = core_ctx::address() as usize;
    let (id, theirs) = std::thread::spawn(|| (core_ctx::with(CoreContext::core_id), core_ctx::address() as usize))
        .join()
        .expect("the thread ends");
    assert_eq!((id, core_ctx::with(CoreContext::core_id)), (0, 3));
    assert_ne!(mine, theirs);
    assert_eq!(mine, core_ctx::address() as usize, "stable for the life of the thread");
}

#[test]
fn generated_code_finds_each_field_at_its_offset() {
    let (mut queue, mut rejections, monitor) = (1_u8, 2_u8, 3_u8);
    core_ctx::with(|core| {
        core.set_core_id(9);
        core.set_microtasks((&raw mut queue).cast());
        core.set_preemption((&raw const monitor).cast());
        core.set_rejections((&raw mut rejections).cast());
        core.set_random([11, 12]);
        core.set_trace([21, 22, 23, 24]);
        let word = |at: usize| {
            // SAFETY: every offset of `offset` is an initialized, aligned word of the live context of this thread.
            unsafe { std::ptr::from_ref(core).cast::<usize>().byte_add(at).read() }
        };
        assert_eq!(word(offset::CORE_ID) & 0xFFFF_FFFF, 9);
        assert_eq!(word(offset::MICROTASKS), (&raw const queue).addr());
        assert_eq!(word(offset::PREEMPTION), (&raw const monitor).addr());
        assert_eq!(word(offset::REJECTIONS), (&raw const rejections).addr());
        assert_eq!((word(offset::RANDOM), word(offset::RANDOM + 8)), (11, 12));
        assert_eq!([0, 8, 16, 24].map(|i| word(offset::TRACE + i)), [21, 22, 23, 24]);
        assert_eq!([offset::HEAP, offset::ARENA, offset::ARENA_LO, offset::ARENA_SPAN].map(word), [0; 4]);
        assert_eq!(
            (core.microtasks().addr(), core.preemption().addr()),
            (word(offset::MICROTASKS), word(offset::PREEMPTION))
        );
        assert_eq!(core.rejections().addr(), word(offset::REJECTIONS));
    });
}
