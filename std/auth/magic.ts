// `magicLink` (047 FR-009): a sign-in with a link that comes in an email.

import type { Mailer } from "../mail/mailer.ts";
import { render } from "../mail/render.ts";
import type { Component } from "../ui/control.ts";
import { validate } from "../validate/mod.ts";
import type { Email } from "../validate/refinements.ts";
import { MagicLinks, type Opened } from "./magic_link.ts";
import { processLinks } from "./process_links.ts";
import { programSealer } from "./program_sealer.ts";
import type { RecordServer } from "./records.ts";
import type { SessionContext } from "./session.ts";

/** Where the links wait for their click. */
interface StoreOptions {
  /** A server that the replicas of the program share. By default the links are in the memory of the process. */
  store?: RecordServer;
}

interface SendOptions extends StoreOptions {
  mailer: Mailer;
  /** The address that sends the email. */
  from: string;
  subject: string;
  /** What the email says, with the link in `url`. */
  template: Component<{ url: string }>;
  /** The whole URL of the page that calls `verify`, which gets the token in its parameter `token`. */
  url: string;
  /** A path of that site for after the sign-in, which `verify` gives back. */
  redirectTo?: string;
}

const sealer = programSealer("magic link");

function linksOf(store: RecordServer | undefined): MagicLinks {
  return new MagicLinks(store === undefined ? processLinks : store.records$("link"), sealer);
}

/**
 * Sends to `email` a link that is good for 15 minutes in the browser that asks for it.
 * @example
 * ```ts
 * import { mail, type Mailer } from "rt:mail";
 * function SignIn({ url }: { url: string }) {
 *   return <mail.Email><mail.Button href={url}>Sign in</mail.Button></mail.Email>;
 * }
 * async function signIn(ctx: SessionContext, mailer: Mailer, email: string): Promise<void> {
 *   const url = "https://example.com/sign-in/link";
 *   const from = "shop@example.com";
 *   await magicLink.send(ctx, email, { mailer, from, subject: "Your link", template: SignIn, url });
 * }
 * ```
 */
export async function send(ctx: SessionContext, email: Email, options: SendOptions): Promise<void> {
  const { mailer, from, subject, template, store, ...place } = options;
  // Any text has the type `Email`, and one with two addresses would send the link of one to the other.
  const to = validate<Email>(email);
  const url = await linksOf(store).begin(ctx, to, place);
  await mailer.send({ from, to, subject, ...await render(template, { url }) });
}

/**
 * Who asked for the link of `token`. It is `null` for a link that was used, that is old or of another browser.
 * @example
 * ```ts
 * async function enter(ctx: SessionContext, token: string): Promise<string> {
 *   const opened = await magicLink.verify(ctx, token);
 *   return opened === null ? "/sign-in" : opened.redirectTo ?? "/";
 * }
 * ```
 */
export async function verify(ctx: SessionContext, token: string, options?: StoreOptions): Promise<
  Opened | null
> {
  return await linksOf(options?.store).verify(ctx, token);
}
