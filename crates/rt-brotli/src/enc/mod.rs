#[macro_use]
pub mod vectorization;
pub mod backward_references;
pub mod bit_cost;
pub mod block_split;
pub mod block_splitter;
pub mod brotli_bit_stream;
pub mod cluster;
pub mod combined_alloc;
pub mod command;
mod compat;
pub mod compress_fragment;
pub mod compress_fragment_two_pass;
pub mod constants;
pub mod dictionary_hash;
pub mod encode;
pub mod entropy_encode;
pub mod histogram;
pub mod literal_cost;
mod log_table_16;
mod log_table_8;
pub mod metablock;
pub mod static_dict;
pub mod static_dict_lut;
pub mod utf8_util;
pub mod util;

pub use self::backward_references::hash_to_binary_tree;

pub use self::util::floatX;

pub type s16 = compat::Compat16x16;
pub type v8 = compat::CompatF8;
pub type s8 = compat::Compat32x8;
