// What the buttons of the passkeys ask the registry for.
import {
  type AuthenticationResponseJSON,
  authorize,
  type PublicKeyCredentialCreationOptionsJSON,
  type PublicKeyCredentialRequestOptionsJSON,
  type RegistrationResponseJSON,
} from "rt:auth";
import { action, type Ctx, redirect } from "rt:http";
import { locale } from "rt:i18n";
import type { MaxLength, MinLength } from "rt:validate";

import { texts } from "../messages.ts";
import { type Gated, prove, type Visitor, visitor } from "./accounts.ts";
import { factorsOf, invite, keep, question, secondFactor, use } from "./passkeys.ts";
import { explained } from "./problems.ts";

const FORBIDDEN = 403;
const CONFLICT = 409;
const UNPROCESSABLE = 422;
const TOO_MANY = 429;

/** Who has a session, with or without their second factor. */
async function signedIn(ctx: Ctx): Promise<Visitor> {
  const person = await visitor(ctx);
  if (person === null) {
    redirect("/account");
  }
  return person;
}

export const askNewPasskey = action(
  async (ctx: Ctx, _: null): Promise<PublicKeyCredentialCreationOptionsJSON> => {
    const person = await signedIn(ctx);
    const language = locale(ctx);
    const allowed = authorize(secondFactor, person, "add", await factorsOf(person.id));
    await explained(allowed, [[FORBIDDEN, texts.t("passkeys.needsFactor", {}, language)]]);
    const why = texts.t("passkeys.tooMany", {}, language);
    return await explained(invite(ctx, person), [[TOO_MANY, why]]);
  },
);

/** Adds a passkey. Who makes one has shown it, so it opens the page too. */
export const addPasskey = action(
  async (
    ctx: Ctx,
    { answer, label, page }: {
      answer: RegistrationResponseJSON;
      label: string & MinLength<1> & MaxLength<60>;
      page: Gated;
    },
  ): Promise<void> => {
    const person = await signedIn(ctx);
    const language = locale(ctx);
    const allowed = authorize(secondFactor, person, "add", await factorsOf(person.id));
    await explained(allowed, [[FORBIDDEN, texts.t("passkeys.needsFactor", {}, language)]]);
    await explained(keep(ctx, person, label, answer), [
      [FORBIDDEN, texts.t("passkeys.needsFactor", {}, language)],
      [CONFLICT, texts.t("passkeys.taken", {}, language)],
      [UNPROCESSABLE, texts.t("passkeys.notAdded", {}, language)],
    ]);
    if (!person.isProved) {
      await prove(ctx);
    }
    redirect(page);
  },
);

export const askForPasskey = action(
  async (ctx: Ctx, _: null): Promise<PublicKeyCredentialRequestOptionsJSON> => {
    const person = await signedIn(ctx);
    const language = locale(ctx);
    const allowed = authorize(secondFactor, person, "show", await factorsOf(person.id));
    await explained(allowed, [[FORBIDDEN, texts.t("passkeys.none", {}, language)]]);
    const why = texts.t("passkeys.tooMany", {}, language);
    return await explained(question(ctx, person.id), [[TOO_MANY, why]]);
  },
);

export const showPasskey = action(
  async (ctx: Ctx, { answer, page }: { answer: AuthenticationResponseJSON; page: Gated }): Promise<
    void
  > => {
    const person = await signedIn(ctx);
    const language = locale(ctx);
    const allowed = authorize(secondFactor, person, "show", await factorsOf(person.id));
    await explained(allowed, [[FORBIDDEN, texts.t("passkeys.none", {}, language)]]);
    const why = texts.t("passkeys.wrong", {}, language);
    await explained(use(ctx, person.id, answer), [[UNPROCESSABLE, why]]);
    await prove(ctx);
    redirect(page);
  },
);
