import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import { visitor } from "../../server/accounts.ts";
import { type Advisory, listed, type Severity, TOOLCHAIN } from "../../server/advisories.ts";
import { severities } from "../../ui/advisory_form.tsx";
import { Empty, Label, Pager, type Tone } from "../../ui/parts.tsx";
import { Prose } from "../../ui/prose.tsx";

interface Data {
  readonly severity: Severity | null;
  readonly found: Awaited<ReturnType<typeof listed>>;
  /** Whether the person writes advisories. */
  readonly isAdmin: boolean;
}

const SIZE = 20;
const TONES: Readonly<{ [severity in Severity]: Tone }> = {
  low: "neutral",
  medium: "warning",
  high: "danger",
  critical: "danger",
};

export async function loader(ctx: Ctx): Promise<Data> {
  const { severity, page = 1 } = ctx.query<{ severity?: Severity; page?: i32 }>();
  const person = await visitor(ctx);
  return {
    severity: severity ?? null,
    found: await listed(severity ?? null, page),
    isAdmin: person?.is_admin ?? false,
  };
}

function addressOf(severity: string, page = 1): string {
  const asked: [string, string][] = [];
  if (severity !== "") {
    asked.push(["severity", severity]);
  }
  if (page > 1) {
    asked.push(["page", String(page)]);
  }
  return `/advisories?${new URLSearchParams(asked).toString()}`;
}

function Filter({ chosen, language }: { chosen: string; language: string }): JSX.Element {
  const options = [["", texts.t("advisories.all", {}, language)] as const, ...severities(language)];
  return (
    <nav class="segments" aria-label={texts.t("advisories.severity", {}, language)}>
      {options.map(([value, text]) => (
        <a href={addressOf(value)} aria-current={value === chosen ? "true" : undefined}>{text}</a>
      ))}
    </nav>
  );
}

function Row({ of: advisory, isAdmin, language }: {
  of: Advisory;
  isAdmin: boolean;
  language: string;
}): JSX.Element {
  const { id, package: name, affected, fixed, severity, description } = advisory;
  const text = severities(language).find(([value]) => value === severity)?.[1] ?? severity;
  return (
    <li id={id}>
      <div class="pair">
        {
          name === TOOLCHAIN
            ? <span class="name">{name}</span>
            : <a class="name" href={`/${name}`}>{name}</a>
        }
        <Label tone={TONES[severity]}>{text}</Label>
      </div>
      <Prose text={description} />
      <dl class="inline">
        <dt>{texts.t("advisories.affected", {}, language)}</dt>
        <dd>{affected}</dd>
        <dt>{texts.t("advisories.fixed", {}, language)}</dt>
        <dd>{fixed ?? texts.t("advisories.notFixed", {}, language)}</dd>
      </dl>
      <p class="soft">
        {id}
        {
          isAdmin
            ? <> · <a href={`/advisories/${id}`}>{texts.t("advisories.edit", {}, language)}</a></>
            : null
        }
      </p>
    </li>
  );
}

export default function Advisories({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { severity, isAdmin, found: { advisories, page, total } } = data;
  const title = texts.t("advisories.title", {}, language);
  return (
    <>
      <Title>{title}</Title>
      <div class="heading">
        <h1>{title}</h1>
        <p>{texts.t("advisories.lead", {}, language)}</p>
        {
          isAdmin
            ? (
                <a class="button main" href="/advisories/new">
                  {texts.t("advisories.write", {}, language)}
                </a>
              )
            : null
        }
      </div>
      <Filter chosen={severity ?? ""} language={language} />
      {
        advisories.length === 0
          ? (
              <Empty
                title={texts.t("advisories.none", {}, language)}
                text={texts.t("advisories.noneText", {}, language)}
              />
            )
          : (
              <ul class="rows">
                {advisories.map((one) => <Row of={one} isAdmin={isAdmin} language={language} />)}
              </ul>
            )
      }
      <Pager
        page={Number(page)}
        count={Number(total)}
        size={SIZE}
        address={(at) => addressOf(severity ?? "", at)}
        language={language}
      />
    </>
  );
}
