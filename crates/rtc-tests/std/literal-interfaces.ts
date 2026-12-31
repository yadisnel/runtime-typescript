// @environment
// A literal given as an interface of the library has only what it writes. What the library keeps inside its own objects
// is not there, so a function of the library that needs it refuses the literal, wherever the program has put it.
interface Holder {
  key: CryptoKey;
}

class Vault {
  key: CryptoKey = literal();
}

function literal(): CryptoKey {
  return { type: "secret", extractable: true, algorithm: { name: "HMAC" }, usages: ["sign"] };
}

async function said(work: () => Promise<unknown>): Promise<string> {
  try {
    await work();
    return "none";
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "other";
  }
}

function given(key: CryptoKey = { type: "secret", extractable: true, algorithm: { name: "HMAC" }, usages: [] }) {
  return crypto.subtle.exportKey("raw", key);
}

async function keys(): Promise<string> {
  const real = await crypto.subtle.importKey("raw", new Uint8Array([1, 2, 3, 4]), "HKDF", false, ["deriveBits"]);
  const list: CryptoKey[] = [
    { type: "secret", extractable: true, algorithm: { name: "HMAC" }, usages: ["sign"] },
    literal(),
  ];
  const holder: Holder = { key: { type: "secret", extractable: true, algorithm: { name: "HMAC" }, usages: [] } };
  let assigned: CryptoKey = real;
  assigned = { type: "secret", extractable: true, algorithm: { name: "HMAC" }, usages: ["sign"] };
  const byName = new Map<string, CryptoKey>([["one", literal()]]);
  const chosen: CryptoKey = list.length > 1 ? { ...holder.key, usages: ["verify"] } : real;
  const works = [
    () => crypto.subtle.exportKey("raw", {
      type: "secret",
      extractable: true,
      algorithm: { name: "HMAC" },
      usages: ["sign"],
    }),
    () => crypto.subtle.exportKey("raw", literal()),
    () => crypto.subtle.exportKey("raw", list[0] ?? real),
    () => crypto.subtle.exportKey("raw", holder.key),
    () => crypto.subtle.exportKey("raw", new Vault().key),
    () => crypto.subtle.exportKey("raw", assigned),
    () => crypto.subtle.exportKey("raw", byName.get("one") ?? real),
    () => crypto.subtle.exportKey("raw", chosen),
    () => given(),
  ];
  const out: string[] = [];
  for (const work of works) { out.push(await said(work)); }
  const read = [real, assigned, chosen, ...list].map((key) => `${key.type}:${key.extractable}:${key.usages.length}`);
  return `${out.join(",")} ${read.join(",")}`;
}

function signals(): string {
  const real = new AbortController();
  const fake: AbortSignal = {
    aborted: false,
    onabort: null,
    reason: undefined,
    throwIfAborted(): void {},
    addEventListener(): void {},
    removeEventListener(): void {},
    dispatchEvent: () => true,
  };
  const out: string[] = [];
  for (const signal of [real.signal, fake]) {
    try {
      out.push(String(AbortSignal.any([signal]).aborted));
    } catch (error) {
      out.push(error instanceof TypeError ? "TypeError" : "other");
    }
  }
  real.abort();
  return `${out.join(",")} ${[real.signal, fake].map((signal) => signal.aborted).join(",")}`;
}

export async function run(): Promise<string> {
  return `${await keys()} | ${signals()}`;
}
