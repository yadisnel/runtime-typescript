// The passkeys of an account: how they are added, what they open and when they go.
import { totp } from "rt:auth";
import { base32 } from "rt:encoding";
import { sql } from "rt:sql";
import { expect, mockClock, test } from "rt:test";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import {
  addPasskey,
  askForPasskey,
  askNewPasskey,
  showPasskey,
} from "../src/server/passkeys.server.ts";
import { begin, check } from "../src/server/second_factor.ts";
import { dropPasskey } from "../src/server/web.server.ts";
import { Authenticator } from "./support/authenticator.ts";
import { person, publisher, type Registry, withRegistry } from "./support/registry.ts";
import { type Page, Visitor } from "./support/visitor.ts";

const PAGE = "/account";
const OTHER_SITE = "registry.example";
/** What the page says to who has no session. */
const SIGNED_OUT = "Continue with GitHub";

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

async function labels(): Promise<string[]> {
  const rows = await sql<{ label: string }>`select label from passkeys order by label`;
  return rows.map(({ label }) => label);
}

/** An account with a passkey, and the browser where it was made. */
async function withPasskey(registry: Registry, device: Authenticator): Promise<
  { account: string; owner: Visitor }
> {
  const account = await person("ann@example.com");
  const owner = await opened(registry, account);
  expect((await add(owner, device, "Laptop")).status).toBe(204);
  return { account, owner };
}

test("an answer opens an account once, also with the cookies of before", async () => {
  await withRegistry(async (registry) => {
    // Without a count of its signatures, only the challenge says that an answer is an old one.
    const device = new Authenticator({ isCounting: false });
    const { account } = await withPasskey(registry, device);
    const visitor = await opened(registry, account);
    const challenge = challengeOf(await visitor.call(askForPasskey.url, null));
    const thief = visitor.copy();
    const given = { answer: device.authenticate(challenge), page: "/device" };
    expect((await visitor.call(showPasskey.url, given)).status).toBe(204);

    const again = await thief.call(showPasskey.url, given);
    expect(again.path).toBe(PAGE);
    expect((await thief.open(PAGE)).text.includes("You have no scopes yet")).toBe(false);
  });
});

test("a wrong answer spends its challenge", async () => {
  await withRegistry(async (registry) => {
    const device = new Authenticator();
    const { account } = await withPasskey(registry, device);
    const visitor = await opened(registry, account);
    const challenge = challengeOf(await visitor.call(askForPasskey.url, null));
    const before = visitor.copy();
    const wrong = { answer: new Authenticator().authenticate(challenge), page: PAGE };
    expect((await visitor.call(showPasskey.url, wrong)).status).toBe(422);
    const right = { answer: device.authenticate(challenge), page: PAGE };
    expect((await before.call(showPasskey.url, right)).status).toBe(422);
  });
});

test("a challenge of a new passkey makes one", async () => {
  await withRegistry(async (registry) => {
    const { owner } = await withPasskey(registry, new Authenticator());
    const challenge = challengeOf(await owner.call(askNewPasskey.url, null));
    const before = owner.copy();
    const send = async (visitor: Visitor, label: string): Promise<number> => {
      const answer = new Authenticator().register(challenge);
      return (await visitor.call(addPasskey.url, { answer, label, page: PAGE })).status;
    };
    expect(await send(owner, "Phone")).toBe(204);
    expect(await send(before, "Theirs")).toBe(422);
    expect(await labels()).toEqual(["Laptop", "Phone"]);
  });
});

test("nobody answers a challenge after five minutes", async () => {
  await withRegistry(async (registry) => {
    const clock = mockClock();
    const device = new Authenticator();
    const { account, owner } = await withPasskey(registry, device);
    const visitor = await opened(registry, account);
    const shown = challengeOf(await visitor.call(askForPasskey.url, null));
    const made = challengeOf(await owner.call(askNewPasskey.url, null));
    await clock.advance(Duration.seconds(301));
    const late = { answer: device.authenticate(shown), page: PAGE };
    expect((await visitor.call(showPasskey.url, late)).status).toBe(422);
    const answer = new Authenticator().register(made);
    const sent = await owner.call(addPasskey.url, { answer, label: "Late", page: PAGE });
    expect(sent.status).toBe(422);
    expect(await labels()).toEqual(["Laptop"]);
  });
});

test("a challenge is of the session and of the use that it was asked for", async () => {
  await withRegistry(async (registry) => {
    const device = new Authenticator();
    const { account, owner } = await withPasskey(registry, device);
    const visitor = await opened(registry, account);
    const challenge = challengeOf(await visitor.call(askForPasskey.url, null));
    // The same browser, and so the cookie of the challenge, with another session of the same person.
    await visitor.signIn(account, false);
    const answer = device.authenticate(challenge);
    expect((await visitor.call(showPasskey.url, { answer, page: PAGE })).status).toBe(422);

    const shown = challengeOf(await owner.call(askForPasskey.url, null));
    const made = new Authenticator().register(shown);
    const sent = await owner.call(addPasskey.url, { answer: made, label: "Mixed", page: PAGE });
    expect(sent.status).toBe(422);
    expect(await labels()).toEqual(["Laptop"]);
  });
});

test("the passkeys are of the site of the settings, whatever host a request says", async () => {
  await withRegistry(async (registry) => {
    const { owner } = await withPasskey(registry, new Authenticator());
    const other = `https://${OTHER_SITE}`;
    const asked = await owner.call(askNewPasskey.url, null, other);
    const { rp, challenge } = validate<{ rp: { id: string }; challenge: string }>(
      JSON.parse(asked.text),
    );
    expect(rp.id).toBe("registry.test");
    const answer = new Authenticator({ site: OTHER_SITE }).register(challenge);
    const sent = await owner.call(addPasskey.url, { answer, label: "Fake", page: PAGE }, other);
    expect(sent.status).toBe(422);

    const shown = await owner.call(askForPasskey.url, null, other);
    expect(validate<{ rpId: string }>(JSON.parse(shown.text)).rpId).toBe("registry.test");
    expect(await labels()).toEqual(["Laptop"]);
  });
});

test("a copy of a passkey that has signed as many times opens nothing", async () => {
  await withRegistry(async (registry) => {
    const device = new Authenticator();
    const { account, owner } = await withPasskey(registry, device);
    const count = async (): Promise<string> => {
      const row = await sql<{ count: string }>`
      select sign_count::text as count from passkeys where label = 'Laptop'
    `.one();
      return row.count;
    };
    expect(await count()).toBe("1");
    device.count = 6;
    expect((await show(owner, device)).status).toBe(204);
    expect(await count()).toBe("7");
    // The same count as the last time is that of a copy.
    device.count = 6;
    expect((await show(owner, device)).status).toBe(422);
    expect(await count()).toBe("7");

    const silent = new Authenticator({ isCounting: false });
    expect((await add(owner, silent, "Phone")).status).toBe(204);
    expect((await show(await opened(registry, account), silent)).status).toBe(204);
    expect((await show(await opened(registry, account), silent)).status).toBe(204);
  });
});

test("a session asks ten times in five minutes at most", async () => {
  await withRegistry(async (registry) => {
    const clock = mockClock();
    const device = new Authenticator();
    const { account } = await withPasskey(registry, device);
    const visitor = await opened(registry, account);
    const asked = await Promise.all(
      Array.from({ length: 12 }, () => visitor.call(askForPasskey.url, null)),
    );
    expect(asked.filter(({ status }) => status === 200).length).toBe(10);
    const refused = asked.filter(({ status }) => status === 429);
    expect(refused.length).toBe(2);
    expect(refused.every(({ text }) => text.includes("You have tried too many times"))).toBe(true);
    // Who has another session of the account does not wait for it.
    expect((await show(await opened(registry, account), device)).status).toBe(204);
    await clock.advance(Duration.seconds(301));
    expect((await show(visitor, device)).status).toBe(204);
  });
});

test("a token of the API neither adds nor takes out a second factor", async () => {
  await withRegistry(async (registry) => {
    const { account, token } = await publisher("acme");
    await add(await opened(registry, account), new Authenticator(), "Laptop");
    await add(await opened(registry, account, true), new Authenticator(), "Phone");
    const [{ id } = { id: "" }] = await sql<{ id: string }>`select id from passkeys`;
    const robot = new Visitor(registry);
    const bearer: [string, string][] = [["authorization", `Bearer ${token}`]];
    const answer = new Authenticator().register("challenge");
    const calls: [string, object | null][] = [
      [askNewPasskey.url, null],
      [addPasskey.url, { answer, label: "Theirs", page: PAGE }],
      [askForPasskey.url, null],
      [dropPasskey.url, { passkey: id }],
    ];
    const sent = await Promise.all(
      calls.map(([url, input]) => robot.call(url, input, undefined, bearer)),
    );
    expect(sent.map(({ status, path }) => `${status} ${path}`)).toEqual(
      calls.map(() => `204 ${PAGE}`),
    );
    expect(await labels()).toEqual(["Laptop", "Phone"]);
  });
});

test("who takes a session that has not just shown its second factor changes none", async () => {
  await withRegistry(async (registry) => {
    const clock = mockClock();
    const device = new Authenticator();
    const { owner } = await withPasskey(registry, device);
    await add(owner, new Authenticator(), "Phone");
    const mine = challengeOf(await owner.call(askNewPasskey.url, null));
    const page = await owner.open(PAGE);
    await clock.advance(Duration.minutes(11));

    const thief = owner.copy();
    expect((await thief.call(askNewPasskey.url, null)).status).toBe(403);
    const answer = new Authenticator().register(mine);
    const sent = await thief.call(addPasskey.url, { answer, label: "Theirs", page: PAGE });
    expect(sent.status).toBe(403);
    has(await thief.send(page, "Remove the passkey"), "To add or remove a passkey");
    expect(await labels()).toEqual(["Laptop", "Phone"]);

    // The page still opens, and asks for the second factor in the part of the passkeys.
    const old = await owner.open(PAGE);
    has(old, "You have no scopes yet", "To add or remove a passkey", "Use a passkey");
    expect(old.text.includes("Remove the passkey")).toBe(false);
    expect((await show(owner, device)).status).toBe(204);
    expect((await add(owner, new Authenticator(), "Tablet")).status).toBe(204);
    // Who had the session of before has none.
    has(await thief.open(PAGE), SIGNED_OUT);
    expect(await labels()).toEqual(["Laptop", "Phone", "Tablet"]);
  });
});

test("a session that has ended opens nothing, also for who kept its cookies", async () => {
  await withRegistry(async (registry) => {
    const { owner } = await withPasskey(registry, new Authenticator());
    const kept = owner.copy();
    has(await kept.open(PAGE), "Laptop");
    await owner.send(await owner.open(PAGE), "Sign out");
    has(await kept.open(PAGE), SIGNED_OUT);
    const sent = await kept.call(askNewPasskey.url, null);
    expect(`${sent.status} ${sent.path}`).toBe(`204 ${PAGE}`);
  });
});
