//! The page under the stack of an engine thread cannot be written, in every build: before, only a build with debug
//! information had it (`DEBUG` of its build script), so an overflow wrote into the heap below in the others.
#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::hint::black_box;

use rt_engine::engine::core::thread::{ThreadAttributes, async_with_attributes};
use rt_engine::engine_test_case;

const STACK: usize = 128 << 10;

/// The start, the end and the permissions of each range of memory of the process, in order.
fn ranges() -> Vec<(usize, usize, String)> {
    let maps = std::fs::read_to_string("/proc/self/maps").expect("the memory of the process");
    let ranges = maps.lines().map(|line| {
        let mut words = line.split(' ');
        let (start, end) = words.next().and_then(|word| word.split_once('-')).expect("a range");
        let number = |text| usize::from_str_radix(text, 16).expect("an address");
        (number(start), number(end), words.next().expect("the permissions").to_owned())
    });
    ranges.collect()
}

engine_test_case!(the_page_under_the_stack_cannot_be_written, {
    let attributes = ThreadAttributes { stack_size: STACK, ..ThreadAttributes::default() };
    async_with_attributes(attributes, || {
        let here = 0_u8;
        let here = (&raw const *black_box(&here)).addr();
        let ranges = ranges();
        let stack = ranges
            .iter()
            .position(|(start, end, _)| (*start..*end).contains(&here))
            .expect("the stack");
        let (start, end, permissions) = &ranges[stack - 1];
        assert_eq!(*end, ranges[stack].0, "the guard is next to the stack");
        assert_eq!(permissions, "r--p");
        assert!(here - start <= STACK, "{:#x} is not of the stack of {here:#x}", start);
    })
});
