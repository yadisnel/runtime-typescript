# Specification 044: Server functions

**Branch**: `044-server-functions` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: design document chapter 9 (9.1 to 9.4), figure 8; decision D-013; review against modern frameworks (D-039); React 19 and Next.js 16 `useActionState`, `useOptimistic`, `useFormStatus`, `next/form`; SvelteKit form actions with `fail()`; design document chapter 9; review against modern frameworks (D-039); Vercel Cron Jobs, Nuxt scheduled tasks, Deno.cron; design document section 9.1 (`task`).

## Summary

A server function is code that lives in the executable but is called from an island as if it were local. The
compiler knows both sides, so from one typed declaration it generates the client stub, the HTTP route, the validator
of the input and the serializers of input and output: nobody writes schemas or endpoints by hand. There are five kinds
(section 9.1): `query` for reads (GET with an ETag), `action` for mutations and forms (POST that also works as a plain
form without JavaScript), `stream` for live updates over SSE or WebSocket, `task` for background jobs with no HTTP, and
`middleware` (033). Only what is wrapped in `query`, `action` or `stream` is reachable over HTTP; a `.server.ts` file
never reaches the client bundle. The URL name is a stable hash (D-013).


Server actions (044) run from a form with or without JavaScript, but the page had no standard way to get back
validation errors with the submitted values, show a pending state, apply an optimistic change, or show upload
progress. React 19, Next.js and SvelteKit made these the normal shape of a form. This specification adds them on top
of `action`: a `formAction` that returns field errors, hooks for action state, optimistic state and form status, a
`Field` component with accessible error wiring, and the same result delivered to the page when JavaScript is off.


Server `task`s (044) run background work that a request queues, but production applications also need work that runs
on a schedule: nightly reports, cache warming, cleanups, retries of failed webhooks. With several cores and several
replicas, a scheduled job must run once per scheduled time, not once per core or per machine. This specification adds
cron-style jobs with a single runner elected per run, missed-run policies, timeouts, retries and an admin view.

## User stories

### Story 1: a mutation from an island and from a plain form (P1)

As a developer, I want `darLike` of section 9.2 callable from an island with `useAction` and from a `<form>` without JavaScript.

Independent test: the `fullstack` example: the like button works with JavaScript and with JavaScript disabled; both paths validate and enforce CSRF.

Acceptance scenarios:

1. Given `<form action={darLike}>` with JavaScript off, when submitted, then the action runs and the browser is redirected back with a 303.
2. Given a request without the CSRF token, when posted, then the answer is 403 and the action does not run.

### Story 2: typed calls with validation (P1)

As a developer, I want the input validated from its type before my function runs, and errors returned typed.

Independent test: an action called with a wrong input from a crafted client; the function does not run and the client receives `FnError` with `fields`.

### Story 3: live data (P2)

As a developer of a dashboard, I want `stream` functions that push updates.

Independent test: a `stream` yielding every second, consumed by `useStream` across a reconnection.

### Story 4: background jobs (P2)

As a developer, I want to send emails in a `task` with retries, outside the request.

Independent test: a task that fails twice then succeeds runs three times and is not lost when the request ends.

### Story 5: a sign-up form that explains its errors (P1)

As a visitor, I want a form that keeps what I typed and shows each error next to its field, with or without JavaScript.

Independent test: the sign-up form of `examples/fullstack` submitted with invalid data in Chromium with JavaScript on and off.

Acceptance scenarios:

1. Given an invalid email with JavaScript off, when submitted, then the page re-renders after a 303 with the email field filled, `aria-invalid="true"` and the message `Enter a valid email address`.

### Story 6: instant feedback (P1)

As a visitor, I want my new comment to appear at once and disappear if saving fails.

Independent test: an optimistic comment with a server that fails half the requests.

### Story 7: a nightly job that runs once (P1)

As a developer, I want a cleanup at 03:00 Europe/Madrid that runs once even with three replicas of 16 cores.

Independent test: three processes with a PostgreSQL leader backend and a job every minute for an hour; 60 runs recorded, no duplicate.

Acceptance scenarios:

1. Given `schedule("cleanup", "0 3 * * *", cleanup, { timezone: "Europe/Madrid" })`, when the clock passes 03:00 including a daylight saving change, then one run happens per day, never two.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-server-functions.md` exists with its behaviour.
- **FR-002**: Only functions wrapped in `query`, `action` or `stream` and exported from `*.server.ts` files get routes; any other function of those files is private.
- **FR-003**: A `*.server.ts` module never enters client output; an island import of anything but a query, action or stream from it is `module::server-in-client`; for those, the import becomes a generated stub.
- **FR-004**: The URL name is the hash of D-013; `/_rt/fn` lists the hashes of the executable; an unknown hash answers 409 with `x-rt-reload: 1` and the client runtime reloads the page.
- **FR-005**: The input is decoded and validated by the validator generated from `I` (048) before the function runs; failures answer 400 with RFC 9457 problems and `fields`.
- **FR-006**: Actions require a CSRF token: a double-submit token in a `__Host-rt-csrf` cookie and a hidden field (forms) or header `x-rt-csrf` (fetch), plus an `Origin` check; the token is injected by `Form` and the client runtime; `csrf: false` must be explicit and is flagged by `rt lint`.
- **FR-007**: Body size limits and rate limits per action follow the options and D-035.
- **FR-008**: After an action, the client re-runs the loaders of the current page and the queries listed in `invalidates` or marked with `invalidate` (section 9.3).
- **FR-009**: Streams stay on their core; values are serialized per item; a client reconnection resumes with `Last-Event-ID` when the stream yields ids.
- **FR-010**: Tasks run on the core that enqueued them (or any process with a shared backend), with retries and per-core concurrency, under a task arena (011); a task enqueued during shutdown is persisted when the backend is shared and otherwise run before exit within the drain time (054).
- **FR-011**: Each function publishes metrics and spans named after its file and export (053).
- **FR-012**: Every entry of `contracts/api-forms.md` exists with its behaviour.
- **FR-013**: `formAction` decodes form fields into its input type with 048 and returns `ActionResult` with field errors and submitted values; it never returns password fields (`type=password`) or fields marked secret.
- **FR-014**: Without JavaScript the result reaches the next render through a sealed, one-time, `__Host-` flash cookie of at most 4 KiB; larger results keep only the errors.
- **FR-015**: `useActionState`, `useOptimistic` and `useFormStatus` follow the semantics of their React 19 namesakes on rt signals.
- **FR-016**: `Field` renders an accessible label, error list and attributes (`aria-invalid`, `aria-describedby`, `required`).
- **FR-017**: The CSRF protection of FR-006 applies to every `formAction`.
- **FR-018**: Every entry of `contracts/api-jobs.md` exists with its behaviour.
- **FR-019**: Cron parsing follows the five-field syntax with ranges, steps, lists and names, evaluated on the local clock of the job's time zone (028); a literal is checked at compile time. When the clock changes, a schedule that names its hours runs once for each time, and one for every hour follows the elapsed time.
- **FR-020**: Each run executes on a single core of a single process as elected by the configured backend; a runner that dies loses its lease after the heartbeat timeout and the run is retried by another process.
- **FR-021**: Overlap, timeouts, retries and missed-run policies follow the contract.
- **FR-022**: Runs are recorded (backend or local file) with scheduled time, start, end, result and attempt, shown by `rt jobs` and `/_rt/jobs`.
- **FR-023**: Jobs stop taking new runs at shutdown and the running ones get their signal aborted after the drain time (054).

### Success criteria

- **SC-001**: Every symbol has tests, including headless-browser tests with JavaScript on and off.
- **SC-002**: A query round trip from an island adds under 100 µs of server time over the function's own work.
- **SC-003**: The CSRF test corpus (missing token, wrong token, cross-origin `Origin`, token from another session) is refused 100 %.
- **SC-004**: Every entry has browser tests with JavaScript on and off.
- **SC-005**: The optimistic test shows no lost or duplicated comment over 1,000 submissions with 50 % failures.
- **SC-006**: Forms of `examples/fullstack` pass the axe accessibility checks.
- **SC-007**: One run per scheduled time across three replicas for a 24-hour accelerated clock (controlled clock of 055).
- **SC-008**: Every entry has tests with the four backends.
- **SC-009**: A job across the spring-forward and fall-back days runs once on each.

## Edge cases

- A renamed function during a rolling deployment: old clients get 409 and reload once (D-013).
- An action returning a non-serializable value: `fn::not-serializable` at compile time.
- A flash cookie that fails to decrypt: ignored, the form renders empty.
- Double submission: the second submit while pending is ignored by `Form`.
- A cron time that does not exist on a day (02:30 on spring-forward day in Madrid): the run happens at the next valid instant, when the clock jumps.
- A cron time that happens twice on a day (02:30 on fall-back day in Madrid): the run happens the first time. `* * * * *` runs every minute of both hours.
- Clock skew between replicas under 1 s: leases still give one runner.
