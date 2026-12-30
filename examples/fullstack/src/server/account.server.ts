// Signing up, signing in and signing out.
import { action, FnError, formAction, redirect } from "rt:http";
import { locale } from "rt:i18n";
import type { Email, MaxLength, MinLength } from "rt:validate";

import { texts } from "../messages.ts";
import { add, find, sessions } from "./people.ts";
import { welcome } from "./welcome.ts";

interface SignUp {
  name: string & MinLength<1> & MaxLength<80>;
  email: string & Email;
  password: string & MinLength<10> & MaxLength<200>;
}

interface SignIn {
  email: string & Email;
  password: string;
}

const CONFLICT = 409;
const UNAUTHORIZED = 401;

export const signUp = formAction(async (ctx, { name, email, password }: SignUp): Promise<void> => {
  const language = locale(ctx);
  const person = await add(name, email, password);
  if (person === null) {
    throw new FnError(CONFLICT, "ERR_TAKEN", texts.t("account.taken", {}, language));
  }
  await sessions.write(ctx, { userId: person.id });
  await sessions.regenerate(ctx);
  await welcome.enqueue({
    to: person.email,
    subject: texts.t("mail.subject", {}, language),
    text: texts.t("mail.text", { name }, language),
  });
  redirect("/tasks");
});

export const signIn = formAction(async (ctx, { email, password }: SignIn): Promise<void> => {
  const person = await find(email, password);
  if (person === null) {
    throw new FnError(UNAUTHORIZED, "ERR_SIGN_IN", texts.t("account.wrong", {}, locale(ctx)));
  }
  await sessions.write(ctx, { userId: person.id });
  await sessions.regenerate(ctx);
  redirect("/tasks");
});

export const signOut = action(async (ctx, _: object): Promise<void> => {
  await sessions.destroy(ctx);
  redirect("/");
});
