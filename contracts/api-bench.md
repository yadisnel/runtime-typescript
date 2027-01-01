# Contract: the benchmark scenarios

Scenarios, their method and targets.

### `bench/run.sh`

```ts
bench/run.sh <scenario> [--rounds 3] [--cores <n>] [--targets rt,node,bun,axum] [--out bench/results/]
bench/run.sh <scenario> --smoke
bench/run.sh reference --slowed <percent>
bench/run.sh reference --keep
bench/run.sh reference --prove
bench/run.sh --table
```

Builds each application, checks that each address answers what it must, runs the warm-up and the rounds, writes the result
with the machine and the versions, and prints the table. The server has `--cores` cores, half of the machine by default, and
the load generator has the others. Where a core has two threads, each thread counts as one and both go to the same side, so
`--cores` is an even number there. The applications take turns in each round, each with 10 connections to the database for
each core. One that does not start, that answers something else or whose load has an error has its reason in the table in
place of its numbers. A round in which heat slowed a core down is measured again. After three of them in a row the run ends
with 2, because the machine is too hot.
After the table comes each number that the scenario has to reach, and whether it does. The same order as axum means at
least a tenth of its requests per second.

`--table` writes the table of `bench/README.md` from the last result of each scenario on each architecture. A result with
fewer than three rounds has no place there. The run ends with 1 when `reference` finds a problem, and with 2 when an
argument is wrong or something that it needs is missing.

`--smoke` runs the scenario once with loads of one second and writes no result. It ends with 1 when a program does not
start, answers something else or has an error.

`--keep` makes the result of `reference` the baseline of its architecture, unless its rounds vary more than 10 %.

`--slowed 15` makes the server of `reference` stand still 15 % of the time. Its result has another name and no place in the
table. `--prove` is the test of the gate with it: a baseline that is not kept, three runs of the same build, which have to
pass, and one with the server slowed 15 %, which the gate has to find worse. It ends with 1 when one of them does not.

### `scenario plaintext`

```ts
TechEmpower plaintext: GET /plaintext, pipelined 16, 256 to 16,384 connections
```

Throughput target: same order as axum (chapter 14).

### `scenario json`

```ts
TechEmpower JSON serialization
```

Same order as axum.

### `scenario db`

```ts
TechEmpower single query, multiple queries (20), fortunes, updates on PostgreSQL 17
```

Same order as axum with `tokio-postgres`.

### `scenario latency`

```ts
Constant-rate load with `oha --latency-correction` at 50 % and 80 % of the measured maximum
```

p99 stable over 10 minutes with no GC spikes (p99.9 within 2 × p50).

### `scenario startup`

```ts
Time from `exec` to the first 200 on `/_rt/health`
```

The applications that are not of rt have no such address, and theirs is `/plaintext`.

Under 50 ms.

### `scenario size`

```ts
`rt build --release` of `examples/fullstack`, stripped
```

Under 20 MB.

### `scenario slow-clients`

```ts
10,000 connections that send the head of their request, one byte per second
```

Memory per in-flight request: a few KiB (under 8 KiB).

### `scenario dev-cycle`

```ts
`examples/modules-200`: save a route file, time to the new response under `rt dev`
```

The project gets a route `src/routes/bench.ts` that answers a number. A round starts `rt dev`, saves the file once without
counting it and then ten times with another number, and its result is the median of the ten.

The same round then saves `src/lib/m006.ts`, whose type others import, once and ten times more. Each save adds another
field to the type that it exports and makes objects of new types, and the route answers with the number that they hold.
The median of those ten is `exported type save_to_answer_ms`.

Both under 300 ms.

### `scenario client`

```ts
The client of `rt:http` and `reqwest`, 256 requests at a time against the axum application
```

At least 90 % of the requests per second of `reqwest`.

### `scenario profile`

```ts
TechEmpower JSON serialization while `/_rt/debug/profile` samples the cores, and with nobody asking for it
```

A round measures `examples/techempower`, with `[observability] profiling = true`, four times: alone, with a profile, with
a profile and alone. The number of each kind is the mean of its two times.

With a profile, at least 98 % of the requests per second that it has without one.

### `scenario log`

```ts
The same answer from an address that writes an `info` line of the log for each request and from one that writes none
```

At least 95 % of the requests per second without the line. The lines go to `/dev/null`.

### `scenario still`

```ts
A prerendered page, at 50 % of the measured maximum
```

p99 under 1 ms.

### `scenario image`

```ts
A picture of 1,200 × 800 at 640 points, which `imageRoute` keeps since the first request, at 50 % of the measured maximum
```

p99 under 1 ms.

### `scenario query`

```ts
2,000 requests per second of a query whose function gives back its input, and as many of a route that answers a text
```

The median of the query is under 100 µs over that of the route.

### `scenario holes`

```ts
1,000 requests per second of a page with `prerender = "partial"` whose hole waits 100 ms
```

p99 under 2 ms until the first byte.

### `scenario shell`

```ts
The home page of `examples/fullstack`, at 50 % of the measured maximum
```

p99 under 5 ms, until the last byte of the page.

### `scenario reads`

```ts
2,000 short requests per second while another request reads a file of 100 MB, again and again
```

p99 of the short requests under 2 ms.

### `scenario sockets`

```ts
10,000 WebSockets that say nothing for 5 s, and then a message of one that the server gives to all of them
```

The memory of the server for each WebSocket under 4,294 bytes, which is 4 GiB for a million, and under 5 ms from the message
until the last WebSocket has it. The clients are a program of rt, and their time to send and to receive counts.

### `scenario floods`

```ts
GET /plaintext with HTTP/2 while another client abuses the protocol in each known way, and with nobody doing it
```

`h2load` asks with 256 connections of 16 streams. The other client opens a connection, sends resets, `CONTINUATION`, `PING`,
`SETTINGS`, `WINDOW_UPDATE`, `PRIORITY_UPDATE` or large lists of fields past their limits, or a table of HPACK that is too
large, waits until the server closes and goes on with the next one. A round measures four times: alone, with that client,
with it and alone. The number of each kind is the mean of its two times.

With that client, at least 90 % of the requests per second that it has without it.

### `scenario grade`

```ts
The home page of `examples/fullstack` in Lighthouse, with its profile of a desktop
```

A round loads the page twice, each time in a new browser, and the second one counts. The score of performance is 100.

### `scenario release`

```ts
TechEmpower JSON serialization, built with `rt build --release` and with `rt build`
```

The release build has at least 1.3 times the requests per second of the other.

### `scenario command`

```ts
`rt --version`, from its start to its end
```

The median of 21 runs is under 20 ms.

### `scenario prepare`

```ts
`rt sql prepare` in a project with 200 queries, against the PostgreSQL of `DATABASE_URL`
```

The project has four tables and no records from another time. The median of 5 runs is under 5 s.

### `scenario locales`

```ts
A release build with the data of one language, and with that of each of ten more, one at a time
```

The program writes dates and amounts of money and compares texts, so the executable has all the data of its languages. Each
one adds under 400 KiB.

### `scenario tools`

```ts
The commands of rt on 8 cores, `--cores 8`, each in a project of its own
```

- `rt lint` of `examples/modules-200` takes under 300 ms, and `rt check --boundaries` of a workspace of 30 members under
  300 ms. Each is the median of 7 runs after one that is not counted.
- 1,000 small tests in 50 files run in under 2 s, as `rt test` says it: without the compilation.
- `rt build` of a site of 1,000 pages of Markdown, and `rt doc` of the standard library, take under 10 s with nothing kept
  from another time. Each is the median of 3 runs.

### `scenario resolver`

```ts
The versions of 300 packages, with 10 versions each and up to 5 dependencies for each version
```

The metadata of the packages is in memory, as after the first read of a registry. The median of 21 runs is under 200 ms.

### `scenario reference`

```ts
The subset run by the gate on hot-path changes: plaintext, json, latency at 50 %, startup
```

A change worse by more than 10 % is justified or reverted (principle VIII). The baseline is
`bench/scenarios/reference/<architecture>.json`, a result of the same machine with as many cores for the server
and for the load. This scenario takes at least three rounds. Rounds that vary more than 10 % cannot say that a build is
right, so they fail too and ask for an idle machine.
