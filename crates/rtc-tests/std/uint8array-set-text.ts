// `setFromBase64` and `setFromHex`: the cases of test262 at the pinned commit, which give the expected output (Node.js
// has neither). Each line has what was read and written, or the error, and the bytes left in the array.
const lines: string[] = [];
const HANDLING = ["loose", "strict", "stop-before-partial"] as const;

function decoded(size: number, set: (target: Uint8Array) => { read: number; written: number }): void {
  const target = new Uint8Array(size).fill(255);
  try {
    const { read, written } = set(target);
    lines.push(`${read} ${written} [${target}]`);
  } catch (error) {
    lines.push(`${error instanceof SyntaxError ? "SyntaxError" : "other"} [${target}]`);
  }
}

export function run(): string {
  lines.length = 0;
  for (const text of ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYmFy"]) {
    decoded(8, (target) => target.setFromBase64(text));
  }
  for (const text of ["ZXhhZg==", "ZXhhZg", "ZXhhZh=="]) {
    for (const lastChunkHandling of HANDLING) {
      decoded(6, (target) => target.setFromBase64(text, { lastChunkHandling }));
    }
  }
  decoded(5, (target) => target.setFromBase64("Zm9vYmFy"));
  decoded(4, (target) => target.setFromBase64("Zm9vYmE="));
  decoded(5, (target) => target.setFromBase64("Zm9vYmE="));
  decoded(5, (target) => target.setFromBase64("Zm9vYmE"));
  decoded(5, (target) => target.setFromBase64("Zm9vYmE", { lastChunkHandling: "stop-before-partial" }));
  decoded(0, (target) => target.setFromBase64("aa#"));
  decoded(3, (target) => target.setFromBase64("aaa#"));
  decoded(3, (target) => target.setFromBase64("aaaaa#", { lastChunkHandling: "strict" }));
  decoded(5, (target) => target.setFromBase64("MjYyZm.9v"));
  decoded(5, (target) => target.setFromBase64("MjYyZg", { lastChunkHandling: "strict" }));
  decoded(5, (target) => target.setFromBase64("MjYyZg==="));
  const base = new Uint8Array(7).fill(255);
  const part = base.subarray(2, 5);
  const { read, written } = part.setFromBase64("Zm9vYmFy");
  lines.push(`${read} ${written} [${part}] [${base}]`);
  for (const text of ["", "66", "666F", "666f6f626172"]) {
    decoded(8, (target) => target.setFromHex(text));
  }
  decoded(2, (target) => target.setFromHex("aabbcc"));
  decoded(3, (target) => target.setFromHex("aabbcc"));
  decoded(0, (target) => target.setFromHex("1"));
  for (const text of ["aaa ", "aaag", "aaa"]) {
    decoded(5, (target) => target.setFromHex(text));
  }
  return lines.join("\n");
}
