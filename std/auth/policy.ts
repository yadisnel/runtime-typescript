// `policy` (047 FR-010): what each user may do with a resource, in one place.

import { forbidden, unauthorized } from "../ui/refusals.ts";

type Rule<U, R> = (user: U, resource: R) => boolean | Promise<boolean>;

/** The rule of each action. */
export class Policy<U, R, A extends string> {
  readonly #rules: Record<A, Rule<U, R>>;

  constructor(rules: Record<A, Rule<U, R>>) {
    this.#rules = rules;
  }

  async allows$(user: U, action: A, resource: R): Promise<boolean> {
    return await this.#rules[action](user, resource);
  }
}

export function policy<U, R, A extends string>(rules: Record<A, Rule<U, R>>): Policy<U, R, A> {
  return new Policy(rules);
}

/** Whether `user` may do `action` with `resource`. Nobody may without having signed in. */
export async function can<U, R, A extends string>(
  p: Policy<U, R, A>,
  user: U | null,
  action: A,
  resource: R,
): Promise<boolean> {
  return user !== null && await p.allows$(user, action, resource);
}

/** Throws a 401 without a user, and a 403 for one who may not do `action` with `resource`. */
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
