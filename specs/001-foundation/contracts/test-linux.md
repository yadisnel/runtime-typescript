# Contract: `scripts/test-linux.sh`

```text
scripts/test-linux.sh [--target linux-x64|linux-arm64] [--no-io-uring] -- <command> [args...]
```

- Builds `docker/dev.Dockerfile` once per content hash and platform and tags it `rt-dev:<hash>-<arch>`.
- Mounts the repository at `/work`, a Docker volume `rt-target-<target>-<checkout>` at `/work/target` (build output on
  a Linux file system, apart from the host's macOS builds; `<checkout>` is the CRC of the checkout's path, so each
  worktree has its own build directory), the `sccache` directory at `/sccache`, and runs `<command>` in `/work`.
- `--no-io-uring` uses Docker's default seccomp profile, so the runtime's epoll fallback is exercised.
- Exit status: the inner command's, or 2 when Docker is missing or the image fails to build.
