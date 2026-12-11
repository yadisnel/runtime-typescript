# Contract: development with AI agents

Commands, skills, corpus and runner.

### `rt migrate`

```ts
rt migrate <from-dir> --from next|express|remix [--out <dir>] [--report migrate-report.md]
```

Converts a Next.js (App Router or Pages Router), Express or Remix project into an rt project: routes and layouts to `src/routes/`, API handlers to route handlers, server actions to `action`, `getServerSideProps` and loaders to `loader`, React client components to islands with signals, `process.env` to `rt:config`, Prisma and Drizzle queries to `sql` templates, zod schemas to types with refinements. Writes what it can, leaves each part it cannot convert with a `habit::` diagnostic, and writes a report with the counts and the remaining work.

### `agent skills`

```ts
skills/rt-add-route, rt-add-server-function, rt-add-migration, rt-add-module, rt-add-island, rt-fix-diagnostics
```

Agent skills (the `SKILL.md` format that Claude Code and other agents read) installed in `.claude/skills/` and `.agents/skills/` by `rt new` and refreshed by `rt agents update`; each skill lists the files to create, the conventions, and the checks to run with `rt mcp` or the CLI.

### `evaluation corpus`

```ts
evals/tasks/<id>/{task.md, start/, checks.toml}
```

Tasks a coding agent receives on a starting project (add login with passkeys, add a paginated CRUD with validation, add a scheduled job, migrate a page from Next.js, fix a failing test), each with automatic checks: builds, tests, security corpus, boundaries, prose of user-facing text.

### `cargo xtask agent-eval`

```ts
cargo xtask agent-eval --agent <command> [--tasks <filter>] [--runs 3]
```

Runs an agent command on every task in a fresh copy, three runs each, and reports per task: success, number of `rt check` iterations, wall time, tokens when the agent reports them, and the diagnostics that appeared most; results in `evals/results/<date>.json`.

### `diagnostic improvement loop`

```ts
evals/results → catalogue changes
```

The most frequent diagnostics in failed or slow runs become rewrites, habit diagnostics, equivalence rows or documentation examples, each change measured with a new evaluation run.
