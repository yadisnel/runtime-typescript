// The sessions of `rt:auth` in a server that the processes share, and the records that only one may take.
import {
  type CookieJar,
  passkey,
  PasskeyError,
  type Passkeys,
  type RecordServer,
  session,
} from "rt:auth";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const COOKIE = "__Host-session";
const QUESTION = "__Host-passkey";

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

/** What a replica says of the answer of a passkey that nobody has, which spends its question. */
async function answered(site: Passkeys, browser: Browser): Promise<string> {
  const response = { clientDataJSON: "", authenticatorData: "", signature: "" };
  try {
    await site.verifyAuthentication(
      browser,
      { id: "", rawId: "", type: "public-key", response },
      undefined,
    );
    return "signed in";
  } catch (error) {
    return error instanceof PasskeyError ? error.code : String(error);
  }
}

/** Two replicas get the answer to a question of one of them: at once, and only the one that did not ask. */
async function replicas(store: RecordServer): Promise<string[]> {
  const manager = session<{ userId: string }>({ secret: "a secret of the test", store });
  const options = { origin: "https://shop.example", session: manager, store };
  const [one, two] = [passkey.server(options), passkey.server(options)];
  const [browser, copy] = [new Browser(), new Browser()];
  await one.authenticationOptions(browser);
  copy.set(QUESTION, browser.get(QUESTION) ?? "");
  const both = await Promise.all([answered(one, browser), answered(two, copy)]);
  await one.authenticationOptions(browser);
  return [both.toSorted().join(" "), await answered(two, browser)];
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
  // The second time nothing changes, and the record is there all the same.
  const again = async (name: string): Promise<boolean> =>
    await records.renew(name, "first", Duration.minutes(1));
  lines.push(`${await again("one")} ${await again("one")} ${await again("two")}`);
  const takers = await Promise.all(Array.from({ length: 4 }, () => records.take("one")));
  lines.push(takers.filter((record) => record !== null).join(" "));
  await sleep(Duration.millis(400));
  lines.push(`${await records.load("short")} ${await records.take("short")}`);
  lines.push(...await replicas(store));
  return lines;
}
