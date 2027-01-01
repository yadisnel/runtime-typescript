# Contract: escape rules

| Use of a value allocated at site S | Effect on S |
| --- | --- |
| Local variable, argument to a function whose summary says "does not capture" | none |
| Returned from a function | the caller's classification of the call result applies |
| Stored into a field of an object O | S takes the classification of O |
| Stored into a module binding that some code reads, `rt:core` local storage, `rt:cache` | heap |
| Captured by a closure C | S takes the classification of C |
| Passed to `setTimeout`, `setInterval`, a server `task`, `submitTo` | heap (copied for `submitTo`) |
| Resolved into a promise awaited only within the request | arena |
| Resolved into a promise stored beyond the request | heap |
| Passed to a native function without the `nocapture` annotation | heap |
| Made by a native function with others in it, such as the strings of `split` | the region of the longest-lived of them |
| Thrown | the classification of the catch site's use; in an `async` function, that of its promise too |

A value in the frame of its function (`stack`) has a fixed size (an object, a closure, a cell of a captured variable),
is made once, and only variables and arguments hold it: a value that an object, an array, a closure or a cell holds, or
that is thrown, is in the arena, because the IR has no store of a pointer to a frame. An `async` function and a
generator keep no value in the frame, since theirs live in their state. The state of an `async` function lives as long
as its task and its promise as long as what holds the result of the call, so a promise that escapes does not take the
state with it. The state holds the arguments and the environment. When nothing waits for the task of one call, or when
code that is not known may call the function, the arguments of every call are in the heap, and so are the environment
and what the function captures. What a function asks of what it captures goes to the function that makes it, since that
one may return it without calling it. The same goes for what it gives to a function it captures when any code may call
it. When what a captured function returns or throws must live as long as the core, each call of the function that
captures it asks for that, and so does the function that makes it when code that is not known may call it. Any code may
call a function that something in the heap holds. The state of a generator, its arguments, its object and what it gives
are in the heap, since whoever has the object may go on with it at any time. The rest of the values that do not outlive
the request are in the arena.

A request starts at the function that gives an application its requests and at the exports the router names.
The values its caller sees (what it returns or throws, what its parameters hold) live at least as long as the request.

The `fetch` of an application is called for requests only when nothing but the server can call it: the default export of
`src/main.ts` is an object literal without spreads or accessors, the program names that object nowhere else, and none of
its functions uses `this`. In any other object literal, code that is not known may call the `fetch`, and what it returns
is on the heap. The `fetch` of a class is a method, which is known by its type.

A promise is awaited within the request when the call that makes it is the operand of an `await` or of a `return`.
Any other promise is stored: an exception between making it and awaiting it would leave its task running after the
response. The same goes for `Promise.all`, which rejects while other tasks still run. The task of such a promise runs
without the arena of the request from its first suspension on, so what it allocates then is on the heap; the runtime
clears the current arena when it resumes one.

A function has one version for all its callers, so an object it makes is on the heap as soon as one of them needs it there.
A function of `std/lang` that is under 200 instructions, may give an object and neither makes functions nor suspends has two
at most. A call that names it runs the version for requests when nothing that the call asks for takes an object of the
function to the heap, and the usual version otherwise. A call through a value runs the usual one. The executable has only
the versions that some call runs.
What the function stores in that object, and what any caller stores in it later, is then on the heap for every caller.

The array of a rest parameter is made by the caller, so its allocation is at the call. When the value of a call is not
known, the array goes where the functions the value may be need it.

A call through a type whose rest parameter is elsewhere, or that has none, makes the array on the way to the function,
where nothing says which function it is. If the array lives as long as the core, the function moves it to the heap when it
begins (`rt_array_kept`); its elements are already there.

A text and a number hold nothing, so two objects that hold the same one share nothing else. Any other value that goes from
one object to another makes what both hold live as long as the longest-lived of them. A value whose type says that it is a
text, a number or another that holds nothing is no function either, also when it is read from an object that is not known.

A call of the member `name` runs the methods of the classes that the type of the receiver admits, and what the objects it
admits hold under that name: a field of another class with the same name is not one of them. When only objects of one
class are of that type, since it has a private or protected member, and the program makes none, the call never runs.
A call runs a static method only when its class has every member that the type of the receiver asks for.
`JSON.stringify` only reads its value, and calls every `toJSON` and accessor that an object inside may have.

What a function throws is told apart from what it returns, also in a function that its caller gives. `String` of a value
that holds nothing, as a number, throws nothing and keeps nothing, since no `toString` runs. Of a string, it is the same
string.

A variable of a module that some code assigns and no code that runs reads keeps nothing, and the executable does not store
what is assigned to it. An exported variable counts as read, and so does one whose new value comes from the old one
(`x += 1`, `x ??= y`). A read that only gives the variable its value back does not count: `const old = current;` and later
`current = old;`, where the function uses the constant `old` for nothing else. The value of the assignment is still that
of its right side. In a development build, where a debugger shows the variables of the modules, the ones of the program
count as read, and only those of the library do not.

A function that calls a function value which its callers give says of each position whether some argument there may hold
something, and whether some call reads the result. An argument that holds nothing, as `undefined`, joins nothing with the
ones that other functions give in its place. A result that no call reads joins nothing either: what the function value
returns lives as long as it asks by itself. When the call makes a promise, that nothing waits for it still counts.

The calls of the functions that one object holds are told apart by whether what they give first is an error. A call that
gives an error does not run a function whose first parameter admits none of the errors that calls give, and one that gives
another value, or nothing, does not run a function that takes only errors: the error that is given to a `fallback` does not
reach the `children` beside it, which take an output. The types say it: the one that the call declares for its first
parameter and the one that the function does must have no value in common. In generic code the type is each one that the
program gives to the type parameter. Any other call may run all the functions of the object.

A member that is called is an accessor when the object may be a literal and some class or literal has an accessor of that
name. When the type admits only objects of classes, it is one when one of those classes has it, or when it is a static
accessor of any class. A pattern that takes apart the value of an expression reads the members that the type of the
expression has.

A field for a function holds none when every class with a field of that name declares it for a function and begins it with
nothing, and no code of the program writes that name. A program with a write by a key whose names are not known has no such
field.

The code that makes the hash of a key reads the getters of the key and calls the function that it is given. It calls no
method of the objects that the type of the key admits.

A function value is resolved where it is called. The summary of a function says which functions it returns, throws or
stores in what its callers have, and what each of those captures counts as a part of its value, so the caller that gets
one knows its code: a closure that a request gets and calls stays in the arena of that request. When the value is stored
in something that lives as long as the core, or is given to a function that is not known, any code may call it: what it
returns and what is stored in its arguments is on the heap. A native function not listed in
`crates/rtc-analysis/src/natives.rs` has the `nocapture` annotation only when its declaration says so.

A call of a function value follows at most eight functions that others make, and sixteen in a function that the server
calls with a request, whose answer may be a page of many components. When the value may be more than that, the call is one of a
function that is not known: what it is given and what it returns live as long as the core.

Cost rule: when a function runs both inside and outside requests and allocates in the arena, it is compiled
twice if it is under 200 instructions, counted as `inlining.md` counts them, and with a branch on the current arena
otherwise. The branch is in the runtime: `rt_alloc_arena` takes the heap when there is no arena.
