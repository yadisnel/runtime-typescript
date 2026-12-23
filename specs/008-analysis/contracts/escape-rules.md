# Contract: escape rules

| Use of a value allocated at site S | Effect on S |
| --- | --- |
| Local variable, argument to a function whose summary says "does not capture" | none |
| Returned from a function | the caller's classification of the call result applies |
| Stored into a field of an object O | S takes the classification of O |
| Stored into a module binding, `rt:core` local storage, `rt:cache` | heap |
| Captured by a closure C | S takes the classification of C |
| Passed to `setTimeout`, `setInterval`, a server `task`, `submitTo` | heap (copied for `submitTo`, 030) |
| Resolved into a promise awaited only within the request | arena |
| Resolved into a promise stored beyond the request | heap |
| Passed to a native function without the `nocapture` annotation | heap |
| Made by a native function with others in it, such as the strings of `split` | the region of the longest-lived of them |
| Thrown | the classification of the catch site's use |

A value in the frame of its function (`stack`) has a fixed size (an object, a closure, a cell of a captured variable),
is made once, and only variables and arguments hold it: a value that an object, an array, a closure or a cell holds, or
that is thrown, is in the arena, because the IR has no store of a pointer to a frame (009). An `async` function and a
generator keep no value in the frame, since theirs live in their state. The state of an `async` function lives as long as
its task and its promise as long as what holds the result of the call, so a promise that escapes does not take the state
with it. The state holds the arguments. When nothing waits for the task of one call, the
arguments of every call of the function are in the heap. The state of a generator, its arguments, its object and what it
gives are in the heap, since whoever has the object may go on with it at any time. The rest of the values that do not outlive the
request are in the arena.

A request starts at the `fetch` of the default export of an entry module and at the exports the router names (040).
The values its caller sees (what it returns or throws, what its parameters hold) live at least as long as the request.

A promise is awaited within the request when the call that makes it is the operand of an `await` or of a `return`.
Any other promise is stored: an exception between making it and awaiting it would leave its task running after the
response. The same goes for `Promise.all`, which rejects while other tasks still run. The task of such a promise runs
without the arena of the request from its first suspension on, so what it allocates then is on the heap; the runtime
clears the current arena when it resumes one (011).

A function has one version for all its callers, so an object it makes is on the heap as soon as one of them needs it there.
What the function stores in that object, and what any caller stores in it later, is then on the heap for every caller.

The array of a rest parameter is made by the caller, so its allocation is at the call. When the value of a call is not
known, the array goes where the functions the value may be need it.

A function value is resolved where it is made: the caller that gives it knows its code. When its value is stored, returned
or given to a function that is not known, any code may call it: what it returns and what is stored in its arguments is
on the heap. A native function not listed in `crates/rtc-analysis/src/natives.rs` has the `nocapture` annotation only
when its declaration says so.

Cost rule of FR-005: when a function runs both inside and outside requests and allocates in the arena, it is compiled
twice if it is under 200 instructions, counted as `inlining.md` counts them, and with a branch on the current arena
otherwise. The branch is in the runtime: `rt_alloc_arena` takes the heap when there is no arena (010).
