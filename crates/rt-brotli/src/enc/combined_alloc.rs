pub use crate::memory::Allocator;

use crate::alloc::StandardAlloc;

use super::cluster::HistogramPair;
use super::command::Command;
use super::entropy_encode::HuffmanTree;
use super::hash_to_binary_tree::ZopfliNode;
use super::histogram::{ContextType, HistogramCommand, HistogramDistance, HistogramLiteral};

use super::{s16, v8};

pub trait BrotliAlloc:
    Allocator<u8>
    + Allocator<u16>
    + Allocator<i32>
    + Allocator<u32>
    + Allocator<u64>
    + Allocator<Command>
    + Allocator<super::util::floatX>
    + Allocator<v8>
    + Allocator<s16>
    + Allocator<HistogramLiteral>
    + Allocator<HistogramCommand>
    + Allocator<HistogramDistance>
    + Allocator<HistogramPair>
    + Allocator<ContextType>
    + Allocator<HuffmanTree>
    + Allocator<ZopfliNode>
{
}

impl BrotliAlloc for StandardAlloc {}
