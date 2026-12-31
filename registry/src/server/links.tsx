// The sign-in with a link that comes in an email.
import { magicLink, type SessionContext } from "rt:auth";
import { mail, type Mailer } from "rt:mail";
import { database } from "rt:sql";
import type { Email } from "rt:validate";

import { settings } from "../config.ts";
import { texts } from "../messages.ts";
import { LinkMail } from "../ui/link_mail.tsx";
import { accountOfEmail, type Gated, signIn } from "./accounts.ts";
import "./database.ts";

const DEVICE: Gated = "/device";
/** The page that takes the token of a link. */
const OPEN = "/account/link/open";

let mailer: Mailer | undefined;

/** Sends the next messages with `other`, as the tests do. */
export function useMailer(other: Mailer): void {
  mailer = other;
}

/** Whether the registry has a server of mail. Without one, people sign in only with GitHub. */
export function hasMail(): boolean {
  return mailer !== undefined || settings().mail.host !== "";
}

/** What sends the messages of the registry. */
export function mailerOf(): Mailer {
  const { host, secure, user, password } = settings().mail;
  const auth = user === "" ? {} : { auth: { user, pass: password } };
  mailer ??= mail.smtp({ host, secure, ...auth });
  return mailer;
}

/** Sends a link to `email`, which goes back to `page`. It says nothing of whether the address has an account. */
export async function sendLink(
  ctx: SessionContext,
  email: Email,
  page: Gated,
  language: string,
): Promise<void> {
  const { address, mail: { from } } = settings();
  await magicLink.send(ctx, email, {
    mailer: mailerOf(),
    from,
    subject: texts.t("mail.subject", {}, language),
    template: ({ url }) => <LinkMail url={url} language={language} />,
    url: new URL(OPEN, address).href,
    redirectTo: page,
    store: database(),
  });
}

/** Signs in who opens a link, and gives the page that they left; null for a link that is not good. */
export async function openLink(ctx: SessionContext, token: string): Promise<Gated | null> {
  const opened = await magicLink.verify(ctx, token, { store: database() });
  if (opened === null) {
    return null;
  }
  await signIn(ctx, await accountOfEmail(opened.email));
  return opened.redirectTo === DEVICE ? DEVICE : "/account";
}
