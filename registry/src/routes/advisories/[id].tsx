import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import { administrator } from "../../server/accounts.ts";
import { type Advisory, one } from "../../server/advisories.ts";
import { EditAdvisoryForm } from "../../ui/advisory_form.tsx";

export async function loader(ctx: Ctx<{ id: string }>): Promise<Advisory> {
  await administrator(ctx);
  return await one(ctx.params.id);
}

export default function EditAdvisory({ data, ctx }: { data: Advisory; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("advisories.editTitle", { id: data.id }, language);
  return (
    <section class="narrow">
      <Title>{title}</Title>
      <h1>{title}</h1>
      <EditAdvisoryForm advisory={data} language={language} />
    </section>
  );
}
