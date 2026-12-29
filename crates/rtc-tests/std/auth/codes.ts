// `signedCookie` and `totp` (047 T004, T008): what is signed, the rotation of secrets and the codes of RFC 4226 and RFC
// 6238. A period so long that few of them have gone by since 1970 gives the first codes of the RFC.
import { signedCookie, totp } from "rt:auth";
import { Bytes } from "rt:bytes";
import { CryptoError } from "rt:crypto";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof CryptoError ? `${error.code}: ${error.message}` : "other";
  }
}

function cookies(): void {
  const signed = signedCookie.sign("user.7", "a secret");
  show("signed", signed);
  show("the same", signedCookie.unsign(signed, ["a secret"]));
  show("rotated", signedCookie.unsign(signed, ["a new secret", Bytes.from("a secret")]));
  show("another secret", signedCookie.unsign(signed, ["a new secret"]));
  show("no secret", signedCookie.unsign(signed, []));
  show("changed", signedCookie.unsign(signed.replace("7", "8"), ["a secret"]));
  show("cut", signedCookie.unsign(signed.slice(0, -1), ["a secret"]));
  show("padded", signedCookie.unsign(`${signed}=`, ["a secret"]));
  show("without a point", signedCookie.unsign("user", ["a secret"]));
  show("empty value", signedCookie.unsign(signedCookie.sign("", "k"), ["k"]) === "");
  show("empty secret", thrown(() => signedCookie.sign("v", "")));
}

function codes(): void {
  const secret = Bytes.from("12345678901234567890");
  show("step 0", totp.generate(secret, { period: 2147483647 }));
  show("step 1", totp.generate(secret, { period: 1500000000 }));
  show("step 1 of 8 digits", totp.generate(secret, { period: 1500000000, digits: 8 }));
  show("step 2", totp.generate(secret, { period: 800000000 }));
  const now = totp.generate(secret);
  show("now", totp.verify(secret, now));
  show("now of 8 digits", totp.verify(secret, totp.generate(secret, { digits: 8 })));
  show("a far one", totp.verify(secret, "755224", { window: 0 }) && now !== "755224");
  show("short", totp.verify(secret, now.slice(1)));
  show("no digits", totp.verify(secret, "12345a"));
  show("window", thrown(() => totp.verify(secret, now, { window: 11 })));
  show("period", thrown(() => totp.generate(secret, { period: 0 })));
  show("empty", thrown(() => totp.generate(Bytes.empty())));
  show("uri", totp.uri(secret, "ana@example.com", "My shop"));
  show("uri of 1 byte", totp.uri(Bytes.from("f"), "a", "b"));
}

export function run(): string {
  cookies();
  codes();
  return lines.join("\n");
}
