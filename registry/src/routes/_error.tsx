import { locale } from "rt:i18n";
import { type ErrorPageProps, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";

const SERVER_ERROR = 500;

export default function Fault({ ctx, status }: ErrorPageProps): JSX.Element {
  const language = locale(ctx);
  const isOurs = status >= SERVER_ERROR;
  const title = isOurs
    ? texts.t("fault.wrong", {}, language)
    : texts.t("fault.refused", {}, language);
  return (
    <section class="gate">
      <Title>{title}</Title>
      <h1>{title}</h1>
      <p>
        {
          isOurs
            ? texts.t("fault.wrongText", {}, language)
            : texts.t("fault.refusedText", {}, language)
        }
      </p>
      <a class="button main" href="/">{texts.t("fault.home", {}, language)}</a>
    </section>
  );
}
