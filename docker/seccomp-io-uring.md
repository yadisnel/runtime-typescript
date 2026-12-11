# Seccomp profile of the test image

`seccomp-io-uring.json` is Docker's default seccomp profile from `moby/profiles` at commit `9ee3204f0d0cfa19ca2c6a7b0fcf5a2b353954ae`
(`seccomp/default.json`, Apache-2.0), with one rule added at the top that allows `io_uring_setup`,
`io_uring_enter` and `io_uring_register`, so the engine's io_uring backend runs in the tests (001 FR-013).
