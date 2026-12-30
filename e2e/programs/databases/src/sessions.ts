// The sessions of `rt:auth` in a server that the processes share, and the records that only one may take (047 FR-002, FR-009).
import { type CookieJar, type RecordServer, session } from "rt:auth";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const COOKIE = "__Host-session";

class Browser implements CookieJar {
  readonly cookies = this;
  readonly #values = new Map<string, string>();

  get(name: string): string | undefined {
    return this.#values.get(name);
  }

  set(name: string, value: string): void {
    this.#values.set(name, value);
  }

  delete(name: string): void {
    this.#values.delete(name);
  }
}

export async function sessions(store: RecordServer): Promise<string[]> {
  const manager = session<{ userId: string }>({ secret: "a secret of the test", store });
  const [browser, thief] = [new Browser(), new Browser()];
  const read = async (from: Browser): Promise<string> =>
    (await manager.read(from))?.userId ?? "nobody";
  const lines = [await read(browser)];
  await manager.write(browser, { userId: "7" });
  await manager.write(browser, { userId: "ñ '\\" });
  lines.push(await read(browser));
  thief.set(COOKIE, browser.get(COOKIE) ?? "");
  await manager.regenerate(browser);
  lines.push(`${await read(thief)} ${await read(browser)}`);
  thief.set(COOKIE, browser.get(COOKIE) ?? "");
  await manager.destroy(browser);
  lines.push(await read(thief));

  const records = store.records$("link");
  await records.save("one", "first", Duration.minutes(1));
  await records.save("short", "second", Duration.millis(200));
  const takers = await Promise.all(Array.from({ length: 4 }, () => records.take("one")));
  lines.push(takers.filter((record) => record !== null).join(" "));
  await sleep(Duration.millis(400));
  lines.push(`${await records.load("short")} ${await records.take("short")}`);
  return lines;
}
