// The provenance, the signature and trusted publishing. GitHub is a key pair of the test.
import { Bytes } from "rt:bytes";
import { sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { sql, transaction } from "rt:sql";
import { expect, test } from "rt:test";
import { Timestamp } from "rt:time";
import { validate } from "rt:validate";

import { workflowStatement } from "../src/lib/provenance.ts";
import { checksumOf, type Envelope, preAuthentication } from "../src/lib/seal.ts";
import { enrol, maySign } from "../src/server/keys.ts";
import { archive } from "./support/engine.ts";
import {
  KEY,
  type Manifest,
  manifest,
  publisher,
  type Registry,
  withRegistry,
} from "./support/registry.ts";

const DATES = "/api/v1/packages/acme/dates";
const EXCHANGE = "urn:ietf:params:oauth:grant-type:token-exchange";
const JWT = "urn:ietf:params:oauth:token-type:jwt";
const ALGORITHM = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" };
const PUBLISHER = { repository: "acme/dates", workflow: "release.yml" };
const IDENTITY = {
  repository: "acme/dates",
  repository_owner_id: "17",
  repository_id: "99",
  sha: "0123456789abcdef0123456789abcdef01234567",
  ref: "refs/tags/v1.1.0",
  workflow_ref: "acme/dates/.github/workflows/release.yml@refs/tags/v1.1.0",
  run_id: "1000",
  run_attempt: "1",
  event_name: "push",
  runner_environment: "github-hosted",
};

const CLAIMS = {
  iss: "https://token.actions.githubusercontent.com",
  aud: "https://registry.test",
  ...IDENTITY,
};
/** For how many seconds a token of GitHub is good. */
const LIFE = 300;

/** The keys of GitHub. They are one pair in the whole process, since the registry keeps them for an hour. */
let made: Promise<CryptoKeyPair> | undefined = undefined;

/** GitHub, for the registry: its keys are those of a server of the test. */
class GitHub {
  readonly #keys: CryptoKeyPair;

  private constructor(keys: CryptoKeyPair) {
    this.#keys = keys;
  }

  static async open(registry: Registry): Promise<GitHub> {
    const options = {
      ...ALGORITHM,
      modulusLength: 2048,
      publicExponent: new Uint8Array([1, 0, 1]),
    };
    made ??= crypto.subtle.generateKey(options, true, ["sign", "verify"]);
    const keys = await made;
    const { n = "", e = "" } = await crypto.subtle.exportKey("jwk", keys.publicKey);
    const key = { kty: "RSA", kid: "github-1", use: "sig", alg: "RS256", n, e };
    registry.engine.jwks = JSON.stringify({ keys: [key] });
    return new GitHub(keys);
  }

  async token(claims: typeof CLAIMS = CLAIMS, life = LIFE): Promise<string> {
    const now = Math.floor(Date.now() / 1000);
    const all = { ...claims, iat: now, exp: now + life };
    const part = (value: object): string => Bytes.from(JSON.stringify(value)).toBase64(true);
    const text = `${part({ alg: "RS256", kid: "github-1", typ: "JWT" })}.${part(all)}`;
    const { privateKey } = this.#keys;
    const signature = await crypto.subtle.sign(
      ALGORITHM,
      privateKey,
      new TextEncoder().encode(text),
    );
    return `${text}.${Bytes.from(signature).toBase64(true)}`;
  }
}

async function exchanged(registry: Registry, token: string, name = "@acme/dates"): Promise<string> {
  const answer = await registry.form("/api/v1/oidc/token", [
    ["grant_type", EXCHANGE],
    ["subject_token", token],
    ["subject_token_type", JWT],
    ["resource", name],
  ]);
  return `${answer.status} ${await answer.text()}`;
}

function tokenIn(answer: string): string {
  return /"access_token":"([^"]+)"/.exec(answer)?.[1] ?? "";
}

/** The first version of the package, which names its workflow. */
function trusting(): Manifest {
  return manifest("1.0.0", "Reads the days", PUBLISHER);
}

/** The statements of a version, each with its signature checked. */
async function statements(registry: Registry, version: string): Promise<string[]> {
  const answer = await registry.ask("GET", `${DATES}/${version}/attestations`);
  const { attestations } = validate<{ attestations: Envelope[] }>(JSON.parse(await answer.text()));
  return attestations.map(({ payload, payloadType, signatures: [signature] }) => {
    const bytes = base64.decode(payload);
    const covered = preAuthentication(payloadType, bytes);
    const isSigned = sign.ed25519.verify(
      KEY.publicKey,
      covered,
      base64.decode(signature?.sig ?? ""),
    );
    return isSigned ? bytes.toText() : "not signed";
  });
}

test("a workflow publishes a version that says where it was built", async () => {
  await withRegistry(async (registry) => {
    const github = await GitHub.open(registry);
    const { token: person } = await publisher("acme");
    await registry.publish(person, trusting());
    expect((await statements(registry, "1.0.0")).join("")).toContain('"builder":{"id":"local"}');

    const given = await exchanged(registry, await github.token());
    expect(given).toContain('"expires_in":900');
    const token = tokenIn(given);
    const next = manifest("1.1.0");
    expect((await registry.publish(token, next)).status).toBe(202);
    const listed = await registry.text(DATES);
    expect(listed).toContain('"provenance":"verified"');
    const [statement = ""] = await statements(registry, "1.1.0");
    expect(statement).toContain(IDENTITY.sha);
    expect(statement).toContain("https://github.com/acme/dates/actions/runs/1000/attempts/1");
    expect(statement).toContain(checksumOf(Bytes.from(archive(next))).slice("sha256:".length));

    const page = await registry.text("/@acme/dates");
    expect(page).toContain(`https://github.com/acme/dates/commit/${IDENTITY.sha}`);
    expect(page).toContain("https://github.com/acme/dates/actions/runs/1000/attempts/1");
    expect(page).toContain("checked its identity");

    // The token is of one package, and does nothing else.
    const other = manifest();
    other.name = "@acme/zones";
    expect((await registry.publish(token, other)).status).toBe(403);
    const headers: [string, string][] = [["authorization", `Bearer ${token}`]];
    const yank = await registry.send("PUT", `${DATES}/1.0.0/yanked`, { yanked: true }, headers);
    expect(yank.status).toBe(403);
  });
});

test("a workflow adds its own statement to what it published", async () => {
  await withRegistry(async (registry) => {
    const github = await GitHub.open(registry);
    const { token: person } = await publisher("acme");
    await registry.publish(person, trusting());
    const token = tokenIn(await exchanged(registry, await github.token()));
    const next = manifest("1.1.0");
    await registry.publish(token, next);
    const checksum = checksumOf(Bytes.from(archive(next)));
    const subject = { name: "@acme/dates", version: "1.1.0", checksum };
    const statement = workflowStatement(subject, IDENTITY, "2026-12-29T10:00:00Z");
    const attest = async (who: string, version: string, body: string): Promise<number> => {
      const headers: [string, string][] = [
        ["authorization", `Bearer ${who}`],
        ["content-type", "application/vnd.in-toto+json"],
      ];
      const path = `${DATES}/${version}/attestations`;
      return (await registry.ask("POST", path, { headers, body })).status;
    };
    expect(await attest(token, "1.1.0", statement)).toBe(201);
    expect((await statements(registry, "1.1.0")).at(1)).toBe(statement);
    expect(await attest(person, "1.1.0", statement)).toBe(403);
    expect(await attest(token, "1.0.0", statement)).toBe(403);
    expect(await attest(token, "1.1.0", statement.replace(IDENTITY.sha, "f".repeat(40)))).toBe(422);
    expect(await attest(token, "1.1.0", "{")).toBe(400);
    const again = tokenIn(
      await exchanged(registry, await github.token({ ...CLAIMS, run_id: "1001" })),
    );
    expect(await attest(again, "1.1.0", statement)).toBe(403);
  });
});

test("only the workflow of the package gets a token", async () => {
  await withRegistry(async (registry) => {
    const github = await GitHub.open(registry);
    const { token } = await publisher("acme");
    expect(await exchanged(registry, await github.token())).toContain('"error":"invalid_target"');
    await registry.publish(token, trusting());
    const wrong: [typeof CLAIMS, string][] = [
      [{ ...CLAIMS, repository: "eve/dates" }, "invalid_target"],
      [
        { ...CLAIMS, workflow_ref: "acme/dates/.github/workflows/test.yml@refs/heads/main" },
        "invalid_target",
      ],
      [{ ...CLAIMS, event_name: "pull_request" }, "invalid_target"],
      [{ ...CLAIMS, aud: "https://other.test" }, "invalid_request"],
      [{ ...CLAIMS, iss: "https://eve.test" }, "invalid_request"],
    ];
    const answers = wrong.map(async ([claims, error]) => ({
      error,
      answer: await exchanged(registry, await github.token(claims)),
    }));
    for (const { error, answer } of await Promise.all(answers)) {
      expect(answer).toContain(`400 {"error":"${error}"`);
    }
    expect(await exchanged(registry, "a.b.c")).toContain("invalid_request");
    const old = await github.token(CLAIMS, -LIFE);
    expect(await exchanged(registry, old)).toContain("invalid_request");

    // Who takes the name of the repository later is somebody else.
    expect(await exchanged(registry, await github.token())).toContain("200 ");
    const taken = await exchanged(
      registry,
      await github.token({ ...CLAIMS, repository_owner_id: "18" }),
    );
    expect(taken).toContain("another owner");
    // The next version of a person says that no workflow publishes the package.
    await registry.publish(token, manifest("1.0.1"));
    expect(await exchanged(registry, await github.token())).toContain("invalid_target");
  });
});

test("the key before ends when there is a new one, and stays in the list", async () => {
  await withRegistry(async (registry) => {
    const old = `ed25519:${"0".repeat(32)}`;
    await sql`
      insert into signing_keys (id, public_key, valid_from)
      values (${old}, 'b2xk', '2026-01-01T00:00:00Z')
    `.exec();
    // The key of the settings is there since the start, so nothing changes.
    await enrol();
    expect((await registry.text("/.well-known/rt-registry-keys")).includes('"until"')).toBe(false);

    // As if this were the first start with the key of the settings.
    await sql`alter table signing_keys disable trigger signing_keys_stay`.exec();
    await sql`delete from signing_keys where id <> ${old}`.exec();
    await sql`alter table signing_keys enable trigger signing_keys_stay`.exec();
    const now = Timestamp.parse("2026-12-29T10:00:00Z");
    await enrol(now);
    const keys = await registry.text("/.well-known/rt-registry-keys");
    const current = base64.encode(KEY.publicKey);
    expect(keys).toBe(
      `200 {"keys":[{"key":"${current}","from":"2026-12-29T10:00:00Z"},` +
        '{"key":"b2xk","from":"2026-01-01T00:00:00Z","until":"2026-12-29T11:00:00Z"}]}',
    );
    expect(await transaction((tx) => maySign(tx, now))).toBe(true);
    expect(await transaction((tx) => maySign(tx, Timestamp.parse("2026-12-29T09:59:59Z")))).toBe(
      false,
    );
  });
});

test("a registry whose key has ended publishes nothing", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await sql`
      update signing_keys set valid_from = '2026-01-01T00:00:00Z', valid_until = '2026-01-02T00:00:00Z'
    `.exec();
    const answer = await registry.publish(token, manifest());
    expect(answer.status).toBe(503);
    expect(answer.headers.get("retry-after")).toBe("30");
    expect((await registry.ask("GET", DATES)).status).toBe(404);
  });
});
