# Benchmarks

Each [scenario](../contracts/api-bench.md) runs the same application with rt, Node, Bun and
Rust with axum, on the same machine. The one of rt is [`examples/techempower`](../examples/techempower), and the others are
in `apps/`.

```sh
scripts/test-linux.sh -- cargo test --release -p rt-e2e --test m0_hello
scripts/test-linux.sh -- bench/run.sh json
scripts/test-linux.sh -- bench/run.sh --table
```

`db` needs a PostgreSQL 17 with the tables of `examples/techempower/schema.sql` and its address in `DATABASE_URL`. A result
of a machine that was doing something else is of no use: the spread next to each mean, half of the distance between the best
round and the worst, says how much the rounds vary.

`bench/run.sh <scenario> --smoke` starts every program of a scenario and gives each load one second. It measures
nothing, and says whether the scenario works on this machine.

`cargo xtask bench-reference` runs the scenario `reference` against the baseline of the machine, and fails when a number is
more than 10 % worse. `bench/run.sh reference --keep` makes that baseline, of a build that is known to be right.
`bench/run.sh reference --prove` tests the gate itself: it takes a baseline of its own, runs the same build three times,
which have to pass, and then stops the server 15 % of the time, which it has to find.

## Results

<!-- results: written by `bench/run.sh --table`, from bench/results -->
<!-- end of the results -->
