// Trusted publishing (061 FR-012): GitHub says with a signed token which workflow runs, and that workflow gets a token which
// publishes one package for some minutes.
import { jwks, jwt, JwtError } from "rt:auth";
import { transaction } from "rt:sql";

import { settings } from "../config.ts";
import { fullName, partsOf } from "../lib/names.ts";
import { refusal, type WorkflowIdentity } from "../lib/provenance.ts";
import "./database.ts";
import { grantWorkflow } from "./tokens.ts";

type ExchangeError = "invalid_target" | "invalid_request";

/** What the exchange gives: a token, or the error of RFC 8693 with its reason. */
type Exchange = { readonly token: string } | {
    readonly error: ExchangeError;
    readonly why: string;
  };

interface PublisherRow {
  package: i64;
  repository: string;
  workflow: string;
  owner_id: string | null;
}

const ISSUER = "https://token.actions.githubusercontent.com";
const ALGORITHMS = ["RS256"];

const keys = jwks.remote(`${ISSUER}/.well-known/jwks`);

/** Who a token of GitHub says that runs; null for one that GitHub did not sign for this registry. */
async function identified(token: string): Promise<WorkflowIdentity | null> {
  try {
    const audience = new URL(settings().address).origin;
    const options = { issuer: ISSUER, audience, algorithms: ALGORITHMS };
    const claims = await jwt.verify<WorkflowIdentity>(token, keys, options);
    // Only these claims are kept: the others say things of a repository that may be private.
    return {
      repository: claims.repository,
      repository_owner_id: claims.repository_owner_id,
      repository_id: claims.repository_id,
      sha: claims.sha,
      ref: claims.ref,
      workflow_ref: claims.workflow_ref,
      run_id: claims.run_id,
      run_attempt: claims.run_attempt,
      event_name: claims.event_name,
      runner_environment: claims.runner_environment,
    };
  } catch (error) {
    if (error instanceof JwtError) {
      return null;
    }
    throw error;
  }
}

/** Changes the identity of a workflow for a token that publishes the package `name`. */
export async function exchange(token: string, name: string): Promise<Exchange> {
  const identity = await identified(token);
  if (identity === null) {
    return {
      error: "invalid_request",
      why: "the identity token is not one that GitHub signed for this registry",
    };
  }
  const { scope, name: own } = partsOf(name) ?? { scope: "", name: "" };
  return await transaction(async (tx) => {
    const row = await tx.sql<PublisherRow>`
      select w.package, w.repository, w.workflow, w.owner_id
      from publishers w join packages p on p.id = w.package
      where p.scope = ${scope} and p.name = ${own} for update of w
    `.maybeOne();
    if (row === undefined) {
      const none =
        `no workflow publishes \`${name}\`: the last version that a person published has no ` +
        "`[publishing] github`";
      return { error: "invalid_target", why: none };
    }
    const { repository, workflow, owner_id } = row;
    const why = refusal(identity, { repository, workflow, ownerId: owner_id });
    if (why !== null) {
      return { error: "invalid_target", why: `\`${fullName(scope, own)}\`: ${why}` };
    }
    // From the first use on, somebody who takes the name of an account that was closed is not the publisher.
    await tx.sql`
      update publishers set owner_id = ${identity.repository_owner_id}
      where package = ${row.package} and owner_id is null
    `.exec();
    return { token: await grantWorkflow(tx, row.package, identity) };
  });
}
