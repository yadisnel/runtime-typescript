// The steps around the handlers of a folder (033 FR-007).
import type { Ctx } from "./context.ts";
import { requiredNames } from "./texts.ts";

type Next = () => Promise<Response>;
type Step<In extends object, Out extends object> = (ctx: Ctx<object, In, Out>, next: Next) =>
  | Promise<Response>
  | Response;

/** A step that reads the state `In` and adds `Out` to it. */
export interface Middleware<In extends object = object, Out extends object = object> {
  readonly step: Step<In, Out>;
  /** The keys that `Out` always has. */
  readonly adds: readonly string[];
}

/**
 * Makes a step that runs before and after the routes of a folder, with what it needs and what it adds.
 * @example
 * ```ts
 * import { middleware } from "rt:http";
 * export default middleware<object, { user: string }>(async (ctx, next) => {
 *   ctx.set("user", ctx.headers.get("x-user") ?? "nobody");
 *   return await next();
 * });
 * ```
 */
export function middleware<In extends object = object, Out extends object = object>(
  f: Step<In, Out>,
): Middleware<In, Out> {
  // A list of steps does not say what each one adds: the context that `f` takes is made here, where it is known.
  return { step: (ctx, next) => f(ctx.step$<In, Out>(), next), adds: requiredNames<Out>() };
}

async function around<S extends object, Out extends object>(
  ctx: Ctx<object, S>,
  { step, adds }: Middleware<S, Out>,
  inner: (ctx: Ctx<object, S & Out>) => Promise<Response>,
): Promise<Response> {
  let isCalled = false;
  const own = ctx.step$<S, Out>();
  return await step(own, async () => {
    if (isCalled) {
      throw new TypeError("The middleware has already called 'next'");
    }
    isCalled = true;
    const missing = adds.find((key) => !own.isSet$(key));
    if (missing !== undefined) {
      throw new TypeError(`The middleware has not set '${missing}' before it calls 'next'`);
    }
    return await inner(ctx.step$<S & Out, object>());
  });
}

/** Goes through `steps` from the one at `at` on, and then calls `inner`. */
async function each<S extends object>(
  ctx: Ctx<object, S>,
  steps: readonly Middleware[],
  at: number,
  inner: () => Promise<Response>,
): Promise<Response> {
  const step = steps.at(at);
  return step === undefined
    ? await inner()
    : await around(ctx, step, () => each(ctx, steps, at + 1, inner));
}

/** Goes through what the `middleware.ts` of a folder exports, one step or a list of them, and then calls `inner`. */
export async function through<S extends object, Out extends object>(
  ctx: Ctx<object, S>,
  steps: Middleware<S, Out> | readonly Middleware[],
  inner: (ctx: Ctx<object, S & Out>) => Promise<Response>,
): Promise<Response> {
  return "step" in steps
    ? await around<S, Out>(ctx, steps, inner)
    : await each(ctx, steps, 0, () => inner(ctx.step$<S & Out, object>()));
}
