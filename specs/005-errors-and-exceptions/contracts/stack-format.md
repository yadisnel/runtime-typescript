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
  whole list is in 017 `contracts/rt-lines.md`), the source path relative to the project root, line and column from 1.
- `Caused by:` blocks for each `cause`, up to 8 levels.
- The constructors of the error classes (`rt:errors.ts`) are not part of a stack and do not count for
  `Error.stackTraceLimit`. The functions the compiler adds are not part of it either.
- Frames of `rt:*` modules appear only when they are the throwing frame or with `RT_BACKTRACE=full`,
  which shows every frame of compiled code and one line `at <native>` for each run of native frames.
