+++
severity = "warning"
summary = "The cores of a program share something of a crate that can change."
help = "Keep the state in a `thread_local!`, or put `#[rt::export(blocking)]` on the functions that use it."
+++

A program of rt has a core for each processor. Two of them can be in the same function of a crate. A `static mut` that two cores
write breaks the memory of the program. A core that waits for a `Mutex`, an `RwLock` or a `Condvar` stops every request
that it has. With `thread_local!` each core has its own state. A function with `blocking` runs on the threads of the
pool, where waiting stops nobody.

The warning is for the crates of this machine that export a function without `blocking`.
