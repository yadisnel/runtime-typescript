# Contract: stack trace format

```text
TypeError: Cannot read the user
    at loadUser (src/server/users.server.ts:42:17)
    at async GET (src/routes/api/users/[id].ts:8:21)
    at async middleware (src/middleware.ts:6:23)
Caused by: Error: connection refused
    at connect (rt:postgres:pool.ts:120:9)
```

- First line: the output of `toString()`.
- One line per frame: four spaces, `at`, `async ` for an awaiting frame, the function name (`<anonymous>` for
  anonymous closures, `Class.method` for methods, `new Class` for constructors, `<module>` for the code of a module; the
  whole list is `contracts/rt-lines.md`), the source path relative to the project root, line and column from 1.
- The column is the one that V8 gives: that of the name in `a.b()`, in `a?.b()` and in a read of `a.b`; that of the `(` in
  a call of anything that does not end in a name, such as `f()()`, `a["b"]()` or `a.b?.()`; that of the `[` in a read of
  `a["b"]`; that of the text in a tagged template; and the start of any other expression. A write of a property has the
  start of the assignment, where V8 has its `=`.
- `Caused by:` blocks for each `cause` that is an `Error`, up to 8 levels. Any other cause ends them and is not in the
  stack, as in Node; `console` writes it after the stack, as `{ [cause]: 5 }`.
- The awaiting frames go after the calls under way: the function that waits for the promise of the last one, at the place
  of its `await`, then the one that waits for that function. They end at a promise that nothing waits for, or that
  several functions wait for, as in Node.
- The constructors of the error classes (`rt:errors.ts`) are not part of a stack and do not count for
  `Error.stackTraceLimit`. The functions the compiler adds are not part of it either.
- Frames of `rt:*` modules appear only when they are the throwing frame or with `RT_BACKTRACE=full`,
  which shows every frame of compiled code and one line `at <native>` for each run of native frames.
