// `policy`: what each user may do with a resource, in one place.

import { forbidden, unauthorized } from "../ui/refusals.ts";

type Rule<U, R> = (user: U, resource: R) => boolean | Promise<boolean>;

/**
 * The rule of each action, which `policy` makes.
 *
 * @example
 * ```ts
 * const notes: Policy<string, string, "read"> = policy({
 *   read: (user: string, owner: string) => user === owner,
 * });
 * console.log(await can(notes, "ada", "read", "ada")); // true
 * ```
 */
export class Policy<U, R, A extends string> {
  readonly #rules: Record<A, Rule<U, R>>;

  constructor(rules: Record<A, Rule<U, R>>) {
    this.#rules = rules;
  }

  async allows$(user: U, action: A, resource: R): Promise<boolean> {
    return await this.#rules[action](user, resource);
  }
}

/**
 * Makes the policy of a kind of resource from the rule of each action.
 *
 * @example
 * ```ts
 * const posts = policy({
 *   read: (_user: string, _author: string) => true,
 *   edit: (user: string, author: string) => user === author,
 * });
 * console.log(await can(posts, "ada", "edit", "eva")); // false
 * ```
 */
export function policy<U, R, A extends string>(rules: Record<A, Rule<U, R>>): Policy<U, R, A> {
  return new Policy(rules);
}

/**
 * Whether `user` may do `action` with `resource`. Nobody may without having signed in.
 *
 * @example
 * ```ts
 * const posts = policy({
 *   read: (_user: string, _author: string) => true,
 *   edit: (user: string, author: string) => user === author,
 * });
 * console.log(await can(posts, null, "read", "eva")); // false
 * ```
 */
export async function can<U, R, A extends string>(
  p: Policy<U, R, A>,
  user: U | null,
  action: A,
  resource: R,
): Promise<boolean> {
  return user !== null && await p.allows$(user, action, resource);
}

/**
 * Throws a 401 without a user, and a 403 for one who may not do `action` with `resource`.
 *
 * @example
 * ```ts
 * const posts = policy({
 *   read: (_user: string, _author: string) => true,
 *   edit: (user: string, author: string) => user === author,
 * });
 * await authorize(posts, "ada", "edit", "ada");
 * ```
 */
export async function authorize<U, R, A extends string>(
  p: Policy<U, R, A>,
  user: U | null,
  action: A,
  resource: R,
): Promise<void> {
  if (user === null) {
    unauthorized();
  }
  if (!await p.allows$(user, action, resource)) {
    forbidden();
  }
}
