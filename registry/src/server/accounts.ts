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
import { i64 } from "rt:num";
import { sql } from "rt:sql";
import { Duration } from "rt:time";

import { settings } from "../config.ts";
import "./database.ts";
import { forbidden, unknownCaller } from "./problems.ts";

interface Account {
  id: string;
  name: string;
  is_admin: boolean;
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

/** The account of a person of GitHub, which is made with their first sign-in. */
export async function accountOf({ id, login, name }: OAuthProfile): Promise<string> {
  const shown = name ?? login ?? id;
  const row = await sql<{ id: string }>`
    insert into accounts (id, name, github_id)
    values (${random.uuid()}::text::uuid, ${shown}, ${i64.parse(id)})
    on conflict (github_id) do update set name = excluded.name
    returning id::text as id
  `.one();
  return row.id;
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

/** The person of a session who has shown their second factor. */
export async function proved(ctx: SessionContext): Promise<Account> {
  const data = await sessions().read(ctx);
  const account = data === null ? null : await sql<Account>`
    select id::text as id, name, is_admin from accounts where id = ${data.userId}::text::uuid
  `.maybeOne();
  if (data === null || account === null || account === undefined) {
    throw unknownCaller("sign in first");
  }
  if (data.provedAt === null || Date.now() - data.provedAt > PROOF.totalMillis()) {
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
