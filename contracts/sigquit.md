# Contract: the report of `SIGQUIT`

A process that gets `SIGQUIT` writes this to standard error and goes on. Each core writes its own lines, so the lines of
two cores may come in any order.

```text
rt: stack on shard 0, in scheduling group main. Backtrace: 0x4a1c20 (GET src/app.ts:21:8) 0x4a0f04 0x39b1d8
rt: core 0: requests under way: 2
    GET /slow 12.408 s
    POST /users 0.031 s
```

- The first line comes at once, also from a core that does not end its turn: the signal interrupts its thread. The shard
  has the number of the core. Each frame is an address, and one of compiled code has its function, file, line and column
  after it.
- The requests come when the core ends the turn that it is running. The oldest goes first, each with its method, its path
  without the query, and the time since the server read it.
- The requests go through the buffer of the log, so a core does not wait for whoever reads standard error.
- `kill -s QUIT <pid>` reaches every core. A signal sent to the thread of one core gives the report of that core only.
