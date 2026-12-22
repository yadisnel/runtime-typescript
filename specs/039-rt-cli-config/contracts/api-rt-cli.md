# Contract: `rt:cli`

Exports of `rt:cli` as `cli`, `prompt`, `progress`, `style` and functions.

### `cli.command`

```ts
function command<A extends ArgSpec<A>, O extends OptionSpec<O>>(def: { name: string; description: string; version?: string; args?: A; options?: O; subcommands?: Command[]; run?: (input: { args: Parsed<A>; options: Parsed<O> }) => void | Promise<void> }): Command;
```

Arguments and options are typed by their spec: `{ port: { type: "i32", default: 3000, env: "PORT", short: "p", description: "…" } }`; types `string`, `i32`, `i64`, `f64`, `boolean`, `string[]`, enums of literals and `Duration`.

### `cli.run`

```ts
function run(cmd: Command, argv?: string[]): Promise<never>;
```

Parses `argv` (the process arguments by default), prints help for `--help` and `-h`, version for `--version`, errors with usage and exit code 2, and exits with the code of `run` (0 or 1 on an error).

### `cli.parse`

```ts
function parse<A, O>(cmd: Command, argv: string[]): Result<{ args: Parsed<A>; options: Parsed<O>; path: string[] }, CliError>;
```

Parsing without side effects, for tests.

### `cli.help`

```ts
function help(cmd: Command, path?: string[]): string;
```

Generated help with wrapping to the terminal width.

### `cli.completions`

```ts
function completions(cmd: Command, shell: "bash" | "zsh" | "fish"): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `prompt.text`

```ts
function text(message: string, options?: { default?: string; validate?: (s: string) => string | null }): Promise<string>;
```

Interactive only when standard input is a terminal; otherwise `ERR_NOT_INTERACTIVE`.

### `prompt.password`

```ts
function password(message: string): Promise<string>;
```

Echo off.

### `prompt.confirm`

```ts
function confirm(message: string, options?: { default?: boolean }): Promise<boolean>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `prompt.select`

```ts
function select<T extends string>(message: string, choices: readonly T[], options?: { default?: T }): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `progress.bar`

```ts
function bar(options: { total: i64; label?: string }): ProgressBar;
```

Redraws at most 20 times a second; plain lines when output is not a terminal.

### `ProgressBar.prototype.update`

```ts
update(done: i64, label?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ProgressBar.prototype.finish`

```ts
finish(message?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `progress.spinner`

```ts
function spinner(label: string): Spinner;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Spinner.prototype.stop`

```ts
stop(message?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `style`

```ts
const style: { bold(s: string): string; dim(s: string): string; italic(s: string): string; underline(s: string): string; red(s: string): string; green(s: string): string; yellow(s: string): string; blue(s: string): string; magenta(s: string): string; cyan(s: string): string; gray(s: string): string };
```

ANSI styles; plain text when `NO_COLOR` is set or output is not a terminal.

### `supportsColor`

```ts
function supportsColor(stream?: "stdout" | "stderr"): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `args`

```ts
function args(): string[];
```

The process arguments after the program name.

### `exit`

```ts
function exit(code?: i32): never;
```

Runs the shutdown hooks (054) then exits.
