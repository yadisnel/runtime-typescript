import { locale } from "rt:i18n";
import { type ErrorPageProps, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";

export default function NotFound({ ctx }: ErrorPageProps): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("fault.notFound", {}, language);
  return (
    <section class="gate">
      <Title>{title}</Title>
      <h1>{title}</h1>
      <p>{texts.t("fault.notFoundText", {}, language)}</p>
      <a class="button main" href="/">{texts.t("fault.home", {}, language)}</a>
    </section>
  );
}
