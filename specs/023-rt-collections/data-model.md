# Data model: 023 `rt:collections`

Swiss table: words of 8 control bytes, one word for each group of 8 slots, and a number of groups that is a power of two,
with a load factor of 7/8. A slot has the place of its entry. The keys, their hashes and the values are in three lists
without gaps, each unboxed by its type, and a removal moves the last entry to the place it leaves.

B-tree nodes: 15 keys, 16 children.
