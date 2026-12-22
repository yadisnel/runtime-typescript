# Contract: experimental modules

How experimental modules are enabled, listed, stabilized and removed.

### `rtx:*`

```ts
import { x } from "rtx:<module>";
```

Experimental modules shipped with the toolchain; importing one needs `[features] rtx = true` in `rt.toml` (`module::rtx-disabled` otherwise, 006) and prints one build warning per module (`module::rtx-experimental`).

### `rtx/README`

```ts
std/rtx/<module>/README.md
```

Each experimental module states its purpose, its owner specification, its entry date and the stabilization criteria it must meet. The page starts with these fields, and `cargo xtask check-rtx` checks them:

```toml
+++
summary = "One sentence that says what the module is for."
specification = "040"
entered = "2027-01-31"
since = "1.1"
status = "experimental"
+++
```

`since` is the release it entered in. `status` is `experimental`, `stabilizing`, `stable in <release>` or `removed in <release>`. A section `## Stabilization criteria` lists what the module must meet.

### `rt rtx list`

```ts
rt rtx list
```

Lists the experimental modules of the toolchain with their entry date and status (`experimental`, `stabilizing`, `stable in <version>`, `removed in <version>`).

### `stabilization`

```ts
rtx:<m> → rt:<m>
```

A module moves to `rt:*` when its API has not changed for one minor release, every symbol has a contract in a specification, its tests and coverage meet the constitution, and it is used by at least one example; the old `rtx:` path keeps working for one major version with a deprecation warning (`module::rtx-stable`), whose rewrite is the new name. The decision that makes it stable is titled "Stabilization of `rtx:<m>`" in `docs/decisions.md`, with the module, the version and the evidence of each criterion.

### `removal`

```ts
rtx:<m> removed
```

A module that does not meet the criteria within two minor releases is removed; its removal is announced in the release notes one minor release before. The notes of a release are `docs/releases/<major>.<minor>.md`: the section "Experimental modules that leave" lists the ones that the next release removes, and "Experimental modules removed" those that are gone.
