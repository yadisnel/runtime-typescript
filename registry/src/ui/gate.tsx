// What a page shows before somebody has signed in and shown their second factor.
import type { SessionContext } from "rt:auth";
import { Field, Form, type JSX } from "rt:ui";

import { texts } from "../messages.ts";
import { type Gated, type Visitor, visitor } from "../server/accounts.ts";
import { hasMail } from "../server/links.tsx";
import { factorsOf } from "../server/passkeys.ts";
import { begin } from "../server/second_factor.ts";
import { requestLink, showCode } from "../server/web.server.ts";
import { AddPasskey, UsePasskey } from "./passkeys.tsx";

/** What is missing before the page shows itself. */
export type Missing =
  | { readonly kind: "session" }
  | /** The account has no second factor: `address` is what its app reads. */
    { readonly kind: "factor"; readonly address: string }
  | /** It has none, and the person signed in too long ago to make one. */
    { readonly kind: "again" }
  | { readonly kind: "code"; readonly hasApp: boolean; readonly hasPasskey: boolean };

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
  const { hasApp, hasPasskey } = await factorsOf(person.id);
  if (hasApp || hasPasskey) {
    return { kind: "code", hasApp, hasPasskey };
  }
  return person.isRecent
    ? { kind: "factor", address: await begin(person.id, person.name) }
    : { kind: "again" };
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

/** The button of a passkey, which does nothing without JavaScript. */
function PasskeyPart({ isNew, page, language }: {
  isNew: boolean;
  page: Gated;
  language: string;
}): JSX.Element {
  const failed = texts.t("passkeys.failed", {}, language);
  return (
    <>
      {
        isNew
          ? (
              <AddPasskey
                page={page}
                text={texts.t("passkeys.create", {}, language)}
                failed={failed}
                name={texts.t("passkeys.usual", {}, language)}
                label={null}
              />
            )
          : (
              <UsePasskey
                page={page}
                text={texts.t("passkeys.use", {}, language)}
                failed={failed}
              />
            )
      }
      <noscript><p class="soft">{texts.t("passkeys.noScript", {}, language)}</p></noscript>
    </>
  );
}

/** Asks for a second factor that the account has. */
export function Proof({ hasApp, hasPasskey, page, language }: {
  hasApp: boolean;
  hasPasskey: boolean;
  page: Gated;
  language: string;
}): JSX.Element {
  return (
    <>
      {hasPasskey ? <PasskeyPart isNew={false} page={page} language={language} /> : null}
      {
        hasApp
          ? (
              <>
                <p>{texts.t("account.proveText", {}, language)}</p>
                <CodeForm page={page} language={language} />
              </>
            )
          : null
      }
    </>
  );
}

function SignIn({ title, text, page, language }: {
  title: string;
  text: string;
  page: Gated;
  language: string;
}): JSX.Element {
  return (
    <section class="gate">
      <h1>{title}</h1>
      <p>{text}</p>
      <a class="button main" href={`/account/github?page=${encodeURIComponent(page)}`}>
        {texts.t("account.gitHub", {}, language)}
      </a>
      {hasMail() ? <LinkForm page={page} language={language} /> : null}
    </section>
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
        <SignIn
          title={texts.t("account.signIn", {}, language)}
          text={texts.t("account.signInText", {}, language)}
          page={page}
          language={language}
        />
      );
    case "again":
      return (
        <SignIn
          title={texts.t("account.signInAgain", {}, language)}
          text={texts.t("account.signInAgainText", {}, language)}
          page={page}
          language={language}
        />
      );
    case "factor":
      return (
        <section class="gate">
          <h1>{texts.t("account.setUp", {}, language)}</h1>
          <p>{texts.t("account.setUpText", {}, language)}</p>
          <PasskeyPart isNew page={page} language={language} />
          <h2>{texts.t("account.app", {}, language)}</h2>
          <p>{texts.t("account.appText", {}, language)}</p>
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
          <Proof
            hasApp={missing.hasApp}
            hasPasskey={missing.hasPasskey}
            page={page}
            language={language}
          />
        </section>
      );
  }
}
