import { totp } from "rt:auth";
import { base32 } from "rt:encoding";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";
import { validate } from "rt:validate";

import { accountOf, accountOfEmail, verifiedEmail } from "../src/server/accounts.ts";
import { allow, deny, isWaiting } from "../src/server/devices.ts";
import { removeMember, scopesOf, setMember } from "../src/server/scopes.ts";
import { begin, check, isConfirmed } from "../src/server/second_factor.ts";
import {
  manifest,
  person,
  publisher,
  type Registry,
  session,
  withRegistry,
} from "./support/registry.ts";

interface Started {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
}

const DEVICE = "urn:ietf:params:oauth:grant-type:device_code";

async function started(registry: Registry): Promise<Started> {
  const answer = await registry.form("/api/v1/device/code", [["client_id", "rt"]]);
  expect(answer.status).toBe(200);
  return validate<Started>(JSON.parse(await answer.text()));
}

async function redeemed(registry: Registry, code: string): Promise<string> {
  const answer = await registry.form("/api/v1/device/token", [
    ["grant_type", DEVICE],
    ["device_code", code],
    ["client_id", "rt"],
  ]);
  return `${answer.status} ${await answer.text()}`;
}

/** What an action of the server refuses with; empty when it does not. */
async function refusal(work: Promise<unknown>): Promise<string> {
  try {
    await work;
    return "";
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
}

test("a person allows a machine, which gets one token", async () => {
  await withRegistry(async (registry) => {
    const { account } = await publisher("acme");
    const { device_code, user_code, verification_uri } = await started(registry);
    expect(verification_uri).toBe("https://registry.test/device");
    expect(/^[B-DF-HJ-NP-TV-XZ]{4}-[B-DF-HJ-NP-TV-XZ]{4}$/.test(user_code)).toBe(true);
    expect(await redeemed(registry, device_code)).toBe('400 {"error":"authorization_pending"}');
    expect(await redeemed(registry, device_code)).toBe('400 {"error":"slow_down"}');

    // However the person writes it.
    const written = user_code.toLowerCase().replace("-", " ");
    expect(await isWaiting(written)).toBe(true);
    await allow(written, { account, scope: "acme", actions: ["publish"], days: 7 });
    expect(await isWaiting(written)).toBe(false);
    const given = await redeemed(registry, device_code);
    const [, token = ""] = /"access_token":"(rtr_[^"]+)"/.exec(given) ?? [];
    expect(given.startsWith("200 ")).toBe(true);
    expect(await redeemed(registry, device_code)).toBe('400 {"error":"invalid_grant"}');

    expect((await registry.publish(token, manifest())).status).toBe(202);
    const headers: [string, string][] = [["authorization", `Bearer ${token}`]];
    expect((await registry.ask("DELETE", "/api/v1/tokens/current", { headers })).status).toBe(204);
    expect((await registry.ask("DELETE", "/api/v1/tokens/current", { headers })).status).toBe(401);
    expect((await registry.publish(token, manifest("1.0.1"))).status).toBe(401);
  });
});

test("a code that is refused or old gives nothing", async () => {
  await withRegistry(async (registry) => {
    const { account } = await publisher("acme");
    const eve = await person("eve@example.com");
    const first = await started(registry);
    const days: i32 = 7;
    const allowed = { account: eve, scope: "acme", actions: ["publish" as const], days };
    expect(await refusal(allow(first.user_code, allowed))).toContain("you are not in `acme`");
    await deny(first.user_code);
    expect(await redeemed(registry, first.device_code)).toBe('400 {"error":"access_denied"}');
    const second = await started(registry);
    await sql`update device_codes set expires_at = now() - interval '1 second'`.exec();
    expect(await redeemed(registry, second.device_code)).toBe('400 {"error":"expired_token"}');
    const late = allow(second.user_code, { ...allowed, account });
    expect(await refusal(late)).toContain("it has ended");
  });
});

test("the tables have no token that somebody could use", async () => {
  await withRegistry(async () => {
    const { token } = await publisher("acme");
    const rows = await sql<{ row: string }>`select t::text as row from tokens t`;
    expect(rows.length).toBe(1);
    expect(rows.some(({ row }) => row.includes(token))).toBe(false);
  });
});

test("an old token opens nothing", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await sql`
      update tokens set created_at = now() - interval '2 days', expires_at = now() - interval '1 day'
    `.exec();
    expect((await registry.publish(token, manifest())).status).toBe(401);
  });
});

test("a scope is made with a second factor, and no other looks like it", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const make = async (name: string, isProved = true): Promise<number> => {
      const header = await session(account, isProved);
      return (await registry.send("POST", "/api/v1/scopes", { name }, [header])).status;
    };
    const unknown = await registry.send("POST", "/api/v1/scopes", { name: "modern" }, []);
    expect(unknown.status).toBe(401);
    expect(await make("modern", false)).toBe(403);
    expect(await make("modern")).toBe(201);
    expect(await make("modern")).toBe(409);
    expect(await make("mo-dem")).toBe(409);
    expect(await make("rt-tools")).toBe(403);
    expect(await make("Upper")).toBe(422);
    expect(await scopesOf(account)).toEqual([{ scope: "modern", role: "owner" }]);
  });
});

test("the owners of a scope say who is in it, and one always stays", async () => {
  await withRegistry(async (registry) => {
    const { account: owner } = await publisher("acme");
    const bob = await person("bob@example.com");
    expect(await refusal(setMember("acme", bob, "bob@example.com", "owner"))).toContain(
      "only an owner",
    );
    await setMember("acme", owner, "Bob@example.com", "publisher");
    expect(await scopesOf(bob)).toEqual([{ scope: "acme", role: "publisher" }]);
    expect(await refusal(setMember("acme", owner, "nobody@example.com", "owner"))).toContain(
      "nobody",
    );
    expect(await refusal(removeMember("acme", bob, owner))).toContain("only an owner");
    expect(await refusal(removeMember("acme", owner, owner))).toContain("needs an owner");
    const down = setMember("acme", owner, "acme@example.com", "publisher");
    expect(await refusal(down)).toContain("needs an owner");
    await setMember("acme", owner, "bob@example.com", "owner");
    await removeMember("acme", owner, owner);
    expect(await scopesOf(owner)).toEqual([]);
    expect((await registry.ask("GET", "/api/v1/search")).status).toBe(200);
  });
});

test("the code of a second factor is good once", async () => {
  await withRegistry(async () => {
    const account = await person("ann@example.com");
    expect(await check(account, "123456")).toBe("none");
    const uri = await begin(account, "ann@example.com");
    const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
    expect(await isConfirmed(account)).toBe(false);
    const code = totp.generate(secret);
    // Only who has just signed in adds an app.
    expect(await check(account, code)).toBe("none");
    expect(await isConfirmed(account)).toBe(false);
    expect(await check(account, code, true)).toBe("added");
    expect(await isConfirmed(account)).toBe(true);
    expect(await check(account, code)).toBe("wrong");
    expect(await refusal(begin(account, "ann@example.com"))).toContain("has a second factor");
    const rows = await sql<{ secret: string }>`select secret from authenticators`;
    expect(rows.some((row) => uri.includes(row.secret))).toBe(false);
  });
});

test("somebody who tries codes has to stop", async () => {
  await withRegistry(async () => {
    const account = await person("ann@example.com");
    const uri = await begin(account, "ann@example.com");
    const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
    const verdicts = await Promise.all(
      ["a", "b", "c", "d", "e"].map((code) => check(account, code, true)),
    );
    expect(verdicts.every((verdict) => verdict === "wrong")).toBe(true);
    expect(await check(account, totp.generate(secret), true)).toBe("blocked");
    await sql`update authenticators set blocked_until = now() - interval '1 second'`.exec();
    expect(await check(account, totp.generate(secret), true)).toBe("added");
  });
});

test("a person of GitHub is found by the address that GitHub has verified", async () => {
  await withRegistry(async (registry) => {
    const address = async (...all: object[]): Promise<string | null> => {
      registry.engine.emails = JSON.stringify(all);
      return await verifiedEmail("token");
    };
    const main = { email: "Ann@Example.com", primary: true, verified: true };
    const other = { email: "other@example.com", primary: false, verified: true };
    expect(await address(other, main)).toBe("ann@example.com");
    expect(await address(other, { ...main, verified: false })).toBe(null);
    expect(await address()).toBe(null);

    const { account: owner } = await publisher("acme");
    const ann = await accountOf({ id: "7", login: "ann" }, "ann@example.com");
    await setMember("acme", owner, "ann@example.com", "publisher");
    expect(await scopesOf(ann)).toEqual([{ scope: "acme", role: "publisher" }]);
    // The next sign-in is of the same account, whose address stays when GitHub does not say one.
    expect(await accountOf({ id: "7", login: "ann2" }, null)).toBe(ann);
    await setMember("acme", owner, "ann@example.com", "owner");
    // An address that somebody else has now is no longer of the first one.
    const bob = await accountOf({ id: "8", login: "bob" }, "ann@example.com");
    expect(bob === ann).toBe(false);
    await setMember("acme", owner, "ann@example.com", "publisher");
    expect(await scopesOf(bob)).toEqual([{ scope: "acme", role: "publisher" }]);
    expect(await scopesOf(ann)).toEqual([{ scope: "acme", role: "owner" }]);
  });
});

test("GitHub and a link to the same address are one account", async () => {
  await withRegistry(async () => {
    const ann = await accountOfEmail("Ann@example.com");
    expect(await accountOfEmail("ann@example.com")).toBe(ann);
    expect(await accountOf({ id: "7", login: "ann" }, "ann@example.com")).toBe(ann);
    expect(await accountOf({ id: "7", login: "ann" }, null)).toBe(ann);
    expect(await accountOfEmail("ann@example.com")).toBe(ann);

    // Somebody of GitHub who already has an account does not take the one of an address.
    const bob = await accountOfEmail("bob@example.com");
    expect(await accountOf({ id: "7", login: "ann" }, "bob@example.com")).toBe(ann);
    expect(await accountOfEmail("bob@example.com")).toBe(bob);
    expect(await accountOfEmail("ann@example.com")).toBe(ann);
  });
});
