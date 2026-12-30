# Contributing to rt

Bugs, questions and changes are welcome. For a vulnerability, follow the [security policy](SECURITY.md) and do not open
an issue.

## Report a bug

Open an [issue](https://github.com/yadisnel/runtime-typescript/issues) with the output of `rt info`, the smallest
program that shows the problem, what it does and what you expected. When a program behaves in another way than in
JavaScript, look first in [the list of divergences](docs/js-divergences.md).

Before you write a large change, open an issue to agree on what it does.

## Prepare your machine

You need git, a C compiler, [rustup](https://rustup.rs), [sccache](https://github.com/mozilla/sccache) and Docker.
`rust-toolchain.toml` has the version of Rust, and `.cargo/config.toml` sends every build through sccache.

```sh
cargo build -p rt-cli
```

The compiler and the crates without input and output build and test on macOS too. What runs a compiled program needs
Linux, and `scripts/test-linux.sh` runs any command in the image of `docker/dev.Dockerfile`:

```sh
cargo test -p rtc-types                                  # on your machine
scripts/test-linux.sh -- cargo test -p rt-engine         # in Linux
scripts/test-linux.sh --target linux-x64 -- cargo test -p rt-abi
```

To try a change as a user does, install it with `scripts/install-from-source.sh` and run `rt` in a project.

## Where things are

| Folder | What it has |
| --- | --- |
| `crates/rtc-*` | The compiler: syntax, types, analysis, the intermediate representation, both code generators and the linker |
| `crates/rt-engine`, `rt-runtime`, `rt-gc`, `rt-abi`, `rt-start` | The runtime that every executable carries |
| `crates/rt-std-*` | The parts of the standard library written in Rust |
| `std/` | The standard library in TypeScript, with a folder for each `rt:*` module |
| `crates/rt-cli`, `rt-lsp`, `rt-fmt`, `rt-lint`, `rt-pkg` | The `rt` command and its tools |
| `crates/rtc-tests` | The programs that the tests of the compiler compile and run |
| `contracts/` | Tables of names, codes and formats that the tests compare with the code |
| `e2e/` | Tests of whole programs: commands, examples, browsers and services |
| `registry/` | The registry of packages, an application of rt |
| `bench/`, `fuzz/` | Benchmarks and fuzzing targets |
| `third-party/` | Where the code of other projects comes from |

## Run the checks

```sh
cargo xtask ci --quick   # format, Clippy, dependencies and tests
cargo xtask ci           # those, coverage, fuzzing and the suites of the language
```

Run the second one in Linux, with `scripts/test-linux.sh -- cargo xtask ci`. It takes hours, so run the tests of the crates
that you change while you work.

A test of the compiler is a program of `crates/rtc-tests` with the output that it must have. These run the compiled
programs whose name has a word in it, on macOS and on Linux:

```sh
cargo test -p rtc-codegen-cranelift --test insts -- promise
```

## Rules of the code

- Write the test first. A fix comes with a test that fails without it.
- The lines, the functions and the branches of each crate are covered at 95 % or more.
- `cargo fmt` and Clippy pass without warnings. Fix the cause of a warning and do not silence it. A function has 50
  lines at most and a file about 800.
- There are no dependencies: `Cargo.lock` has only packages of the workspace, and `cargo xtask check-deps` checks it.
  Code of another project is copied with its license and its tests, and `third-party/` says where it comes from.
- `unsafe` is only allowed in the crates and files that `crates/xtask/src/check_deps.rs` lists.
- When a public name, an error code or a key of `rt.toml` changes, its table in `contracts/` changes too.
- An observable difference from JavaScript needs a row in `docs/js-divergences.md` and a program that shows it.
- Code, comments and messages are in English. A comment says what the code cannot say.

## Send a change

1. Make a branch from `main`.
2. Write commits as `fix: what was wrong` or `feat: what is new`, with the cause in the body when it is not evident.
3. Run `cargo xtask ci --quick`.
4. Open a pull request that says what changes, why, and which tests you ran.

Your contribution is published under the [MIT license](LICENSE). By taking part you accept the
[code of conduct](CODE_OF_CONDUCT.md).
