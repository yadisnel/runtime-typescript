# Data model: 044 Server functions

Function table entry (`.rt_fn`): hash, kind, file, export name, input and output type ids, options.

## Forms and optimistic UI

Flash cookie: sealed JSON of `ActionResult`, path of the page, expiry of 60 s.

## Scheduled jobs

Run record: job, scheduled at, runner (process and core), started, ended, result, attempt.
