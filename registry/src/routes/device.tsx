// Where `rt login` sends the person (RFC 8628, section 3.3).
import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";
import { type Membership, scopesOf } from "../server/scopes.ts";
import { allowDevice, denyDevice } from "../server/web.server.ts";
import { admitted, Gate, type Missing } from "../ui/gate.tsx";
import { Choice, Empty, Notice } from "../ui/parts.tsx";

type End = "allowed" | "denied";

interface Device {
  readonly end: End | null;
  readonly scopes: readonly Membership[];
}

type Data = Device | Missing;

/** How many days a token may last, the shortest first (061 FR-012). */
const DAYS: readonly number[] = [7, 30, 90];
const USUAL_DAYS = "30";

export async function loader(ctx: Ctx): Promise<Data> {
  ctx.header("cache-control", "no-store");
  const person = await admitted(ctx);
  if ("kind" in person) {
    return person;
  }
  const { end } = ctx.query<{ end?: End }>();
  return { end: end ?? null, scopes: await scopesOf(person.id) };
}

function CodeField({ language }: { language: string }): JSX.Element {
  return (
    <Field
      name="code"
      label={texts.t("device.code", {}, language)}
      placeholder="BCDF-GHJK"
      autoComplete="off"
      maxLength={20}
      required
    />
  );
}

function Allow({ scopes, language }: {
  scopes: readonly Membership[];
  language: string;
}): JSX.Element {
  return (
    <Form action={allowDevice} class="fields">
      <CodeField language={language} />
      <Choice
        name="scope"
        label={texts.t("device.scope", {}, language)}
        options={scopes.map(({ scope }) => [scope, `@${scope}`] as const)}
      />
      <Choice
        name="use"
        label={texts.t("device.use", {}, language)}
        options={[
          ["publish", texts.t("device.publish", {}, language)],
          ["yank", texts.t("device.yank", {}, language)],
          ["both", texts.t("device.both", {}, language)],
        ]}
      />
      <Choice
        name="days"
        label={texts.t("device.days", {}, language)}
        options={DAYS.map((days) => [
          String(days),
          texts.t("device.daysOf", { days }, language),
        ] as const)}
        chosen={USUAL_DAYS}
      />
      <button type="submit" class="main">{texts.t("device.allow", {}, language)}</button>
    </Form>
  );
}

function Ended({ end, language }: { end: End; language: string }): JSX.Element {
  return end === "allowed"
    ? (
        <Notice tone="good" title={texts.t("device.allowed", {}, language)}>
          {texts.t("device.allowedText", {}, language)}
        </Notice>
      )
    : (
        <Notice tone="neutral" title={texts.t("device.denied", {}, language)}>
          {texts.t("device.deniedText", {}, language)}
        </Notice>
      );
}

function Connect({ scopes, language }: {
  scopes: readonly Membership[];
  language: string;
}): JSX.Element {
  if (scopes.length === 0) {
    return (
      <>
        <Empty
          title={texts.t("scopes.none", {}, language)}
          text={texts.t("scopes.noneText", {}, language)}
        />
        <a class="button main" href="/account">{texts.t("scopes.create", {}, language)}</a>
      </>
    );
  }
  return (
    <>
      <section>
        <p>{texts.t("device.lead", {}, language)}</p>
        <p>{texts.t("device.warning", {}, language)}</p>
      </section>
      <Allow scopes={scopes} language={language} />
      <details class="sure">
        <summary>{texts.t("device.deny", {}, language)}</summary>
        <Form action={denyDevice} class="fields">
          <CodeField language={language} />
          <button type="submit" class="danger">{texts.t("device.deny", {}, language)}</button>
        </Form>
      </details>
    </>
  );
}

export default function DevicePage({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("device.title", {}, language);
  if ("kind" in data) {
    return (<><Title>{title}</Title><Gate missing={data} page="/device" language={language} /></>);
  }
  const { end, scopes } = data;
  return (
    <div class="narrow">
      <Title>{title}</Title>
      <h1>{title}</h1>
      {
        end === null
          ? <Connect scopes={scopes} language={language} />
          : <Ended end={end} language={language} />
      }
    </div>
  );
}
