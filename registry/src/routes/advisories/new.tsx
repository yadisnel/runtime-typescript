import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import { administrator } from "../../server/accounts.ts";
import { NewAdvisoryForm } from "../../ui/advisory_form.tsx";

export async function loader(ctx: Ctx): Promise<null> {
  await administrator(ctx);
  return null;
}

export default function NewAdvisory({ ctx }: { ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("advisories.write", {}, language);
  return (
    <section class="narrow">
      <Title>{title}</Title>
      <h1>{title}</h1>
      <NewAdvisoryForm language={language} />
    </section>
  );
}
