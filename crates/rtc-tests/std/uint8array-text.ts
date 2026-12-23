// `Uint8Array` to and from base64 and hexadecimal text, with the cases of test262.
const lines: string[] = [];

function tried(action: () => Uint8Array): string {
  try {
    return `[${action()}]`;
  } catch (error) {
    return error instanceof SyntaxError ? "SyntaxError" : "other";
  }
}

function encodes(): void {
  const text = [102, 111, 111, 98, 97, 114];
  for (let length = 0; length <= text.length; length += 1) {
    const bytes = new Uint8Array(text.slice(0, length));
    lines.push(`${bytes.toBase64()} ${bytes.toBase64({ omitPadding: true })} ${bytes.toHex()}`);
  }
  const high = new Uint8Array([199, 239, 242]);
  lines.push(`${high.toBase64()} ${high.toBase64({ alphabet: "base64" })} ${high.toBase64({ alphabet: "base64url" })}`);
  const part = new Uint8Array(new Uint8Array([1, 199, 239, 255, 2]).buffer, 1, 3);
  lines.push(`${part.toBase64({ alphabet: "base64url", omitPadding: false })} ${part.toHex()}`);
  lines.push(new Uint8Array([255]).toBase64({ alphabet: "base64url", omitPadding: true }));
}

function decodes(): void {
  for (const text of ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy", "Zg", "Zm9vYg", " Z g = = ", "Z\ng==\t"]) {
    const loose = tried(() => Uint8Array.fromBase64(text));
    const strict = tried(() => Uint8Array.fromBase64(text, { lastChunkHandling: "strict" }));
    const stopped = tried(() => Uint8Array.fromBase64(text, { lastChunkHandling: "stop-before-partial" }));
    lines.push(`${loose} ${strict} ${stopped}`);
  }
  for (const text of ["Z", "Zg=", "Zg===", "Zh==", "Zm9=", "Zm9vZ", "=", "Zg==Zg==", "Zm9v=", "Zm.v", "Zm9v\u000bYg==", "x+/y", "x-_y"]) {
    const loose = tried(() => Uint8Array.fromBase64(text));
    const strict = tried(() => Uint8Array.fromBase64(text, { alphabet: "base64url", lastChunkHandling: "strict" }));
    lines.push(`${loose} ${strict}`);
  }
}

function decodesHex(): void {
  for (const text of ["", "66", "666F6f", "a", "zz", "6 6", "0g", "ff00"]) {
    lines.push(tried(() => Uint8Array.fromHex(text)));
  }
}

export function run(): string {
  lines.length = 0;
  encodes();
  decodes();
  decodesHex();
  return lines.join("\n");
}
