#![cfg(test)]

use crate::alloc::{Allocator, SliceWrapper};
use std::vec::Vec;

use super::{BrotliDecompressStream, BrotliResult, BrotliState, HuffmanCode};

struct FailSecondBlockTreeAllocation<AllocHC> {
    alloc: AllocHC,
    block_tree_allocations: u8,
}

struct FailFirstHtreeAllocation<AllocU32> {
    alloc: AllocU32,
    failed: bool,
}

impl<AllocU32> FailFirstHtreeAllocation<AllocU32> {
    fn new(alloc: AllocU32) -> Self {
        FailFirstHtreeAllocation { alloc, failed: false }
    }
}

impl<AllocU32: Allocator<u32>> Allocator<u32> for FailFirstHtreeAllocation<AllocU32> {
    type AllocatedMemory = AllocU32::AllocatedMemory;

    fn alloc_cell(&mut self, len: usize) -> Self::AllocatedMemory {
        if !self.failed {
            self.failed = true;
            return Self::AllocatedMemory::default();
        }
        self.alloc.alloc_cell(len)
    }

    fn free_cell(&mut self, data: Self::AllocatedMemory) {
        self.alloc.free_cell(data);
    }
}

impl<AllocHC> FailSecondBlockTreeAllocation<AllocHC> {
    fn new(alloc: AllocHC) -> Self {
        FailSecondBlockTreeAllocation { alloc, block_tree_allocations: 0 }
    }
}

impl<AllocHC: Allocator<HuffmanCode>> Allocator<HuffmanCode> for FailSecondBlockTreeAllocation<AllocHC> {
    type AllocatedMemory = AllocHC::AllocatedMemory;

    fn alloc_cell(&mut self, len: usize) -> Self::AllocatedMemory {
        if len == 3 * super::huffman::BROTLI_HUFFMAN_MAX_SIZE_258 as usize
            || len == 3 * super::huffman::BROTLI_HUFFMAN_MAX_SIZE_26 as usize
        {
            self.block_tree_allocations += 1;
            if self.block_tree_allocations == 2 {
                return Self::AllocatedMemory::default();
            }
        }
        self.alloc.alloc_cell(len)
    }

    fn free_cell(&mut self, data: Self::AllocatedMemory) {
        self.alloc.free_cell(data);
    }
}

fn oneshot(input: &mut [u8], output: &mut [u8]) -> (BrotliResult, usize, usize) {
    let mut available_out: usize = output.len();
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = crate::alloc::StandardAlloc::default();
    let stack_hc_allocator = crate::alloc::StandardAlloc::default();
    let mut available_in: usize = input.len();
    let mut input_offset: usize = 0;
    let mut output_offset: usize = 0;
    let mut written: usize = 0;
    let mut brotli_state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input[..],
        &mut available_out,
        &mut output_offset,
        output,
        &mut written,
        &mut brotli_state,
    );
    (result, input_offset, output_offset)
}

// As oneshot, with at most in_chunk bytes of input and out_chunk bytes of
// output space per call.
fn decode_in_chunks(
    input: &[u8],
    output: &mut [u8],
    in_chunk: usize,
    out_chunk: usize,
) -> (BrotliResult, usize, usize) {
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = crate::alloc::StandardAlloc::default();
    let stack_hc_allocator = crate::alloc::StandardAlloc::default();
    let mut brotli_state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    let mut input_offset: usize = 0;
    let mut output_offset: usize = 0;
    let mut written: usize = 0;
    loop {
        let mut available_in = core::cmp::min(in_chunk, input.len() - input_offset);
        let mut available_out = core::cmp::min(out_chunk, output.len() - output_offset);
        let result = BrotliDecompressStream(
            &mut available_in,
            &mut input_offset,
            input,
            &mut available_out,
            &mut output_offset,
            output,
            &mut written,
            &mut brotli_state,
        );
        match result {
            BrotliResult::NeedsMoreInput if input_offset < input.len() => {}
            BrotliResult::NeedsMoreOutput if output_offset < output.len() => {}
            _ => return (result, input_offset, output_offset),
        }
    }
}

#[test]
fn test_block_len_trees_allocation_failure() {
    // testdata/fuzz502.compressed: its first metablock has several block types,
    // which is when the block type and length trees are allocated.
    let input = [0xe2u8, 0xe1, 0x84, 0x88, 0x6a, 0x56, 0x30, 0x80, 0xe0, 0x39, 0x16, 0x03, 0xe4, 0x30, 0xf9];
    let mut output = [0u8; 1];
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = crate::alloc::StandardAlloc::default();
    let stack_hc_allocator = FailSecondBlockTreeAllocation::new(crate::alloc::StandardAlloc::default());
    let mut state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    let mut available_in = input.len();
    let mut input_offset = 0;
    let mut available_out = output.len();
    let mut output_offset = 0;
    let mut total_out = 0;

    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input,
        &mut available_out,
        &mut output_offset,
        &mut output,
        &mut total_out,
        &mut state,
    );

    match result {
        BrotliResult::ResultFailure => {}
        _ => panic!("block_len_trees allocation failure must fail decoding"),
    }
    match state.error_code {
        super::state::BrotliDecoderErrorCode::BROTLI_DECODER_ERROR_ALLOC_BLOCK_TYPE_TREES => {}
        _ => panic!("unexpected decoder error after block_len_trees allocation failure"),
    }
}

#[test]
fn test_stream_without_block_switches_needs_no_block_trees() {
    // An empty stream decodes even if the block tree allocations would fail.
    let input = [0x06u8];
    let mut output = [0u8; 1];
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = crate::alloc::StandardAlloc::default();
    let stack_hc_allocator = FailSecondBlockTreeAllocation::new(crate::alloc::StandardAlloc::default());
    let mut state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    let mut available_in = input.len();
    let mut input_offset = 0;
    let mut available_out = output.len();
    let mut output_offset = 0;
    let mut total_out = 0;
    match BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input,
        &mut available_out,
        &mut output_offset,
        &mut output,
        &mut total_out,
        &mut state,
    ) {
        BrotliResult::ResultSuccess => {}
        _ => panic!("an empty stream must decode without the block trees"),
    }
    assert_eq!(state.alloc_hc.block_tree_allocations, 0);
}

// Records whether the block trees are allocated after a HuffmanCode allocation
// has been freed, as the tree groups are at the end of each metablock.
struct BlockTreesAfterFree<AllocHC> {
    alloc: AllocHC,
    freed: bool,
    block_trees: usize,
    block_trees_after_free: bool,
}

impl<AllocHC: Allocator<HuffmanCode>> Allocator<HuffmanCode> for BlockTreesAfterFree<AllocHC> {
    type AllocatedMemory = AllocHC::AllocatedMemory;

    fn alloc_cell(&mut self, len: usize) -> Self::AllocatedMemory {
        if len == 3 * super::huffman::BROTLI_HUFFMAN_MAX_SIZE_258 as usize
            || len == 3 * super::huffman::BROTLI_HUFFMAN_MAX_SIZE_26 as usize
        {
            self.block_trees += 1;
            self.block_trees_after_free |= self.freed;
        }
        self.alloc.alloc_cell(len)
    }

    fn free_cell(&mut self, data: Self::AllocatedMemory) {
        self.freed |= !data.slice().is_empty();
        self.alloc.free_cell(data);
    }
}

// The C encoder at quality 5, window 16, given the first 300 bytes of
// alice29.txt, a flush, then the next 8000: the flushed first metablock has no
// block switches, the second has, so the block trees are first needed after
// the first tree groups are freed.
#[test]
fn test_block_switches_after_a_flushed_metablock() {
    let mut input = include_bytes!("../../tests/data/flushed_then_block_switches.compressed").to_vec();
    let expected = &include_bytes!("../../tests/data/alice29.txt")[..8300];
    let mut output = vec![0u8; expected.len() + 1];
    let (result, _, written) = oneshot_std(&mut input, &mut output);
    match result {
        BrotliResult::ResultSuccess => {}
        _ => panic!("decoding failed"),
    }
    assert_eq!(&output[..written], expected);
}

macro_rules! streams {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../../tests/data/", $name, ".compressed")))),*]
    };
}

// Every stream of the corpus.
const STREAMS: &[(&str, &[u8])] = streams!(
    "10x10y"
    "64x"
    "alice29.txt"
    "asyoulik.txt"
    "backward65536"
    "borked"
    "compressed_file"
    "compressed_repeated"
    "empty"
    "ends_with_truncated_dictionary"
    "flushed_then_block_switches"
    "fuzz502"
    "lcet10.txt"
    "mapsdatazrh"
    "metablock_reset"
    "monkey"
    "plrabn12.txt"
    "quickfox"
    "quickfox_repeated"
    "random_org_10k.bin"
    "random_then_unicode"
    "ukkonooa"
    "x"
    "xyzzy"
    "zeros"
);

// The block trees are allocated only when first needed, but never after a
// tree group has been freed: in a pool allocator that never merges what it
// gets back, they then cannot take a gap that a later tree group would have
// reused, so the pool never needs more than when they were allocated first.
#[test]
fn test_block_trees_are_never_allocated_after_a_free() {
    let (mut with_trees, mut without_trees) = (0, 0);
    for (name, input) in STREAMS {
        let mut state = BrotliState::new(
            crate::alloc::StandardAlloc::default(),
            crate::alloc::StandardAlloc::default(),
            BlockTreesAfterFree {
                alloc: crate::alloc::StandardAlloc::default(),
                freed: false,
                block_trees: 0,
                block_trees_after_free: false,
            },
        );
        let mut available_in = input.len();
        let mut input_offset = 0;
        let mut total_out = 0;
        let mut output = [0u8; 65536];
        loop {
            let mut available_out = output.len();
            let mut output_offset = 0;
            match BrotliDecompressStream(
                &mut available_in,
                &mut input_offset,
                input,
                &mut available_out,
                &mut output_offset,
                &mut output,
                &mut total_out,
                &mut state,
            ) {
                BrotliResult::NeedsMoreOutput => {}
                _ => break,
            }
        }
        assert!(!state.alloc_hc.block_trees_after_free, "{name}");
        if state.alloc_hc.block_trees != 0 { with_trees += 1 } else { without_trees += 1 }
    }
    // Guard against the corpus not covering both cases.
    assert!(with_trees >= 5 && without_trees >= 5, "{} {}", with_trees, without_trees);
}

#[test]
fn test_hgroup_htrees_allocation_failure() {
    let input = [0x1b, 0x13, 0x00, 0x00, 0xa4, 0xb0, 0xb2, 0xea, 0x81, 0x47, 0x02, 0x8a];
    let mut output = [0u8; 20];
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = FailFirstHtreeAllocation::new(crate::alloc::StandardAlloc::default());
    let stack_hc_allocator = crate::alloc::StandardAlloc::default();
    let mut state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    let mut available_in = input.len();
    let mut input_offset = 0;
    let mut available_out = output.len();
    let mut output_offset = 0;
    let mut total_out = 0;

    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input,
        &mut available_out,
        &mut output_offset,
        &mut output,
        &mut total_out,
        &mut state,
    );

    match result {
        BrotliResult::ResultFailure => {}
        _ => panic!("hgroup htrees allocation failure must fail decoding"),
    }
    match state.error_code {
        super::state::BrotliDecoderErrorCode::BROTLI_DECODER_ERROR_ALLOC_TREE_GROUPS => {}
        _ => panic!("unexpected decoder error after hgroup htrees allocation failure"),
    }
}

#[test]
fn test_rejects_invalid_carry_buffer_length() {
    let input = [];
    let mut output = [];
    let stack_u8_allocator = crate::alloc::StandardAlloc::default();
    let stack_u32_allocator = crate::alloc::StandardAlloc::default();
    let stack_hc_allocator = crate::alloc::StandardAlloc::default();
    let mut state = BrotliState::new(stack_u8_allocator, stack_u32_allocator, stack_hc_allocator);
    state.buffer_length = state.buffer.len() as u32 + 1;
    let mut available_in = 0;
    let mut input_offset = 0;
    let mut available_out = 0;
    let mut output_offset = 0;
    let mut total_out = 0;

    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input,
        &mut available_out,
        &mut output_offset,
        &mut output,
        &mut total_out,
        &mut state,
    );

    match result {
        BrotliResult::ResultFailure => {}
        _ => panic!("invalid carry-buffer length must fail decoding"),
    }
    match state.error_code {
        super::state::BrotliDecoderErrorCode::BROTLI_DECODER_ERROR_UNREACHABLE => {}
        _ => panic!("unexpected decoder error for invalid carry-buffer length"),
    }
}

// Heap-backed (StandardAlloc) variant of oneshot for files that require more
// than 100KB of buffer to decompress.
fn oneshot_std(input: &mut [u8], output: &mut [u8]) -> (BrotliResult, usize, usize) {
    let mut available_out: usize = output.len();
    let mut available_in: usize = input.len();
    let mut input_offset: usize = 0;
    let mut output_offset: usize = 0;
    let mut written: usize = 0;
    let mut brotli_state = BrotliState::new(
        crate::alloc::StandardAlloc::default(),
        crate::alloc::StandardAlloc::default(),
        crate::alloc::StandardAlloc::default(),
    );
    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        &input[..],
        &mut available_out,
        &mut output_offset,
        output,
        &mut written,
        &mut brotli_state,
    );
    (result, input_offset, output_offset)
}

#[test]
fn test_10x10y() {
    const BUFFER_SIZE: usize = 2048;
    let mut input: [u8; 12] = [0x1b, 0x13, 0x00, 0x00, 0xa4, 0xb0, 0xb2, 0xea, 0x81, 0x47, 0x02, 0x8a];
    let mut output = [0u8; BUFFER_SIZE];
    let (result, input_offset, output_offset) = oneshot(&mut input[..], &mut output[..]);
    match result {
        BrotliResult::ResultSuccess => {}
        other => panic!("{other:?}"),
    }
    let mut i: usize = 0;
    while i < 10 {
        assert_eq!(output[i], b'X');
        assert_eq!(output[i + 10], b'Y');
        i += 1;
    }
    assert_eq!(output_offset, 20);
    assert_eq!(input_offset, input.len());
}

#[test]
fn test_x() {
    const BUFFER_SIZE: usize = 128;
    let mut input: [u8; 5] = [0x0b, 0x00, 0x80, 0x58, 0x03];
    let mut output = [0u8; BUFFER_SIZE];
    let (result, input_offset, output_offset) = oneshot(&mut input[..], &mut output[..]);
    match result {
        BrotliResult::ResultSuccess => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(output[0], b'X');
    assert_eq!(output_offset, 1);
    assert_eq!(input_offset, input.len());
}

// 60 lines of "The quick brown fox jumps over the lazy dog <i> times.\n",
// compressed at quality 5 with a 4 MiB window (lgwin 22), flushing every 700
// bytes. As with fast or flushing encoders, the data sits in metablocks that
// are not the last one. The ring buffer grows only as that data needs, here
// 1 KiB, then 2 KiB, then 4 KiB, where it used to take the whole 4 MiB window.
// So the stream decodes within a 16 KiB pool, and every later metablock
// copies from bytes decoded before a growth.
#[test]
fn test_flushed_stream_grows_ring_buffer_in_small_pool() {
    let input: [u8; 181] = [
        0x8b, 0x5d, 0x01, 0x00, 0xc4, 0x60, 0x97, 0x9e, 0xd0, 0x01, 0xb5, 0x86, 0x78, 0x20, 0xf5, 0x63, 0x0c, 0xc4,
        0xc1, 0x01, 0xd8, 0x40, 0xe4, 0xe4, 0x41, 0x12, 0x58, 0x06, 0x01, 0x50, 0x30, 0x91, 0xa3, 0x80, 0x5b, 0x72,
        0x90, 0x27, 0xb6, 0x15, 0x9a, 0xbf, 0xc8, 0xfb, 0xf2, 0xcc, 0xa8, 0x97, 0x17, 0xfd, 0x35, 0xad, 0x07, 0x96,
        0xbb, 0xda, 0x3f, 0x30, 0x5e, 0x63, 0xfa, 0x3f, 0x94, 0x4b, 0x03, 0x0e, 0x65, 0xed, 0xa0, 0x44, 0xe4, 0x82,
        0x4b, 0xae, 0xb8, 0xe6, 0x86, 0x5b, 0xee, 0xb8, 0xe7, 0x61, 0x40, 0xcc, 0xa2, 0x9e, 0x5e, 0x60, 0x00, 0xd8,
        0x15, 0x00, 0x40, 0x2a, 0x46, 0xa6, 0x9d, 0x71, 0xa2, 0x08, 0x25, 0x46, 0x31, 0x7b, 0x9e, 0xe7, 0x79, 0x9e,
        0xd7, 0xef, 0xf7, 0xfb, 0xfd, 0xd7, 0x00, 0xd8, 0x15, 0x00, 0x40, 0x4a, 0x66, 0x26, 0x9d, 0x48, 0xc2, 0x88,
        0x00, 0x02, 0xcf, 0xf3, 0x3c, 0xdf, 0xf7, 0x7d, 0xdf, 0xf7, 0xfd, 0x37, 0x00, 0xd8, 0x15, 0x00, 0x40, 0x92,
        0x66, 0xa6, 0x26, 0x9d, 0x40, 0xc2, 0x88, 0x00, 0x12, 0x9f, 0xe7, 0x79, 0x9e, 0xe7, 0x79, 0x9e, 0xe7, 0xf9,
        0xbf, 0x01, 0xd1, 0x1a, 0x00, 0x40, 0xa2, 0x26, 0x9d, 0x30, 0xe2, 0x81, 0x00, 0x26, 0xef, 0xbd, 0xf7, 0xde,
        0x07,
    ];
    let mut expected = [0u8; 3230];
    let mut len = 0;
    for i in 0..60u8 {
        let digits = [b'0' + i / 10, b'0' + i % 10];
        let number: &[u8] = if i < 10 { &digits[1..] } else { &digits[..] };
        for part in [&b"The quick brown fox jumps over the lazy dog "[..], number, &b" times.\n"[..]].iter() {
            expected[len..len + part.len()].clone_from_slice(part);
            len += part.len();
        }
    }
    assert_eq!(len, expected.len());
    // One call, then byte by byte, then odd chunks, each in a fresh 16 KiB pool.
    for &(in_chunk, out_chunk) in &[(usize::MAX, usize::MAX), (1, 1), (7, 13)] {
        let mut output = [0u8; 4096];
        let (result, input_offset, output_offset) = decode_in_chunks(&input[..], &mut output[..], in_chunk, out_chunk);
        match result {
            BrotliResult::ResultSuccess => {}
            other => panic!("{other:?}"),
        }
        assert_eq!(output_offset, expected.len());
        assert_eq!(input_offset, input.len());
        assert!(output[..output_offset] == expected[..]);
    }
}

#[test]
fn test_corrupt_input_large_distance_code() {
    const BUFFER_SIZE: usize = 128;
    let mut input: [u8; 46] = [
        17, 139, 32, 255, 8, 0, 136, 255, 32, 46, 146, 32, 255, 255, 255, 255, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32,
        32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32,
    ];
    let mut output = [0u8; BUFFER_SIZE];
    let (result, _, _) = oneshot(&mut input[..], &mut output[..]);
    match result {
        BrotliResult::ResultFailure => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn test_empty() {
    const BUFFER_SIZE: usize = 128;
    let mut input: [u8; 1] = [0x06];
    let mut output = [0u8; BUFFER_SIZE];
    let (result, input_offset, output_offset) = oneshot(&mut input[..], &mut output[..]);
    match result {
        BrotliResult::ResultSuccess => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(output_offset, 0);
    assert_eq!(input_offset, input.len());
}
const QF_BUFFER_SIZE: usize = 180 * 1024;

/// The decompressor needs a 256K ring buffer so should use std heap allocation.
#[test]
fn test_quickfox_repeated_custom() {
    let mut input: [u8; 58] = [
        0x5B, 0xFF, 0xAF, 0x02, 0xC0, 0x22, 0x79, 0x5C, 0xFB, 0x5A, 0x8C, 0x42, 0x3B, 0xF4, 0x25, 0x55, 0x19, 0x5A,
        0x92, 0x99, 0xB1, 0x35, 0xC8, 0x19, 0x9E, 0x9E, 0x0A, 0x7B, 0x4B, 0x90, 0xB9, 0x3C, 0x98, 0xC8, 0x09, 0x40,
        0xF3, 0xE6, 0xD9, 0x4D, 0xE4, 0x6D, 0x65, 0x1B, 0x27, 0x87, 0x13, 0x5F, 0xA6, 0xE9, 0x30, 0x96, 0x7B, 0x3C,
        0x15, 0xD8, 0x53, 0x1C,
    ];

    let mut quick_fox_output: Vec<u8> = vec![0u8; QF_BUFFER_SIZE];
    let (result, input_offset, output_offset) = oneshot_std(&mut input[..], &mut quick_fox_output[..]);
    match result {
        BrotliResult::ResultSuccess => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(output_offset, 176128);
    assert_eq!(input_offset, input.len());
    const fox: [u8; 0x2b] = [
        0x54, 0x68, 0x65, 0x20, 0x71, 0x75, 0x69, 0x63, 0x6B, 0x20, 0x62, 0x72, 0x6F, 0x77, 0x6E, 0x20, 0x66, 0x6F,
        0x78, 0x20, 0x6A, 0x75, 0x6D, 0x70, 0x73, 0x20, 0x6F, 0x76, 0x65, 0x72, 0x20, 0x74, 0x68, 0x65, 0x20, 0x6C,
        0x61, 0x7A, 0x79, 0x20, 0x64, 0x6F, 0x67,
    ];
    let mut index: usize = 0;
    for item in quick_fox_output[0..176128].iter() {
        assert_eq!(*item, fox[index]);
        index += 1;
        if index == 0x2b {
            index = 0;
        }
    }
}

fn decode_stream_chunked_std(
    compressed: &[u8],
    in_chunks: &[usize],
    out_chunk: usize,
) -> Result<Vec<u8>, (BrotliResult, Vec<u8>)> {
    let mut state = BrotliState::new(
        crate::alloc::StandardAlloc::default(),
        crate::alloc::StandardAlloc::default(),
        crate::alloc::StandardAlloc::default(),
    );
    let mut out = Vec::new();
    let mut out_buf = vec![0u8; out_chunk.max(1)];
    let mut in_pos = 0usize;
    let mut step = 0usize;
    let mut avail_in = 0usize;
    let mut in_off = 0usize;
    let mut slice_end = 0usize;

    loop {
        if avail_in == 0 && in_pos < compressed.len() {
            let c = in_chunks[step % in_chunks.len()].max(1);
            step += 1;
            slice_end = in_pos.saturating_add(c).min(compressed.len());
            avail_in = slice_end - in_pos;
            in_off = 0;
        }
        let in_slice = &compressed[in_pos..slice_end];
        let mut avail_out = out_buf.len();
        let mut out_off = 0usize;
        let mut total_out = 0usize;
        let res = BrotliDecompressStream(
            &mut avail_in,
            &mut in_off,
            in_slice,
            &mut avail_out,
            &mut out_off,
            &mut out_buf,
            &mut total_out,
            &mut state,
        );
        out.extend_from_slice(&out_buf[..out_off]);
        if avail_in == 0 {
            in_pos = slice_end;
            in_off = 0;
        }
        match res {
            BrotliResult::ResultSuccess => return Ok(out),
            BrotliResult::NeedsMoreInput => {
                if in_pos >= compressed.len() && avail_in == 0 {
                    return Err((res, out));
                }
            }
            BrotliResult::NeedsMoreOutput => {
                if out_off == 0 {
                    return Err((res, out));
                }
            }
            BrotliResult::ResultFailure => return Err((res, out)),
        }
    }
}

// Exercises the fast-to-safe bit-reader handoff at chunk boundaries
// (`27`/`28`/`29` bytes for `ProcessCommands`, `17`/`18`/`19` bytes for
// `ReadSymbolCodeLengths`, `1`-byte in/out, and prime steps), plus
// deterministic truncations and single-bit corruptions.
#[test]
fn test_streaming_chunk_boundaries_and_corruptions() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "alice29",
            include_bytes!("../../tests/data/alice29.txt.compressed"),
            include_bytes!("../../tests/data/alice29.txt"),
        ),
        (
            "asyoulik",
            include_bytes!("../../tests/data/asyoulik.txt.compressed"),
            include_bytes!("../../tests/data/asyoulik.txt"),
        ),
        (
            "lcet10",
            include_bytes!("../../tests/data/lcet10.txt.compressed"),
            include_bytes!("../../tests/data/lcet10.txt"),
        ),
        (
            "plrabn12",
            include_bytes!("../../tests/data/plrabn12.txt.compressed"),
            include_bytes!("../../tests/data/plrabn12.txt"),
        ),
        (
            "mapsdatazrh",
            include_bytes!("../../tests/data/mapsdatazrh.compressed"),
            include_bytes!("../../tests/data/mapsdatazrh"),
        ),
        (
            "flushed_then_block_switches",
            include_bytes!("../../tests/data/flushed_then_block_switches.compressed"),
            &include_bytes!("../../tests/data/alice29.txt")[..8300],
        ),
        ("monkey", include_bytes!("../../tests/data/monkey.compressed"), include_bytes!("../../tests/data/monkey")),
        (
            "ukkonooa",
            include_bytes!("../../tests/data/ukkonooa.compressed"),
            include_bytes!("../../tests/data/ukkonooa"),
        ),
        (
            "quickfox_repeated",
            include_bytes!("../../tests/data/quickfox_repeated.compressed"),
            include_bytes!("../../tests/data/quickfox_repeated"),
        ),
        ("empty", include_bytes!("../../tests/data/empty.compressed"), include_bytes!("../../tests/data/empty")),
    ];

    let patterns: &[(&[usize], usize)] = &[
        (&[usize::MAX], 65536),
        (&[27, 28, 29], 64),
        (&[17, 18, 19], 257),
        (&[7, 13, 1], 3),
        (&[1, 2, 3, 5, 8, 13, 21, 34], 128),
    ];

    for &(name, compressed, expected) in cases {
        for &(in_chunks, out_chunk) in patterns {
            let got = decode_stream_chunked_std(compressed, in_chunks, out_chunk)
                .unwrap_or_else(|(e, _)| panic!("{} failed with {:?} on {:?}", name, e, in_chunks));
            assert_eq!(got.as_slice(), expected, "{} mismatch on {:?}", name, in_chunks);
        }
        // 1-byte in / 1-byte out on the smaller streams to keep debug test time fast.
        if expected.len() <= 32768 {
            let got = decode_stream_chunked_std(compressed, &[1], 1)
                .unwrap_or_else(|(e, _)| panic!("{} failed on 1/1: {:?}", name, e));
            assert_eq!(got.as_slice(), expected, "{} mismatch on 1/1", name);
        }

        // Deterministic truncations must never succeed, panic, or trip a
        // `debug_assert!`, and any partial output emitted before `NeedsMoreInput`
        // must be an exact prefix of `expected`.
        let mut rng: u64 = 0x9e37_79b9_7f4a_7c15 ^ (compressed.len() as u64);
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for _ in 0..32 {
            let cut = (next_u64() as usize) % compressed.len();
            match decode_stream_chunked_std(&compressed[..cut], &[19, 28, 1], 64) {
                Ok(_) => panic!("{} truncated to {} bytes unexpectedly succeeded", name, cut),
                Err((res, out)) => {
                    assert!(
                        !matches!(res, BrotliResult::ResultSuccess),
                        "{} truncated to {} bytes returned {:?}",
                        name,
                        cut,
                        res
                    );
                    assert!(
                        out.len() <= expected.len() && out[..] == expected[..out.len()],
                        "{} truncated to {} bytes emitted non-prefix output ({} bytes)",
                        name,
                        cut,
                        out.len()
                    );
                }
            }
        }
        // Single-bit corruptions must never panic or trip a `debug_assert!`.
        let mut mutated = compressed.to_vec();
        for _ in 0..32 {
            let idx = (next_u64() as usize) % mutated.len();
            let bit = 1u8 << ((next_u64() as usize) & 7);
            mutated[idx] ^= bit;
            let _ = decode_stream_chunked_std(&mutated, &[17, 28, 5], 128);
            mutated[idx] ^= bit;
        }
    }
}
