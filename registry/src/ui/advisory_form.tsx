// The form that an administrator writes an advisory with, new or not.
import { Field, Form, type JSX } from "rt:ui";

import { texts } from "../messages.ts";
import type { Advisory } from "../server/advisories.ts";
import { editAdvisory, publishAdvisory } from "../server/web.server.ts";
import { Choice } from "./parts.tsx";

const LONGEST = 4_000;

/** The severities, the worst first. */
export function severities(language: string): readonly (readonly [value: string, text: string])[] {
  return [
    ["critical", texts.t("advisories.critical", {}, language)],
    ["high", texts.t("advisories.high", {}, language)],
    ["medium", texts.t("advisories.medium", {}, language)],
    ["low", texts.t("advisories.low", {}, language)],
  ];
}

function Fields({ of: advisory, language }: {
  of: Advisory | undefined;
  language: string;
}): JSX.Element {
  return (
    <>
      <Field
        name="package"
        label={texts.t("advisories.package", {}, language)}
        value={advisory?.package ?? ""}
        required
      >
        {texts.t("advisories.packageHelp", {}, language)}
      </Field>
      <Field
        name="affected"
        label={texts.t("advisories.affected", {}, language)}
        value={advisory?.affected ?? ""}
        required
      >
        {texts.t("advisories.affectedHelp", {}, language)}
      </Field>
      <Field
        name="fixed"
        label={texts.t("advisories.fixed", {}, language)}
        value={advisory?.fixed ?? ""}
      >
        {texts.t("advisories.fixedHelp", {}, language)}
      </Field>
      <Choice
        name="severity"
        label={texts.t("advisories.severity", {}, language)}
        options={severities(language)}
        chosen={advisory?.severity ?? "high"}
      />
      <label for="description">{texts.t("advisories.description", {}, language)}</label>
      <textarea id="description" name="description" rows={6} maxLength={LONGEST} required>
        {advisory?.description ?? ""}
      </textarea>
    </>
  );
}

export function NewAdvisoryForm({ language }: { language: string }): JSX.Element {
  return (
    <Form action={publishAdvisory} class="fields">
      <Fields of={undefined} language={language} />
      <button type="submit" class="main">{texts.t("advisories.publish", {}, language)}</button>
    </Form>
  );
}

export function EditAdvisoryForm({ advisory, language }: {
  advisory: Advisory;
  language: string;
}): JSX.Element {
  return (
    <Form action={editAdvisory} class="fields">
      <input type="hidden" name="id" value={advisory.id} />
      <Fields of={advisory} language={language} />
      <label class="check">
        <input type="checkbox" name="withdrawn" value="true" />
        {texts.t("advisories.withdrawn", {}, language)}
      </label>
      <button type="submit" class="main">{texts.t("advisories.save", {}, language)}</button>
    </Form>
  );
}
