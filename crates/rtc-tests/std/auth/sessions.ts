// `session`: in a sealed cookie and in a store, their rotation, their end and what they refuse.
import { type CookieJar, session, type SessionContext, SessionError, type SessionStore } from "rt:auth";
import type { Duration } from "rt:time";
import { Duration as Time } from "rt:time";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

/** The cookies of a browser. */
class Jar implements CookieJar {
  readonly values = new Map<string, string>();
  written = 0;
  last: Date | undefined;

  get(name: string): string | undefined {
    return this.values.get(name);
  }

  set(name: string, value: string, options: { expires?: Date } = {}): void {
    this.written += 1;
    this.last = options.expires;
    this.values.set(name, value);
  }

  delete(name: string): void {
    this.values.delete(name);
  }
}

class Browser implements SessionContext {
  readonly cookies = new Jar();
}

class Memory implements SessionStore {
  readonly records = new Map<string, string>();

  async load(name: string): Promise<string | null> {
    return this.records.get(name) ?? null;
  }

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    if (ttl.totalMillis() > 0) {
      this.records.set(name, record);
    }
  }

  async renew(name: string, record: string, _ttl: Duration): Promise<boolean> {
    if (!this.records.has(name)) {
      return false;
    }
    this.records.set(name, record);
    return true;
  }

  async remove(name: string): Promise<void> {
    this.records.delete(name);
  }
}

interface User {
  userId: string;
}

const COOKIE = "__Host-session";

async function inCookie(): Promise<void> {
  const sessions = session<User>({ secret: "one secret" });
  const browser = new Browser();
  show("none", await sessions.read(browser));
  await sessions.write(browser, { userId: "7" });
  show("read", (await sessions.read(browser))?.userId);
  const sealed = browser.cookies.get(COOKIE) ?? "";
  show("shows the data", sealed.includes("7}") || sealed.includes("userId"));
  const days = ((browser.cookies.last?.getTime() ?? 0) - Date.now()) / 86_400_000;
  show("days", Math.round(days));
  show("written", browser.cookies.written);
  await sessions.regenerate(browser);
  show("another cookie", browser.cookies.get(COOKIE) !== sealed);
  show("the same user", (await sessions.read(browser))?.userId);
  browser.cookies.set(COOKIE, sealed.slice(0, -4));
  show("changed", await sessions.read(browser));
  browser.cookies.set(COOKIE, sealed);
  show("another secret", await session<User>({ secret: "two" }).read(browser));
  show("another type", await session<{ userId: number }>({ secret: "one secret" }).read(browser));
  await sessions.destroy(browser);
  show("destroyed", browser.cookies.get(COOKIE));
}

async function rotated(): Promise<void> {
  const browser = new Browser();
  await session<User>({ secret: "old" }).write(browser, { userId: "7" });
  const both = session<User>({ secret: ["new", "old"] });
  show("with the old secret", (await both.read(browser))?.userId);
  show("sealed again", browser.cookies.written);
  await both.read(browser);
  show("once", browser.cookies.written);
  show("with the new one", (await session<User>({ secret: "new" }).read(browser))?.userId);
}

async function inStore(): Promise<void> {
  const store = new Memory();
  const sessions = session<User>({ secret: "one secret", store, cookie: "sid" });
  const browser = new Browser();
  await sessions.write(browser, { userId: "7" });
  const thief = new Browser();
  thief.cookies.set("sid", browser.cookies.get("sid") ?? "");
  show("records", store.records.size);
  show("read of the store", (await sessions.read(browser))?.userId);
  await sessions.write(browser, { userId: "8" });
  show("one record", store.records.size);
  await sessions.regenerate(browser);
  show("the old id", await sessions.read(thief));
  show("the new id", (await sessions.read(browser))?.userId);
  await sessions.destroy(browser);
  show("no records", store.records.size);
}

/** A store where another request ends the sessions between the reading of one and what is written after it. */
class Leaving extends Memory {
  isLeaving = false;

  override async load(name: string): Promise<string | null> {
    const record = await super.load(name);
    if (this.isLeaving) {
      await this.remove(name);
    }
    return record;
  }
}

/** A session that has ended does not come back with a request that had read it before. */
async function endedMeanwhile(): Promise<void> {
  const store = new Leaving();
  const sessions = session<User>({ secret: "s", store, ttl: Time.millis(400), rolling: true });
  const browser = new Browser();
  await sessions.write(browser, { userId: "7" });
  const thief = new Browser();
  thief.cookies.set(COOKIE, browser.cookies.get(COOKIE) ?? "");
  pass(250);
  store.isLeaving = true;
  show("ended while it was read", await sessions.read(browser));
  show("its record", store.records.size);
  store.isLeaving = false;
  await sessions.write(browser, { userId: "7" });
  thief.cookies.set(COOKIE, browser.cookies.get(COOKIE) ?? "");
  store.isLeaving = true;
  await sessions.write(browser, { userId: "8" });
  store.isLeaving = false;
  show("ended while it was written", await sessions.read(thief));
  show("a new one", (await sessions.read(browser))?.userId);
  await session<{ userId: number }>({ secret: "s", store }).destroy(browser);
  show("ended with another type", store.records.size);
}

/** Lets the time of the clock go by, which a timer of the test does not do. */
function pass(milliseconds: number): void {
  const until = Date.now() + milliseconds;
  while (Date.now() < until) {
    // Nothing else runs.
  }
}

async function ended(): Promise<void> {
  const browser = new Browser();
  const short = session<User>({ secret: "s", ttl: Time.millis(400), rolling: true });
  await short.write(browser, { userId: "7" });
  await short.read(browser);
  show("not renewed", browser.cookies.written);
  pass(250);
  await short.read(browser);
  show("renewed", browser.cookies.written);
  pass(500);
  show("ended", await short.read(browser));
}

async function large(): Promise<void> {
  const browser = new Browser();
  const large = { userId: "x".repeat(4000) };
  const failed = session<User>({ secret: "s" }).write(browser, large);
  show("large", await failed.then(() => "kept", (error) => error instanceof SessionError ? error.code : "other"));
  await session<User>({ secret: "s", store: new Memory() }).write(browser, large);
  show("large in a store", (browser.cookies.get(COOKIE) ?? "").length < 200);
}

/** Without a secret, the sessions of a program are its own, and no other secret opens them. */
async function ofProgram(): Promise<void> {
  const browser = new Browser();
  await session<User>().write(browser, { userId: "9" });
  show("of the program", (await session<User>({}).read(browser))?.userId);
  show("with a secret", await session<User>({ secret: "s" }).read(browser));
}

export async function run(): Promise<string> {
  await inCookie();
  await rotated();
  await inStore();
  await ended();
  await endedMeanwhile();
  await large();
  await ofProgram();
  return lines.join("\n");
}
