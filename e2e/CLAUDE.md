# CLAUDE.md — e2e/

The root `CLAUDE.md` applies here in full. This folder holds the system tests of rt (065): each CLI command, each
example application and each life-cycle step (build, start, serve, shutdown, handover), driven from outside the
process, on `linux-x64` and `linux-arm64`.

- Tests start the real `rt` and the real executables it builds, in Docker on the owner's Mac.
- A test checks what a user observes (exit codes, output, HTTP responses, files), never internals.
- Each test names the requirement it covers (`// covers 040/FR-012`).
