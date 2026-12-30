# Contracts

Each file describes something that a user or another part of rt depends on: the exports of a module, the keys of
`rt.toml`, the codes of the errors, the functions that compiled code calls. Many tests read these files and compare them
with the code, so a name that changes in one place and not in the other fails.

- `api-rt-*.md`: the modules `rt:*`. [The documentation](../docs/README.md) links them by what they are for.
- `api-rt-abi*.md`, `ir-text-format.md`, `link-command.md`: the inside of the compiler and the runtime.
- `language/`: the members of the library of ECMAScript that rt has.
- `strict-rules.md`, `syntax-codes.md`, `type-codes.md`, `runtime-error-codes.md`: the diagnostics and the errors.
