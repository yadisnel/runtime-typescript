// Who is signed in on the web (061 FR-009, FR-012). What changes a scope, a token or an advisory needs a second factor.
import {
  oauth,
  OAuthClient,
  type OAuthProfile,
  session,
  type SessionContext,
  type SessionManager,
} from "rt:auth";
import { random } from "rt:crypto";
import { httpClient } from "rt:http";
import { i64 } from "rt:num";
import { sql, transaction } from "rt:sql";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import { settings } from "../config.ts";
import "./database.ts";
import { forbidden, unknownCaller } from "./problems.ts";

interface Account {
  id: string;
  name: string;
  is_admin: boolean;
}

/** Who has a session. */
export interface Visitor extends Account {
  /** Whether they showed their second factor not long ago. */
  isProved: boolean;
}

interface SessionData {
  userId: string;
  /** When the person showed their second factor, in milliseconds; null while they have not. */
  provedAt: number | null;
}

const SESSION = Duration.days(7);
/** How long a second factor is good for what changes something. */
const PROOF = Duration.hours(12);

let manager: SessionManager<SessionData> | undefined;

/** The sessions, sealed with the secret of the settings, which every replica has. */
function sessions(): SessionManager<SessionData> {
  manager ??= session<SessionData>({ secret: settings().secret, ttl: SESSION });
  return manager;
}

interface GitHubEmail {
  email: string;
  primary: boolean;
  verified: boolean;
}

const api = httpClient({ baseUrl: "https://api.github.com", timeout: Duration.seconds(10) });

let github: OAuthClient | undefined;

/** The sign-in with GitHub. */
export function githubClient(): OAuthClient {
  const { address, github: { clientId, clientSecret } } = settings();
  github ??= oauth.client({
    provider: "github",
    clientId,
    clientSecret,
    redirectUri: new URL("/account/github/callback", address).href,
  });
  return github;
}

/** The main address of the person of a token, when GitHub has verified it. The profile has only the public one. */
export async function verifiedEmail(token: string): Promise<string | null> {
  const answer = await api.get("/user/emails", {
    headers: [
      ["accept", "application/vnd.github+json"],
      ["authorization", `Bearer ${token}`],
      ["user-agent", "rt-registry"],
    ],
  });
  if (!answer.ok) {
    throw new Error(`GitHub does not say the addresses of a person: ${answer.status}`);
  }
  const all = validate<GitHubEmail[]>(JSON.parse(await answer.text()));
  return all.find(({ primary, verified }) => primary && verified)?.email.toLowerCase() ?? null;
}

/** The account of a person of GitHub, which is made with their first sign-in. The address is one that GitHub verified. */
export async function accountOf({ id, login, name }: OAuthProfile, email: string | null): Promise<
  string
> {
  const shown = name ?? login ?? id;
  const github = i64.parse(id);
  return await transaction(async (tx) => {
    // An address is of who has it now.
    await tx.sql`
      update accounts set email = null where email = ${email} and github_id <> ${github}
    `.exec();
    // The account that somebody made with a link is that of their GitHub too, unless this one has its own.
    await tx.sql`
      update accounts set github_id = ${github}
      where email = ${email} and github_id is null
        and not exists (select 1 from accounts where github_id = ${github})
    `.exec();
    const row = await tx.sql<{ id: string }>`
      insert into accounts (id, name, email, github_id)
      values (${random.uuid()}::text::uuid, ${shown}, ${email}, ${github})
      on conflict (github_id) do update set name = excluded.name,
        email = case
          when excluded.email is null
            or exists (select 1 from accounts o where o.email = excluded.email and o.id <> accounts.id)
          then accounts.email
          else excluded.email
        end
      returning id::text as id
    `.one();
    return row.id;
  });
}

/** The account of who opened a link that went to `email`, which is made with their first sign-in. */
export async function accountOfEmail(email: string): Promise<string> {
  const address = email.toLowerCase();
  const row = await sql<{ id: string }>`
    insert into accounts (id, name, email)
    values (${random.uuid()}::text::uuid, ${address}, ${address})
    on conflict (email) do update set email = excluded.email
    returning id::text as id
  `.one();
  return row.id;
}

/** The pages that ask somebody to sign in, and to show their second factor. */
export type Gated = "/account" | "/device";

const DEVICE: Gated = "/device";
const RETURN = "__Host-return";

/** Notes the page that somebody goes back to after GitHub. */
export function returnTo(ctx: SessionContext, page: Gated): void {
  ctx.cookies.set(RETURN, page.slice(1));
}

/** The page that somebody left to sign in. The cookie only chooses one of ours. */
export function returnPage(ctx: SessionContext): Gated {
  const isDevice = ctx.cookies.get(RETURN) === DEVICE.slice(1);
  ctx.cookies.delete(RETURN);
  return isDevice ? DEVICE : "/account";
}

/** Signs somebody in. The second factor comes later. */
export async function signIn(ctx: SessionContext, account: string): Promise<void> {
  await sessions().write(ctx, { userId: account, provedAt: null });
  await sessions().regenerate(ctx);
}

export async function signOut(ctx: SessionContext): Promise<void> {
  await sessions().destroy(ctx);
}

/** Notes that the person of a session has just shown their second factor. */
export async function prove(ctx: SessionContext): Promise<void> {
  const data = await sessions().read(ctx);
  if (data === null) {
    throw unknownCaller("sign in first");
  }
  await sessions().write(ctx, { ...data, provedAt: Date.now() });
  await sessions().regenerate(ctx);
}

/** The person of a session; null when nobody is signed in. */
export async function visitor(ctx: SessionContext): Promise<Visitor | null> {
  const data = await sessions().read(ctx);
  if (data === null) {
    return null;
  }
  const account = await sql<Account>`
    select id::text as id, name, is_admin from accounts where id = ${data.userId}::text::uuid
  `.maybeOne();
  if (account === undefined) {
    return null;
  }
  const { provedAt } = data;
  const isProved = provedAt !== null && Date.now() - provedAt <= PROOF.totalMillis();
  return { ...account, isProved };
}

/** The person of a session who has shown their second factor. */
export async function proved(ctx: SessionContext): Promise<Account> {
  const account = await visitor(ctx);
  if (account === null) {
    throw unknownCaller("sign in first");
  }
  if (!account.isProved) {
    throw forbidden("this needs your second factor");
  }
  return account;
}

/** The administrator of a session. */
export async function administrator(ctx: SessionContext): Promise<Account> {
  const account = await proved(ctx);
  if (!account.is_admin) {
    throw forbidden("only an administrator of the registry writes advisories");
  }
  return account;
}
