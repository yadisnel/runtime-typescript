// The email that says that a second factor of an account has changed.
import { mail } from "rt:mail";
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";

const PADDING = "24px";

export function FactorMail({ text, url, language }: {
  text: string;
  url: string;
  language: string;
}): JSX.Element {
  return (
    <mail.Email>
      <mail.Section padding={PADDING}>
        <mail.Heading>{texts.t("notice.subject", {}, language)}</mail.Heading>
        <mail.Text>{text}</mail.Text>
        <mail.Text>{texts.t("notice.notYou", {}, language)}</mail.Text>
        <mail.Button href={url}>{texts.t("notice.open", {}, language)}</mail.Button>
      </mail.Section>
    </mail.Email>
  );
}
