+++
severity = "error"
summary = "A function of a crate takes or gives a Rust type that has no type in a program of rt."
help = "Use the type that the message says."
+++

Numbers, `bool`, text, bytes, `Option`, `Vec`, `Result`, and the structs and enums with `#[rt::export]` cross from Rust to
a program. A tuple, a map, a closure or a reference to anything else than text and bytes does not. Write a struct for a
tuple and a `Vec` of structs for a map.

```rust
#[rt::export]
pub fn size_of(png: &[u8]) -> (u32, u32) { /* … */ }
```

```rust
#[rt::export]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[rt::export]
pub fn size_of(png: &[u8]) -> Size { /* … */ }
```
