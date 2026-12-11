# Contract: scheduled jobs

Exports of `rt:http` (`schedule`), configuration, commands and endpoint.

### `schedule`

```ts
function schedule(name: string, cron: string, f: (ctx: JobContext) => Promise<void>, options?: { timezone?: string; overlap?: "skip" | "queue" | "allow"; timeout?: Duration; retries?: i32 }): void;
```

Declares a scheduled job at module level: standard five-field cron syntax plus `@hourly`, `@daily`, `@weekly`, `@monthly`; a literal cron string is checked at compile time (`job::bad-cron`).

### `JobContext`

```ts
interface JobContext { scheduledAt: Timestamp; attempt: i32; signal: AbortSignal; log: Logger }
```

As described.

### `single runner`

```ts
[jobs] leader = "local" | "database" | "redis" | "nats"
```

Each run executes once: on one core of one process. With `local` the process runs it on core 0; with a shared backend a lease (a PostgreSQL advisory lock with heartbeat, a Redis key with expiry, or a NATS key-value entry with revision) elects the runner per run, so several replicas do not repeat it.

### `missed runs`

```ts
[jobs] catch_up = "none" | "latest" | "all"
```

Runs missed while no process was up: none, the latest one, or all, recorded in the backend.

### `rt jobs`

```ts
rt jobs list | run <name> | history <name>
```

Lists jobs with their next run, runs one now through the running executable's admin socket, and shows recent runs with duration and result.

### `/_rt/jobs`

```ts
GET /_rt/jobs
```

JSON of the jobs, their next run and last result; restricted like the other `/_rt/` endpoints (D-037).
