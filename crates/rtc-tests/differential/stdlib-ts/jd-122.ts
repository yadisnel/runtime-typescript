// @environment
// divergence: JD-122
// @environment
// The RSA keys of a size or an exponent that no program should use are not made.

const USUAL = new Uint8Array([1, 0, 1]);

async function made(modulusLength: number, publicExponent: Uint8Array<ArrayBuffer>): Promise<string> {
  const algorithm = { name: "RSA-PSS", modulusLength, publicExponent, hash: "SHA-256" };
  try {
    const { publicKey } = await crypto.subtle.generateKey(algorithm, false, ["sign", "verify"]);
    return publicKey.type;
  } catch (error) {
    return error instanceof DOMException ? error.name : String(error);
  }
}

export async function run(): Promise<string> {
  const all = [made(1024, USUAL), made(2047, USUAL), made(2048, new Uint8Array([3])), made(2048, USUAL)];
  return (await Promise.all(all)).join();
}

console.log(await run());
