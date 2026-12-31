// The sessions of `rt:auth` in a database: SQLite in a file, with its records and their end.
// @std: auth/session
import { type CookieJar, session, type SessionContext } from "rt:auth/session";
import { remove, tempDir } from "rt:fs";
import { sqlite } from "rt:sqlite";
import { Duration } from "rt:time";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

class Jar implements CookieJar {
  readonly values = new Map<string, string>();

  get(name: string): string | undefined {
    return this.values.get(name);
  }

  set(name: string, value: string): void {
    this.values.set(name, value);
  }

  delete(name: string): void {
    this.values.delete(name);
  }
}

class Browser implements SessionContext {
  readonly cookies = new Jar();
}

interface Count {
  readonly count: i64;
}

export async function run(): Promise<string> {
  lines.length = 0;
  const folder = await tempDir();
  const db = sqlite.open(`${folder.path}/data.db`);
  const count = async (): Promise<i64> => (await db.sql<Count>`select count(*) as count from rt_records`.one()).count;
  const sessions = session<{ userId: string }>({ secret: "a secret", store: db });
  const browser = new Browser();
  show("none", await sessions.read(browser));
  await sessions.write(browser, { userId: "7" });
  show("read", (await sessions.read(browser))?.userId);
  await sessions.write(browser, { userId: "8" });
  show("written again", (await sessions.read(browser))?.userId);
  show("records", await count());
  const [text] = await db.sql<{ readonly name: string }>`select name from rt_records`;
  show("the cookie has the name of the record", browser.cookies.get("__Host-session")?.includes(text?.name ?? "-"));
  const before = browser.cookies.get("__Host-session") ?? "";
  await sessions.regenerate(browser);
  const thief = new Browser();
  thief.cookies.set("__Host-session", before);
  show("the id from before", await sessions.read(thief));
  show("the new one", (await sessions.read(browser))?.userId);
  await sessions.destroy(browser);
  show("records after the end", await count());

  const dated = session<{ since: Date; tries: i64 }>({ secret: "a secret", store: db });
  await dated.write(browser, { since: new Date(86_400_000), tries: 9_007_199_254_740_993 });
  const back = await dated.read(browser);
  show("a date comes back", back?.since.toISOString());
  show("and a whole number", back?.tries);
  show("not as a session of another type", await sessions.read(browser));
  await dated.destroy(browser);

  const records = db.records$("link");
  await records.save("a", "one", Duration.minutes(1));
  await records.save("b", "two", Duration.millis(-1));
  show("ended", await records.load("b"));
  show("not renewed", await records.renew("b", "three", Duration.minutes(1)));
  show("renewed", `${await records.renew("a", "four", Duration.minutes(1))} ${await records.load("a")}`);
  await records.renew("a", "one", Duration.minutes(1));
  show("of another use", await db.records$("session").load("a"));
  const taken = await Promise.all([records.take("a"), records.take("a")]);
  show("taken by", taken.filter((record) => record === "one").length);
  show("taken again", await records.take("a"));
  await db.records$("link").save("c", "three", Duration.minutes(1));
  show("left", await count());
  await db.close();
  await remove(folder.path, { recursive: true });
  return lines.join("\n");
}
