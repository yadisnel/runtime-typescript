import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import type { Visitor } from "../../server/accounts.ts";
import { factorsOf, type PasskeyInfo, passkeysOf } from "../../server/passkeys.ts";
import { type Membership, scopesOf } from "../../server/scopes.ts";
import { type TokenInfo, tokensOf } from "../../server/tokens.ts";
import { cancelToken, createScope, dropPasskey } from "../../server/web.server.ts";
import { admitted, Gate, type Missing, Proof } from "../../ui/gate.tsx";
import { dayOf, Empty, Sure } from "../../ui/parts.tsx";
import { AddPasskey } from "../../ui/passkeys.tsx";

interface Account {
  readonly person: Visitor;
  readonly scopes: readonly Membership[];
  readonly tokens: readonly TokenInfo[];
  readonly passkeys: readonly PasskeyInfo[];
  readonly hasApp: boolean;
}

type Data = Account | Missing;

export async function loader(ctx: Ctx): Promise<Data> {
  ctx.header("cache-control", "no-store");
  const person = await admitted(ctx);
  if ("kind" in person) {
    return person;
  }
  const [scopes, tokens, passkeys, { hasApp }] = await Promise.all([
    scopesOf(person.id),
    tokensOf(person.id),
    passkeysOf(person.id),
    factorsOf(person.id),
  ]);
  return { person, scopes, tokens, passkeys, hasApp };
}

function Scopes({ of: scopes, language }: {
  of: readonly Membership[];
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("scopes.title", {}, language)}</h2>
      {
        scopes.length === 0
          ? (
              <Empty
                title={texts.t("scopes.none", {}, language)}
                text={texts.t("scopes.noneText", {}, language)}
              />
            )
          : (
              <ul class="rows">
                {scopes.map(({ scope, role }) => (
                  <li class="pair">
                    <a class="name" href={`/account/scopes/${scope}`}>{`@${scope}`}</a>
                    <span class="soft">
                      {
                        role === "owner"
                          ? texts.t("scopes.owner", {}, language)
                          : texts.t("scopes.publisher", {}, language)
                      }
                    </span>
                  </li>
                ))}
              </ul>
            )
      }
      <p>{texts.t("scopes.lead", {}, language)}</p>
      <Form action={createScope} class="fields">
        <Field
          name="name"
          label={texts.t("scopes.name", {}, language)}
          autoComplete="off"
          maxLength={64}
          required
        >
          {texts.t("scopes.nameHelp", {}, language)}
        </Field>
        <button type="submit" class="main">{texts.t("scopes.create", {}, language)}</button>
      </Form>
    </section>
  );
}

function actionText(action: string, language: string): string {
  return action === "publish"
    ? texts.t("tokens.publish", {}, language)
    : texts.t("tokens.yank", {}, language);
}

function Tokens({ of: tokens, language }: {
  of: readonly TokenInfo[];
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("tokens.title", {}, language)}</h2>
      {
        tokens.length === 0
          ? (
              <Empty
                title={texts.t("tokens.none", {}, language)}
                text={texts.t("tokens.noneText", {}, language)}
              />
            )
          : (
              <>
                <p>{texts.t("tokens.lead", {}, language)}</p>
                <ul class="rows">
                  {tokens.map(({ id, scope, actions, expires_at, seen_at, is_used }) => (
                    <li>
                      <p class="name">
                        {`@${scope}: ${actions.map((one) => actionText(one, language)).join(", ")}`}
                      </p>
                      <p class="soft">
                        {
                          is_used
                            ? texts.t("tokens.used", { date: dayOf(seen_at, language) }, language)
                            : texts.t("tokens.unused", {}, language)
                        }
                        {" · "}
                        {texts.t("tokens.ends", { date: dayOf(expires_at, language) }, language)}
                      </p>
                      <Sure
                        label={texts.t("tokens.cancel", {}, language)}
                        text={texts.t("tokens.cancelSure", {}, language)}
                      >
                        <Form action={cancelToken}>
                          <input type="hidden" name="token" value={id} />
                          <button type="submit" class="danger">
                            {texts.t("tokens.cancel", {}, language)}
                          </button>
                        </Form>
                      </Sure>
                    </li>
                  ))}
                </ul>
              </>
            )
      }
    </section>
  );
}

function RemovePasskey({ id, language }: { id: string; language: string }): JSX.Element {
  return (
    <Sure
      label={texts.t("passkeys.remove", {}, language)}
      text={texts.t("passkeys.removeSure", {}, language)}
    >
      <Form action={dropPasskey}>
        <input type="hidden" name="passkey" value={id} />
        <button type="submit" class="danger">{texts.t("passkeys.remove", {}, language)}</button>
      </Form>
    </Sure>
  );
}

function NewPasskey({ language }: { language: string }): JSX.Element {
  return (
    <>
      <AddPasskey
        page="/account"
        text={texts.t("passkeys.create", {}, language)}
        failed={texts.t("passkeys.failed", {}, language)}
        name={texts.t("passkeys.usual", {}, language)}
        label={texts.t("passkeys.name", {}, language)}
      />
      <noscript><p class="soft">{texts.t("passkeys.noScript", {}, language)}</p></noscript>
    </>
  );
}

/** The passkeys of an account. Who wants to change them has to have shown their second factor just before. */
function Passkeys({ of: passkeys, hasApp, isFresh, language }: {
  of: readonly PasskeyInfo[];
  hasApp: boolean;
  isFresh: boolean;
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("passkeys.title", {}, language)}</h2>
      <p>{texts.t("passkeys.lead", {}, language)}</p>
      {
        passkeys.length === 0
          ? null
          : (
              <ul class="rows">
                {passkeys.map(({ id, label, seen_at, is_used }) => (
                  <li>
                    <p class="name">{label}</p>
                    <p class="soft">
                      {
                        is_used
                          ? texts.t("tokens.used", { date: dayOf(seen_at, language) }, language)
                          : texts.t("tokens.unused", {}, language)
                      }
                    </p>
                    {isFresh ? <RemovePasskey id={id} language={language} /> : null}
                  </li>
                ))}
              </ul>
            )
      }
      {
        isFresh
          ? <NewPasskey language={language} />
          : (
              <>
                <p>{texts.t("passkeys.change", {}, language)}</p>
                <Proof
                  hasApp={hasApp}
                  hasPasskey={passkeys.length > 0}
                  page="/account"
                  language={language}
                />
              </>
            )
      }
    </section>
  );
}

export default function AccountPage({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("account.title", {}, language);
  if ("kind" in data) {
    return (<><Title>{title}</Title><Gate missing={data} page="/account" language={language} /></>);
  }
  return (
    <div class="narrow">
      <Title>{title}</Title>
      <div class="heading">
        <h1>{title}</h1>
        <p>{data.person.name}</p>
        <form method="post" action="/account/sign-out">
          <button type="submit">{texts.t("account.signOut", {}, language)}</button>
        </form>
      </div>
      <Scopes of={data.scopes} language={language} />
      <Tokens of={data.tokens} language={language} />
      <Passkeys
        of={data.passkeys}
        hasApp={data.hasApp}
        isFresh={data.person.isFresh}
        language={language}
      />
    </div>
  );
}
