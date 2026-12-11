# Contract: diagnostic families

| Family | Owner specification | Examples |
| --- | --- | --- |
| `syntax::` | 006 | `syntax::unexpected-token` |
| `module::`, `route::` | 006, 059 | `module::not-declared`, `route::duplicate`, `module::boundary` |
| `type::` | 007 | `type::not-assignable` |
| `strict::` | 003 | `strict::dynamic-key` |
| `num::` | 004 | `num::literal-range` |
| `comptime::` | 015 | `comptime::denied-read` |
| `build::` | 013, 052 | `build::target-missing` |
| `project::` | 003, 040 | `project::tsconfig-drift` |
| `dep::` | 059 | `dep::conflict` |
| `ffi::` | 060 | `ffi::unsupported-type` |
| `ui::` | 042, 043 | `ui::island-props` |
| `fn::` | 044 | `fn::not-serializable` |
| `asset::` | 045 | `asset::missing` |
| `sql::` | 036 | `sql::concatenation` |
| `i18n::` | 049 | `i18n::missing-key` |
| `lint::` | 063 | `lint::unused-variable` |
| `cache::` | 066 | `cache::request-data` |
| `job::` | 044 | `job::bad-cron` |
| `content::` | 069 | `content::frontmatter` |
| `time::` | 028 | `time::bad-duration` |
| `text::` | 025 | `text::format-args` |
| `core::` | 030 | `core::not-sendable` |

### `habit::`

```ts
error[habit::react-use-state]: React hooks do not exist in rt; use a signal
  = help: const [count, setCount] = signal(0);
```

The family of habit diagnostics.

### `rt explain --from`

```ts
rt explain --from <api>
```

Prints the rt equivalent of an API of another framework.
