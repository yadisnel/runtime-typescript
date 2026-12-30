// The errors of `rt:cli` (039 FR-005, FR-006).

/**
 * What a person wrote wrong in the arguments of a command.
 * @example
 * ```ts
 * function problemsOf(error: unknown): readonly string[] {
 *   return error instanceof CliError ? error.problems : [];
 * }
 * ```
 */
export class CliError extends Error {
  override readonly code = "ERR_CLI_USAGE";
  /** One sentence for each problem. */
  readonly problems: readonly string[];

  constructor(problems: readonly string[]) {
    super(problems.join("\n"));
    this.name = "CliError";
    this.problems = problems;
  }
}

/** The error of a prompt that nobody can answer. */
export function notInteractive(message: string): Error {
  const error = new Error(`"${message}" needs an answer and the standard input is not a terminal`);
  error.code = "ERR_NOT_INTERACTIVE";
  return error;
}
