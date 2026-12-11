# Contract: experimental modules

How experimental modules are enabled, listed, stabilized and removed.

### `rtx:*`

```ts
import { x } from "rtx:<module>";
```

Experimental modules shipped with the toolchain; importing one needs `[features] rtx = true` in `rt.toml` (`module::rtx-disabled` otherwise, 006) and prints one build warning per module.

### `rtx/README`

```ts
std/rtx/<module>/README.md
```

Each experimental module states its purpose, its owner specification, its entry date and the stabilization criteria it must meet.

### `rt rtx list`

```ts
rt rtx list
```

Lists the experimental modules of the toolchain with their entry date and status (`experimental`, `stabilizing`, `removed in <version>`).

### `stabilization`

```ts
rtx:<m> → rt:<m>
```

A module moves to `rt:*` when its API has not changed for one minor release, every symbol has a contract in a specification, its tests and coverage meet the constitution, and it is used by at least one example; the old `rtx:` path keeps working for one major version with a deprecation warning.

### `removal`

```ts
rtx:<m> removed
```

A module that does not meet the criteria within two minor releases is removed; its removal is announced in the release notes one minor release before.
