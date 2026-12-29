# techempower

This project answers the addresses of the
[TechEmpower benchmarks](https://github.com/TechEmpower/FrameworkBenchmarks/wiki/Project-Information-Framework-Tests-Overview).
`bench/` measures it next to the same application on Node, Bun and axum.

| Address | Answer |
| --- | --- |
| `/plaintext` | `Hello, World!` |
| `/json` | the same in JSON |
| `/db` | a row of the table `world`, taken at random |
| `/queries?queries=20` | as many rows as it is asked for, from 1 to 500, each with a query of its own |
| `/fortunes` | a page with the rows of the table `fortune` and one more, sorted |
| `/updates?queries=20` | the rows of `/queries`, each with another number, which it writes |

The database is a PostgreSQL with the tables of `schema.sql`, and its address goes in `DATABASE_URL`:

```sh
psql "$DATABASE_URL" -f schema.sql
rt build && dist/techempower
```
