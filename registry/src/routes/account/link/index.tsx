// What somebody reads after they ask for a link, or when the one that they open is not good (061 FR-009).
import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Title } from "rt:ui";

import { texts } from "../../../messages.ts";

interface Data {
  readonly isOld: boolean;
}

export async function loader(ctx: Ctx): Promise<Data> {
  ctx.header("cache-control", "no-store");
  const { end } = ctx.query<{ end?: "old" }>();
  return { isOld: end === "old" };
}

export default function LinkPage({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { isOld } = data;
  const title = texts.t(isOld ? "account.linkOld" : "account.linkSent", {}, language);
  return (
    <section class="gate">
      <Title>{title}</Title>
      <h1>{title}</h1>
      <p>{texts.t(isOld ? "account.linkOldText" : "account.linkSentText", {}, language)}</p>
      <a class="button" href="/account">{texts.t("account.linkAgain", {}, language)}</a>
    </section>
  );
}
