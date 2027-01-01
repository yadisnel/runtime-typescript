# Contract: scheduled jobs

Exports of `rt:http` (`schedule`), configuration, commands and endpoint.

### `schedule`

```ts
function schedule(name: string, cron: string, f: (ctx: JobContext) => Promise<void>, options?: { timezone?: string; overlap?: "skip" | "queue" | "allow"; timeout?: Duration; retries?: i32 }): void;
```

Declares a scheduled job at module level: standard five-field cron syntax plus `@hourly`, `@daily`, `@weekly`, `@monthly`; a literal cron string is checked at compile time (`job::bad-cron`), and so is a literal `timezone`
(`time::unknown-zone`). A name has letters, digits, `.`, `_` and `-`, and starts with a letter or a digit. At run
time, a wrong or repeated name throws `RangeError` with the code `ERR_JOB_NAME`, a cron string that does not parse one
with `ERR_BAD_CRON`, and a `jobs.leader` that the program does not have one with `ERR_JOB_LEADER`.

| Option | Default | Meaning |
| --- | --- | --- |
| `timezone` | `"UTC"` | The zone on whose clock `cron` is read. Every replica reads the same one, whatever its `TZ` is. |
| `overlap` | `"skip"` | What a run does when the one before it has not ended: it is recorded as skipped (`skip`), waits for it (`queue`) or starts beside it (`allow`). |
| `timeout` | none | How long an attempt lasts before its `signal` is aborted with a `TimeoutError`. The attempt fails then, also when `f` does not stop. |
| `retries` | `0` | How many times a run that fails is tried again: after 1 s, and after twice the time before for each one that follows, up to 1 minute. |

### `JobContext`

```ts
interface JobContext { scheduledAt: Timestamp; attempt: i32; signal: AbortSignal; log: Logger }
```

`scheduledAt` is the time that the schedule gives, which every attempt of the run shares; the attempt may start later.
`attempt` is 1 the first time. `signal` is aborted when the attempt times out. `log` has the fields `job` and `attempt`.

### `single runner`

```ts
[jobs] leader = "local" | "database" | "redis" | "nats"
```

Each run executes once: on one core of one process. With `local` the process runs it on core 0; with a shared backend one of the processes takes the run, and the others wait until it ends. A script that imports a module with jobs meets there too. The jobs of the program of `rt test` run as with `local`.

| `leader` | Where the processes meet |
| --- | --- |
| `database` | The tables `rt_jobs` and `rt_job_runs` of `[database]`, which the program makes when they are not there. |
| `redis` | The server of `REDIS_URL`, in the keys that start with `rt:jobs:`. |
| `nats` | The bucket `rt_jobs` of the servers of `NATS_URL`, which has `JetStream`. |

Each job has a state there with its last runs and who does the ones that have not ended. A process that changes it names
the revision it has read, and the change of the second of two processes is refused. The one that does a run writes every
5 s that it lives. When the others see no word from it for 15 s, by their own clocks, one of them does the run again from
its first attempt. A process that cannot reach the server for 15 s aborts the `signal` of its runs, since another one may
have taken them. No run begins while the server does not answer: it waits, and the log says so.

### `missed runs`

```ts
[jobs] catch_up = "none" | "latest" | "all"
```

Runs missed while no process was up: none, the latest one, or all, recorded in the backend. A run is missed when its
time went by over a minute ago; one that is less late runs. With a shared backend, the last run is the last one that some process ended. With `all` the missed runs go one after another. A job
without records has missed nothing.

### `run records`

```ts
[jobs] storage = ".rt/jobs"
```

The records go to the shared backend. With `leader = "local"`, `storage` is their folder, from the working directory of the process. Each job has the file
`<name>.jsonl` with a line of JSON for each attempt: `scheduledAt`, `startedAt`, `endedAt`, `milliseconds`, `attempt` (0 for a skipped
run), `result` (`"done"`, `"failed"` or `"skipped"`), `core`, and `error` when it failed. The last 1000 stay. A job runs
also when its records cannot be read or written, and the log says so.

### `Shutdown of the jobs`

```ts
[shutdown] drain = "30s"
```

At the end of the process, with its `onStop` hooks, no more runs begin and no attempt is made again. A run that
another process does is left to it. The runs that there are have nine tenths of `shutdown.drain` to end. Then their `signal` is aborted, and one that has not ended when
the time is over counts as a hook that did not end. With a shared backend another process does the run that this one left.

### `rt jobs`

```ts
rt jobs list | run <name> | history <name>
```

Talks to the process that runs in the folder of the project. `list` shows each job with its next run and the result of the
last one, `run` does one now and waits until it ends, and `history` shows the last 20 records, the newest first. With
`--json` they print the JSON of `/_rt/jobs`, the record of the run, and the list of the records.

A run asked for with `run` has the time of the clock as `scheduledAt` and follows `overlap`, `timeout` and `retries`. The
command ends with 1 when the run fails, when there is no such job, and when no process runs.

The process listens on a socket of the folder `run` in `jobs.storage`, which only its user can open. With
`leader = "local"`, `history` reads the files of `jobs.storage` instead, so it needs no process.

### `/_rt/jobs`

```ts
GET /_rt/jobs
```

A JSON list with an object for each job: `name`, `cron`, `timezone`, `next` (the time of the next run, or `null`),
`running` (the runs that this process does or waits for) and `last` (the last record, or `null`). It answers only to the
addresses of `observability.allow`, as the other `/_rt/` paths do, and 404 in a program without jobs.
