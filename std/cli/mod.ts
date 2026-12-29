// `rt:cli` (039): commands with typed arguments, questions to a person, progress and styles.

export * as cli from "./commands.ts";
export type { CommandDefinition } from "./command.ts";
export { CliError } from "./errors.ts";
export { args, exit } from "./process.ts";
export * as progress from "./progress.ts";
export type { ProgressBar, Spinner } from "./progress.ts";
export * as prompt from "./prompt.ts";
export type { TextOptions } from "./prompt.ts";
export type {
  AnyCommand,
  ArgSpec,
  Command,
  Field,
  FieldType,
  Invocation,
  OptionSpec,
  Parsed,
} from "./spec.ts";
export { style, supportsColor } from "./style.ts";
