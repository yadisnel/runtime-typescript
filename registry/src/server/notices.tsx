// What the registry writes to a person when a second factor of their account changes, in case it was not them.
import { log } from "rt:log";
import { mail } from "rt:mail";
import { sql } from "rt:sql";

import { settings } from "../config.ts";
import { texts } from "../messages.ts";
import { FactorMail } from "../ui/factor_mail.tsx";
import "./database.ts";
import { hasMail, mailerOf } from "./links.tsx";

/** A change of the second factors of an account, with the name of the passkey. */
type FactorChange = { readonly kind: "passkeyAdded" | "passkeyRemoved"; readonly name: string } | {
  readonly kind: "appAdded";
};

function said(change: FactorChange, language: string): string {
  switch (change.kind) {
    case "passkeyAdded":
      return texts.t("notice.passkeyAdded", { name: change.name }, language);
    case "passkeyRemoved":
      return texts.t("notice.passkeyRemoved", { name: change.name }, language);
    case "appAdded":
      return texts.t("notice.appAdded", {}, language);
  }
}

/** Tells the address of an account that its second factors have changed. The change is made: a message that cannot be
 * sent is an error in the log. */
export async function tellChange(account: string, change: FactorChange, language: string): Promise<
  void
> {
  if (!hasMail()) {
    return;
  }
  try {
    const { email } = await sql<{ email: string | null }>`
      select email from accounts where id = ${account}::text::uuid
    `.one();
    if (email === null) {
      return;
    }
    const { address, mail: { from } } = settings();
    const url = new URL("/account", address).href;
    await mailerOf().send({
      from,
      to: email,
      subject: texts.t("notice.subject", {}, language),
      ...await mail.render(FactorMail, { text: said(change, language), url, language }),
    });
  } catch (error) {
    log.error("nobody was told of a change of the second factors", { account, error });
  }
}
