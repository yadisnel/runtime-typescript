import {
  currentLocale,
  type IssueCode,
  messageOf,
  type ValidationParams,
} from "./validation_messages.ts";

/** A problem of a value. */
export interface ValidationIssue {
  /** Where it is, as a JSON pointer: the empty string for the whole value. */
  readonly path: string;
  readonly code: IssueCode;
  readonly message: string;
  readonly params: ValidationParams;
}

/** The line of an issue in the message of its error. */
function lineOf(issue: ValidationIssue): string {
  return issue.path === "" ? issue.message : `${issue.path}: ${issue.message}`;
}

/**
 * The error of a value that is not of the type asked for.
 * @example
 * ```ts
 * try {
 *   validate<{ age: number }>({ age: "x" });
 * } catch (error) {
 *   console.log(error instanceof ValidationError && error.issues[0]?.path); // /age
 * }
 * ```
 */
export class ValidationError extends Error {
  override readonly code = "ERR_VALIDATION";
  readonly issues: readonly ValidationIssue[];

  constructor(issues: readonly ValidationIssue[]) {
    super(issues.map(lineOf).join("\n"));
    this.name = "ValidationError";
    this.issues = issues;
  }
}

/** How many texts the validator gives for each issue. */
const PARTS = 5;

/** The error with the issues that the validator noted in `parts`. */
export function errorOf(parts: readonly string[]): ValidationError {
  const locale = currentLocale();
  const issues: ValidationIssue[] = [];
  for (let at = 0; at < parts.length; at += PARTS) {
    const [path = "", name = "", expected = "", received = "", given = ""] = parts.slice(
      at,
      at + PARTS,
    );
    const code = codeOf(name);
    const params = { expected, received };
    issues.push({
      path,
      code,
      message: given === "" ? messageOf(code, params, locale) : given,
      params,
    });
  }
  return new ValidationError(issues);
}

const CODES: readonly IssueCode[] = [
  "required",
  "type",
  "enum",
  "integer",
  "min",
  "max",
  "minLength",
  "maxLength",
  "pattern",
  "format",
  "unknownField",
  "depth",
];

/** The code with that name: the validators write no other name than those of the list and `custom`. */
function codeOf(name: string): IssueCode {
  return CODES.find((code) => code === name) ?? "custom";
}
