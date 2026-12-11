# Contract: security settings

The settings and the command.

### `security defaults`

```ts
rt.toml [security]: headers, csp, hsts, frame, cors, csrf, cookies
```

The default protections and how each is configured; turning one off is explicit and reported by `rt audit` (059) and at startup in the log.

### `rt check --security`

```ts
rt check --security
```

Lists the security-relevant settings and the code patterns flagged by the `lint::security-*` rules of 063.

### `[security] native`

```ts
[security] native = "allow" | "deny" | "allow-list"; native_allow = ["miniaturas"]
```

Policy on native dependencies.

### `regex.max_steps`

```ts
[limits] regex_max_steps = 1000000
```

Step limit of backtracking regular expressions.

### `SECURITY.md`

```ts
SECURITY.md at the repository root
```

Reporting channel, timelines, supported versions, advisory publication.

### `threat model`

```ts
docs/security/threat-model.md
```

Assets, boundaries and STRIDE threats per component, each mapped to its requirements.
