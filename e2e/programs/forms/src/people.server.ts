// What the forms of the pages call.
import { action, type Ctx, FnError, formAction, query, redirect } from "rt:http";
import type { Email, MinLength } from "rt:validate";

import { type Sample, shown } from "./sample.ts";

interface SignUp {
  name: string & MinLength<2>;
  email: string & Email;
  password: string & MinLength<10>;
}

const CONFLICT = 409;
const people: string[] = [];
const comments: string[] = [];
let calls = 0;

export const signUp = formAction(
  async (_ctx: Ctx, { name, email }: SignUp) => {
    if (people.includes(email)) {
      throw new FnError(CONFLICT, "ERR_TAKEN", "Somebody has this email");
    }
    people.push(email);
    return { name, at: new Date(people.length) };
  },
  { invalidates: "page" },
);

export const all = query((_ctx: Ctx) => comments);

/** Refuses each second comment. */
export const comment = action(
  async (_ctx: Ctx, text: string) => {
    calls += 1;
    const isRefused = calls % 2 === 0;
    await new Promise<void>((resolve) => {
      setTimeout(resolve, calls % 7);
    });
    if (isRefused) {
      throw new FnError(CONFLICT, "ERR_REFUSED", "This comment is not for here");
    }
    comments.push(text);
    return comments.length;
  },
  { invalidates: [all] },
);

export const leave = action((_ctx: Ctx): void => redirect("/left"), { invalidates: "page" });

export const keep = formAction(async (ctx: Ctx, { title }: { title: string }) => {
  const photo = (await ctx.req.formData()).get("photo");
  return photo instanceof File ? `${title} ${photo.size}` : "no photo";
});

/** Gives what it gets, when the server reads it as the browser wrote it. */
export const echo = action((_ctx: Ctx, input: { text: string; sample: Sample }): Sample => {
  if (shown(input.sample) !== input.text) {
    throw new FnError(CONFLICT, "ERR_OTHER", shown(input.sample));
  }
  return input.sample;
});

/** How many people there are, and what they are called. */
export function known(): string {
  return `${people.length} ${people.join(" ")}`;
}
