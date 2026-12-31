# Contract: `rt:cli`

Exports of `rt:cli` as `cli`, `prompt`, `progress`, `style` and functions.

### `cli.command`

```ts
function command<const A extends ArgSpec<A> = None, const O extends OptionSpec<O> = None>(definition: { name: string; description: string; version?: string; args?: A; options?: O; subcommands?: readonly AnyCommand[]; run?: (input: { args: Parsed<A>; options: Parsed<O> }) => void | Promise<void> }): Command<A, O>;
```

Arguments and options are typed by their spec: `{ port: { type: "i32", default: 3000, env: "PORT", short: "p", description: "…" } }`. The
types are `"string"`, `"i32"`, `"i64"`, `"f64"`, `"boolean"`, `"string[]"` and an array of the texts allowed. Each field may have
`default`, `required`, `description`, and an option also `short`, a letter, and `env`, the variable that gives it when it
is left out. The value of a field that may be left out and has no default is `undefined`; a `boolean` is then `false` and a
`string[]` is empty. An `i64` has at most 53 bits, as every number that comes from a text.

Arguments fill the fields of `args` in order, and a `string[]` takes the rest. An option is written `--port 80`, `--port=80`,
`-p 80` or `-p80`; a `boolean` one is `--force`, `--force=false`, `--no-force` or `-f`, and `-fq` is `-f -q`. The last value of
an option counts, and a `string[]` keeps all of them. After `--` nothing is an option. A negative number is a value.

### `cli.run`

```ts
function run(cmd: AnyCommand, argv?: readonly string[]): Promise<never>;
```

Runs the command that `argv` asks for, the process arguments by default, and ends the process with 0, or with 1 and the
error in the standard error, with its causes, when it throws. The first arguments name a subcommand, with its own arguments and options.
`--help` and `-h` print the help and `--version` the version of `cmd`, if it has one. Wrong arguments are printed, all of
them, with the usage in the standard error, and the exit code is 2.

### `cli.parse`

```ts
function parse<A, O>(cmd: Command<A, O>, argv: readonly string[]): Result<{ args: Parsed<A>; options: Parsed<O> }, CliError>;
```

Parsing without side effects, for tests. A `CliError` has the code `ERR_CLI_USAGE` and `problems`, one sentence for each
thing that is wrong. The arguments of a subcommand are parsed with the subcommand: when `argv` names one, or asks for the
help or the version, the result is an error.

### `cli.help`

```ts
function help(cmd: AnyCommand, path?: readonly string[]): string;
```

The help of a command, or of the subcommand that `path` names, in lines as wide as the terminal: 80 columns without one, and
100 at most. A name in `path` that is no subcommand throws a `CliError`.

### `cli.completions`

```ts
function completions(cmd: AnyCommand, shell: "bash" | "zsh" | "fish"): string;
```

The script that completes the subcommands and the options of `cmd` in a shell.

### `prompt.text`

```ts
function text(message: string, options?: { default?: string; validate?: (s: string) => string | null }): Promise<string>;
```

Asks for a line. An empty answer is the default; `validate` gives what is wrong with an answer, which is then asked again.
Every prompt is written to the standard error and needs the standard input to be a terminal; without one, or at the end
of the input, it throws an error with the code `ERR_NOT_INTERACTIVE`.

### `prompt.password`

```ts
function password(message: string): Promise<string>;
```

The same, and the terminal does not show what is written.

### `prompt.confirm`

```ts
function confirm(message: string, options?: { default?: boolean }): Promise<boolean>;
```

Takes `y`, `yes`, `n` and `no`, in any case, and asks again after another answer.

### `prompt.select`

```ts
function select<T extends string>(message: string, choices: readonly T[], options?: { default?: T }): Promise<T>;
```

Shows the choices with a number each, and takes the number or the text of one. Without choices it throws a `RangeError`.

### `progress.bar`

```ts
function bar(options: { total: i64; label?: string }): ProgressBar;
```

A bar in the standard error, drawn at most 20 times a second. Where that is no terminal it writes a plain line for each
tenth of the total.

### `ProgressBar.prototype.update`

```ts
update(done: i64, label?: string): void;
```

Says how much is done, from 0 to the total, and changes the label when it is given. After `finish` it does nothing.

### `ProgressBar.prototype.finish`

```ts
finish(message?: string): void;
```

Leaves the bar as it is, or `message` in its place, and ends the line.

### `progress.spinner`

```ts
function spinner(label: string): Spinner;
```

A sign that turns before the label until `stop`. Where the standard error is no terminal it writes the label once.

### `Spinner.prototype.stop`

```ts
stop(message?: string): void;
```

Deletes the spinner and writes `message` in its place, if there is one.

### `style`

```ts
const style: { bold(s: string): string; dim(s: string): string; italic(s: string): string; underline(s: string): string; red(s: string): string; green(s: string): string; yellow(s: string): string; blue(s: string): string; magenta(s: string): string; cyan(s: string): string; gray(s: string): string };
```

ANSI styles; plain text when `NO_COLOR` is set or output is not a terminal.

### `supportsColor`

```ts
function supportsColor(stream?: "stdout" | "stderr"): boolean;
```

Whether the stream, the standard output by default, is a terminal, `NO_COLOR` is empty or not set and `TERM` is not `dumb`.

### `args`

```ts
function args(): string[];
```

The process arguments after the program name.

### `exit`

```ts
function exit(code?: i32): never;
```

Ends the process now with the code, once what the program has written is out. The requests that go on are cut and the functions
of `onStop` do not run: a server ends in order with `SIGTERM`.
