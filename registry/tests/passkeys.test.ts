// The passkeys of an account: how they are added, what they open and when they go.
import { totp } from "rt:auth";
import { base32 } from "rt:encoding";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";
import { validate } from "rt:validate";

import {
  addPasskey,
  askForPasskey,
  askNewPasskey,
  showPasskey,
} from "../src/server/passkeys.server.ts";
import { begin, check } from "../src/server/second_factor.ts";
import { Authenticator } from "./support/authenticator.ts";
import { person, type Registry, withRegistry } from "./support/registry.ts";
import { type Page, Visitor } from "./support/visitor.ts";

const PAGE = "/account";

function has(page: Page, ...texts: string[]): void {
  for (const text of texts) {
    expect(page.text).toContain(text);
  }
}

/** Somebody with the page of their account open. */
async function opened(registry: Registry, account: string, isProved = false): Promise<Visitor> {
  const visitor = new Visitor(registry);
  await visitor.signIn(account, isProved);
  await visitor.open(PAGE);
  return visitor;
}

/** The challenge that the answer of an action has. */
function challengeOf({ status, text }: Page): string {
  expect(status).toBe(200);
  return validate<{ challenge: string }>(JSON.parse(text)).challenge;
}

/** Adds the passkey of `device`, and gives what the registry answers. */
async function add(visitor: Visitor, device: Authenticator, label: string): Promise<Page> {
  const challenge = challengeOf(await visitor.call(askNewPasskey.url, null));
  const answer = device.register(challenge);
  return await visitor.call(addPasskey.url, { answer, label, page: PAGE });
}

/** Shows the passkey of `device`, and gives what the registry answers. */
async function show(visitor: Visitor, device: Authenticator): Promise<Page> {
  const challenge = challengeOf(await visitor.call(askForPasskey.url, null));
  const answer = device.authenticate(challenge);
  return await visitor.call(showPasskey.url, { answer, page: "/device" });
}

/** Leaves an account with the codes of an app. */
async function withApp(account: string): Promise<void> {
  const uri = await begin(account, "ann@example.com");
  const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
  expect(await check(account, totp.generate(secret))).toBe("right");
}

test("a passkey is the second factor of who has no app", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const visitor = await opened(registry, account);
    has(await visitor.open(PAGE), "Set up two-step verification", "Create a passkey");
    const device = new Authenticator();
    const added = await add(visitor, device, "Laptop");
    expect(`${added.status} ${added.path}`).toBe(`204 ${PAGE}`);
    has(await visitor.open(PAGE), "You have no scopes yet", "Laptop", "Not used yet");

    const later = await opened(registry, account);
    const gate = await later.open(PAGE);
    has(gate, "Two-step verification", "Use a passkey");
    expect(gate.text.includes("Six-digit code")).toBe(false);
    const shown = await show(later, device);
    expect(`${shown.status} ${shown.path}`).toBe("204 /device");
    has(await later.open(PAGE), "You have no scopes yet", "Last used on");
  });
});

test("who has not shown their second factor adds no other", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const early = await opened(registry, account);
    const challenge = challengeOf(await early.call(askNewPasskey.url, null));
    await withApp(account);
    const answer = new Authenticator().register(challenge);
    const sent = await early.call(addPasskey.url, { answer, label: "Theirs", page: PAGE });
    expect(sent.status).toBe(403);
    expect((await early.call(askNewPasskey.url, null)).status).toBe(403);
    expect((await sql`select id from passkeys`).length).toBe(0);

    const owner = await opened(registry, account, true);
    expect((await add(owner, new Authenticator(), "Mine")).status).toBe(204);
    const gate = await early.open(PAGE);
    has(gate, "Use a passkey", "Six-digit code");
  });
});

test("the key of an app that nobody confirmed opens nothing once there is a passkey", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const uri = await begin(account, "ann@example.com");
    const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
    await add(await opened(registry, account), new Authenticator(), "Laptop");
    expect(await check(account, totp.generate(secret))).toBe("none");
  });
});

test("only the passkeys of an account open it, each answer once", async () => {
  await withRegistry(async (registry) => {
    const [ann, bob] = [await person("ann@example.com"), await person("bob@example.com")];
    const [hers, his] = [new Authenticator(), new Authenticator()];
    await add(await opened(registry, ann), hers, "Laptop");
    await add(await opened(registry, bob), his, "Phone");
    expect((await add(await opened(registry, bob, true), hers, "Copy")).status).toBe(409);

    const visitor = await opened(registry, ann);
    const other = await show(visitor, his);
    expect(other.status).toBe(422);
    has(other, "This passkey does not open your account");
    // A copy of the key that has signed fewer times.
    hers.count = 0;
    expect((await show(visitor, hers)).status).toBe(422);
    const challenge = challengeOf(await visitor.call(askForPasskey.url, null));
    const answer = hers.authenticate(challenge);
    expect((await visitor.call(showPasskey.url, { answer, page: PAGE })).status).toBe(204);
    expect((await visitor.call(showPasskey.url, { answer, page: PAGE })).status).toBe(422);

    const nobody = new Visitor(registry);
    await nobody.open(PAGE);
    const sent = await nobody.call(askForPasskey.url, null);
    expect(`${sent.status} ${sent.path}`).toBe(`204 ${PAGE}`);
  });
});

test("somebody takes out a passkey, but not their last second factor", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const visitor = await opened(registry, account);
    await add(visitor, new Authenticator(), "Laptop");
    const last = await visitor.send(await visitor.open(PAGE), "Remove the passkey");
    has(last, "It is your only second factor");
    await add(visitor, new Authenticator(), "Phone");
    const page = await visitor.send(await visitor.open(PAGE), "Remove the passkey");
    expect(page.text.includes("Laptop")).toBe(false);
    has(page, "Phone");
    const rows = await sql<{ label: string }>`select label from passkeys`;
    expect(rows).toEqual([{ label: "Phone" }]);
  });
});
