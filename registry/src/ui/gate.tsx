// What a page shows before somebody has signed in and shown their second factor (061 FR-012).
import type { SessionContext } from "rt:auth";
import { Field, Form, type JSX } from "rt:ui";

import { texts } from "../messages.ts";
import { type Gated, type Visitor, visitor } from "../server/accounts.ts";
import { hasMail } from "../server/links.tsx";
import { begin, isConfirmed } from "../server/second_factor.ts";
import { requestLink, showCode } from "../server/web.server.ts";

/** What is missing before the page shows itself. */
export type Missing =
  | { readonly kind: "session" }
  | /** The account has no second factor: `address` is what its app reads. */
    { readonly kind: "factor"; readonly address: string }
  | { readonly kind: "code" };

const GROUP = /.{1,4}/g;

/** The person of a page, or what is missing. */
export async function admitted(ctx: SessionContext): Promise<Visitor | Missing> {
  const person = await visitor(ctx);
  if (person === null) {
    return { kind: "session" };
  }
  if (person.isProved) {
    return person;
  }
  return await isConfirmed(person.id)
    ? { kind: "code" }
    : { kind: "factor", address: await begin(person.id, person.name) };
}

/** The key of an `otpauth:` address, in groups of four letters. */
function keyIn(address: string): string {
  const key = new URL(address).searchParams.get("secret") ?? "";
  return (key.match(GROUP) ?? []).join(" ");
}

function CodeForm({ page, language }: { page: Gated; language: string }): JSX.Element {
  return (
    <Form action={showCode} class="fields">
      <input type="hidden" name="page" value={page} />
      <Field
        name="code"
        label={texts.t("account.code", {}, language)}
        inputMode="numeric"
        autoComplete="one-time-code"
        maxLength={7}
        required
      />
      <button type="submit" class="main">{texts.t("account.check", {}, language)}</button>
    </Form>
  );
}

function LinkForm({ page, language }: { page: Gated; language: string }): JSX.Element {
  return (
    <Form action={requestLink} class="fields">
      <input type="hidden" name="page" value={page} />
      <Field
        name="email"
        type="email"
        label={texts.t("account.email", {}, language)}
        autoComplete="email"
        maxLength={254}
        required
      />
      <button type="submit">{texts.t("account.sendLink", {}, language)}</button>
    </Form>
  );
}

export function Gate({ missing, page, language }: {
  missing: Missing;
  page: Gated;
  language: string;
}): JSX.Element {
  switch (missing.kind) {
    case "session":
      return (
        <section class="gate">
          <h1>{texts.t("account.signIn", {}, language)}</h1>
          <p>{texts.t("account.signInText", {}, language)}</p>
          <a class="button main" href={`/account/github?page=${encodeURIComponent(page)}`}>
            {texts.t("account.gitHub", {}, language)}
          </a>
          {hasMail() ? <LinkForm page={page} language={language} /> : null}
        </section>
      );
    case "factor":
      return (
        <section class="gate">
          <h1>{texts.t("account.setUp", {}, language)}</h1>
          <p>{texts.t("account.setUpText", {}, language)}</p>
          <dl>
            <dt>{texts.t("account.key", {}, language)}</dt>
            <dd><code>{keyIn(missing.address)}</code></dd>
          </dl>
          <p><a href={missing.address}>{texts.t("account.open", {}, language)}</a></p>
          <CodeForm page={page} language={language} />
        </section>
      );
    case "code":
      return (
        <section class="gate">
          <h1>{texts.t("account.prove", {}, language)}</h1>
          <p>{texts.t("account.proveText", {}, language)}</p>
          <CodeForm page={page} language={language} />
        </section>
      );
  }
}
