// The error of `rt:sql` (036).

interface SqlErrorDetails {
  sqlState?: string | undefined;
  constraint?: string | undefined;
  detail?: string | undefined;
  position?: i32 | undefined;
}

/**
 * What a database, its connection or a query did not do. No message has a value of a query.
 * @example
 * ```ts
 * function isTaken(error: unknown): boolean {
 *   return error instanceof SqlError && error.constraint === "users_email_key";
 * }
 * ```
 */
export class SqlError extends Error {
  override code: string;
  /** The code of the database: `23505` for a value that is there already. */
  readonly sqlState: string | undefined;
  readonly constraint: string | undefined;
  readonly detail: string | undefined;
  /** Where in the text of the query, from 1. */
  readonly position: i32 | undefined;

  constructor(message: string, code: string, details: SqlErrorDetails = {}) {
    super(message);
    this.name = "SqlError";
    this.code = code;
    this.sqlState = details.sqlState;
    this.constraint = details.constraint;
    this.detail = details.detail;
    this.position = details.position;
  }
}
