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

`cargo xtask bench-reference` runs the scenario `reference` against the baseline of the machine, and fails when a number is
more than 10 % worse. `bench/run.sh reference --slowed 15` shows that it finds a server that is 15 % slower.

## Results

<!-- results: written by `bench/run.sh --table`, from bench/results -->
<!-- end of the results -->
