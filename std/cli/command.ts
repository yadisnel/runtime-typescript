// The commands of a program.

import { Err, Ok, type Result } from "rt:result";
import { validate } from "rt:validate";

import { CliError } from "./errors.ts";
import { helpOf, usage } from "./help.ts";
import { terminalWrite } from "./native.ts";
import { read } from "./parse.ts";
import { args as processArgs, exit } from "./process.ts";
import type {
  AnyCommand,
  ArgSpec,
  Command,
  Field,
  Invocation,
  NamedField,
  OptionSpec,
  Parsed,
} from "./spec.ts";
import { STDERR, STDOUT } from "./style.ts";

/** The exit code of arguments that are wrong. */
const USAGE_EXIT_CODE = 2;

/** What a command is: its name, its arguments, its options, its subcommands and what it runs. */
export interface CommandDefinition<A, O> {
  name: string;
  description: string;
  version?: string;
  args?: A;
  options?: O;
  subcommands?: readonly AnyCommand[];
  run?: (input: { args: Parsed<A>; options: Parsed<O> }) => void | Promise<void>;
}

/** The fields of a command that has none of a kind: a validator needs a name to ask for. */
interface None {
  readonly none?: { readonly type: "boolean" };
}

function named<S extends OptionSpec<S>>(fields: S | undefined): NamedField[] {
  return fields === undefined
    ? []
    : Object.entries<Field>(fields).map(([name, field]) => ({ name, field }));
}

/**
 * A command with its arguments, its options and what it does with them.
 * @example
 * ```ts
 * const greet = cli.command({
 *   name: "greet",
 *   description: "Says hello.",
 *   args: { who: { type: "string", required: true } },
 *   options: { loud: { type: "boolean", default: false } },
 *   run: ({ args, options }) => console.log(options.loud ? args.who.toUpperCase() : args.who),
 * });
 * console.log(greet.name); // greet
 * ```
 */
export function command<const A extends ArgSpec<A> = None, const O extends OptionSpec<O> = None>(
  definition: CommandDefinition<A, O>,
): Command<A, O> {
  const read = (json: string): Invocation<A, O> =>
    validate<{ args: Parsed<A>; options: Parsed<O> }>(JSON.parse(json));
  const { name, description, version, run } = definition;
  return {
    name,
    description,
    version,
    args: named(definition.args),
    options: named(definition.options),
    subcommands: definition.subcommands ?? [],
    runs: run !== undefined,
    read,
    start: async (json) => {
      await run?.(read(json));
    },
  };
}

/**
 * Reads the arguments of a command without running it. Those of a subcommand are read with the subcommand.
 * @example
 * ```ts
 * const greet = cli.command({
 *   name: "greet",
 *   description: "Says hello.",
 *   args: { who: { type: "string", required: true } },
 *   run: ({ args }) => console.log(args.who),
 * });
 * const read = cli.parse(greet, ["Ada"]);
 * console.log(read.isOk()); // true
 * ```
 */
export function parse<A, O>(cmd: Command<A, O>, argv: readonly string[]): Result<
  Invocation<A, O>,
  CliError
> {
  const asked = read(cmd, argv);
  if (asked.path.length > 1) {
    return new Err(
      new CliError([`${asked.path.map((one) => one.name).join(" ")} is another command`]),
    );
  }
  if (asked.wants !== "run") {
    return new Err(new CliError([`the arguments ask for the ${asked.wants}`]));
  }
  return asked.problems.length > 0
    ? new Err(new CliError(asked.problems))
    : new Ok(cmd.read(asked.json));
}

/**
 * The help of a command, or of the one that `path` names inside of it.
 * @example
 * ```ts
 * const greet = cli.command({ name: "greet", description: "Says hello.", run: () => {} });
 * console.log(cli.help(greet).includes("Says hello.")); // true
 * ```
 */
export function help(cmd: AnyCommand, path: readonly string[] = []): string {
  const commands = [cmd];
  for (const name of path) {
    const sub = commands.at(-1)?.subcommands.find((one) => one.name === name);
    if (sub === undefined) {
      throw new CliError([`${commands.map((one) => one.name).join(" ")} has no command ${name}`]);
    }
    commands.push(sub);
  }
  return helpOf(commands);
}

/** The causes of an error that are told: an error may be its own cause. */
const MAX_CAUSES = 8;

/** What an error that ends a command says, with its causes. */
function textOf(error: unknown): string {
  const parts: string[] = [];
  let next = error;
  while (next instanceof Error && parts.length < MAX_CAUSES) {
    parts.push(next.stack ?? next.message);
    next = next.cause;
  }
  if (!(next instanceof Error) && (next !== undefined || parts.length === 0)) {
    parts.push(String(next));
  }
  return parts.join("\ncaused by: ");
}

/**
 * Runs the command that the arguments ask for, and ends the process: 0, 1 after an error, 2 for wrong arguments.
 * @example
 * ```ts
 * const greet = cli.command({ name: "greet", description: "Says hello.", run: () => console.log("hello") });
 * async function main(): Promise<void> {
 *   await cli.run(greet);
 * }
 * ```
 */
export async function run(cmd: AnyCommand, argv: readonly string[] = processArgs()): Promise<
  never
> {
  const asked = read(cmd, argv);
  if (asked.wants === "help") {
    terminalWrite(STDOUT, helpOf(asked.path));
    return exit(0);
  }
  if (asked.wants === "version") {
    terminalWrite(STDOUT, `${cmd.name} ${cmd.version ?? ""}\n`);
    return exit(0);
  }
  if (asked.problems.length > 0) {
    const problems = asked.problems.map((problem) => `error: ${problem}\n`).join("");
    terminalWrite(STDERR, `${problems}\n${usage(asked.path)}\nWith --help it shows its help.\n`);
    return exit(USAGE_EXIT_CODE);
  }
  try {
    await asked.path.at(-1)?.start(asked.json);
  } catch (error) {
    terminalWrite(STDERR, `error: ${textOf(error)}\n`);
    return exit(1);
  }
  return exit(0);
}
