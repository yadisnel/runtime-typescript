import type { Ctx } from "rt:http";
import { Field, Form, type JSX } from "rt:ui";

import { signUp } from "../people.server.ts";

/** What the form left for this page, and what the action gives to code of the server. */
export default async function Result({ ctx }: { ctx: Ctx }): Promise<JSX.Element> {
  const left = signUp.resultOf(ctx);
  const again = signUp.resultOf(ctx) === undefined ? "once" : "twice";
  const sent = new FormData();
  sent.set("name", "E");
  sent.set("email", "no");
  sent.set("password", "short");
  const called = await signUp.call(ctx, sent);
  const wrong = called.ok ? "nothing" : [...called.fieldErrors.keys()].toSorted().join(" ");
  const told = left === undefined ? "nothing" : left.ok ? `${left.value.name} is in` : "refused";
  return (
    <main>
      <p>{`${told}, ${again}, wrong: ${wrong}`}</p>
      <Form action={signUp}>
        <Field name="name" label="Name" />
        <Field name="email" label="Email" />
        <Field name="password" label="Password" type="password" />
      </Form>
    </main>
  );
}
