// The email with the link of a sign-in (061 FR-009).
import { mail } from "rt:mail";
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";

const PADDING = "24px";

export function LinkMail({ url, language }: { url: string; language: string }): JSX.Element {
  return (
    <mail.Email>
      <mail.Section padding={PADDING}>
        <mail.Heading>{texts.t("mail.subject", {}, language)}</mail.Heading>
        <mail.Text>{texts.t("mail.lead", {}, language)}</mail.Text>
        <mail.Button href={url}>{texts.t("mail.open", {}, language)}</mail.Button>
        <mail.Text>{texts.t("mail.ignore", {}, language)}</mail.Text>
      </mail.Section>
    </mail.Email>
  );
}
