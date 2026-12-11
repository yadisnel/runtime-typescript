# Specification 039: `rt:cli` and `rt:config`

**Branch**: `039-rt-cli-config` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document sections 7.2 and 7.3 (configuration validated against a declared type) and the `rt:cli`, `rt:config` row of 12.1.

## Summary

`rt:cli` builds command-line programs with typed arguments and options, generated help and completions, interactive
prompts, progress bars and colours; `rt run` scripts and tools written in rt use it. `rt:config` declares the
configuration of an application as a type in `src/config.ts`, loads it at startup from defaults, `rt.config.toml` and
environment variables, validates it against the type and stops with every problem listed when something required is
missing (section 7.3, step 1). Secrets are masked; `SIGHUP` reloads.

## User stories

### Story 1: configuration that fails early (P1)

As someone who deploys, I want the executable to refuse to start with a clear list of missing or invalid settings.

Independent test: start the `rest-api` executable without `DATABASE_URL` and with `PORT=abc`.

Acceptance scenarios:

1. Given those variables, when the executable starts, then it prints `DATABASE_URL: required, set it in the environment or rt.config.toml` and `PORT: expected i32, got "abc"`, and exits with code 78 before opening sockets.

### Story 2: typed command-line tools (P1)

As a developer of a migration script, I want typed options and generated help.

Independent test: a script with three options and a subcommand; `--help` output and parsing errors match their expected text.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the two contracts exists with its behaviour.
- **FR-002**: Configuration loads before the cores start (054), merges defaults, file and environment in that order, validates with 048 and exits with code 78 (`EX_CONFIG`) listing every problem.
- **FR-003**: Secret fields are masked in logs, error messages and `/_rt/config` (an endpoint off by default).
- **FR-004**: `SIGHUP` reloads and swaps the configuration on every core atomically between requests; an invalid reload keeps the old one.
- **FR-005**: `cli.command` specs type the parsed values at compile time; parsing errors print usage and exit with code 2.
- **FR-006**: Prompts, progress bars and styles degrade to plain non-interactive output when the stream is not a terminal or `NO_COLOR` is set.

### Success criteria

- **SC-001**: Every symbol has tests.
- **SC-002**: Startup with configuration loading under 1 ms of the 50 ms budget of chapter 14.
- **SC-003**: Help output and error messages pass the prose check.

## Edge cases

- An environment variable present but empty: treated as set to the empty string; a required numeric field fails validation.
- Unknown keys in `rt.config.toml`: warning listing them.
