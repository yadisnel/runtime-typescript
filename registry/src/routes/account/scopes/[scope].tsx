import type { Ctx } from "rt:http";
import { redirect } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../../../messages.ts";
import { type Member, membersOf } from "../../../server/scopes.ts";
import { addMember, dropMember } from "../../../server/web.server.ts";
import { admitted } from "../../../ui/gate.tsx";
import { Choice, Sure } from "../../../ui/parts.tsx";

interface Data {
  readonly scope: string;
  /** The account of who reads the page. */
  readonly own: string;
  readonly members: readonly Member[];
}

export async function loader(ctx: Ctx<{ scope: string }>): Promise<Data> {
  ctx.header("cache-control", "no-store");
  const person = await admitted(ctx);
  if ("kind" in person) {
    redirect("/account");
  }
  const { scope } = ctx.params;
  return { scope, own: person.id, members: await membersOf(scope, person.id) };
}

function Row({ of: { id, name, email, role }, scope, own, isOwner, language }: {
  of: Member;
  scope: string;
  own: string;
  isOwner: boolean;
  language: string;
}): JSX.Element {
  const isOwn = id === own;
  const label = isOwn
    ? texts.t("scopes.leave", {}, language)
    : texts.t("scopes.remove", {}, language);
  return (
    <li>
      <div class="pair">
        <span class="name">
          {isOwn ? `${name} (${texts.t("scopes.you", {}, language)})` : name}
        </span>
        <span class="soft">
          {
            role === "owner"
              ? texts.t("scopes.owner", {}, language)
              : texts.t("scopes.publisher", {}, language)
          }
        </span>
      </div>
      {email === null || email === name ? null : <p class="soft">{email}</p>}
      {
        isOwner || isOwn
          ? (
              <Sure
                label={label}
                text={
                  isOwn
                    ? texts.t("scopes.sureOwn", {}, language)
                    : texts.t("scopes.sure", {}, language)
                }
              >
                <Form action={dropMember} id={`drop-${id}`}>
                  <input type="hidden" name="scope" value={scope} />
                  <input type="hidden" name="member" value={id} />
                  <button type="submit" class="danger">{label}</button>
                </Form>
              </Sure>
            )
          : null
      }
    </li>
  );
}

function AddMember({ scope, language }: { scope: string; language: string }): JSX.Element {
  return (
    <section>
      <h2>{texts.t("scopes.add", {}, language)}</h2>
      <Form action={addMember} class="fields">
        <input type="hidden" name="scope" value={scope} />
        <Field
          name="email"
          type="email"
          label={texts.t("scopes.email", {}, language)}
          autoComplete="off"
          required
        />
        <Choice
          name="role"
          label={texts.t("scopes.role", {}, language)}
          options={[
            ["publisher", texts.t("scopes.publisher", {}, language)],
            ["owner", texts.t("scopes.owner", {}, language)],
          ]}
          help={texts.t("scopes.roleHelp", {}, language)}
        />
        <button type="submit" class="main">{texts.t("scopes.save", {}, language)}</button>
      </Form>
    </section>
  );
}

export default function ScopePage({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { scope, own, members } = data;
  const isOwner = members.some(({ id, role }) => id === own && role === "owner");
  return (
    <div class="narrow">
      <Title>{`@${scope}`}</Title>
      <div class="heading">
        <h1>{`@${scope}`}</h1>
        <p><a href="/account">{texts.t("account.title", {}, language)}</a></p>
      </div>
      <section>
        <h2>{texts.t("scopes.members", {}, language)}</h2>
        <ul class="rows">
          {members.map((one) => (
            <Row of={one} scope={scope} own={own} isOwner={isOwner} language={language} />
          ))}
        </ul>
      </section>
      {isOwner ? <AddMember scope={scope} language={language} /> : null}
    </div>
  );
}
