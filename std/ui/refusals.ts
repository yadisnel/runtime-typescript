// The errors that a page of their own is rendered for (067 FR-007).
import { HttpError } from "../web/http_error.ts";

const UNAUTHORIZED: i32 = 401;
const FORBIDDEN: i32 = 403;
const NOT_FOUND: i32 = 404;

/**
 * Ends what is running with the page `_not-found.tsx`.
 * @example
 * ```ts
 * function found(name: string | undefined): string {
 *   return name ?? notFound();
 * }
 * ```
 */
export function notFound(): never {
  throw new HttpError(NOT_FOUND, "Not Found");
}

/**
 * Ends what is running with the page `_forbidden.tsx`.
 * @example
 * ```ts
 * function onlyAdmins(role: string): void {
 *   if (role !== "admin") forbidden();
 * }
 * ```
 */
export function forbidden(): never {
  throw new HttpError(FORBIDDEN, "Forbidden");
}

/**
 * Ends what is running with the page `_unauthorized.tsx`.
 * @example
 * ```ts
 * function signedIn(user: string | null): string {
 *   return user ?? unauthorized();
 * }
 * ```
 */
export function unauthorized(): never {
  throw new HttpError(UNAUTHORIZED, "Unauthorized");
}
