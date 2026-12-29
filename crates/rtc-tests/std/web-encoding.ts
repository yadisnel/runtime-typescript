// `TextEncoder`, `TextDecoder`, `atob` and `btoa` (021 FR-006).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

function failure(run: () => unknown): string {
  try {
    run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

function decoded(label: string, bytes: number[], options?: TextDecoderOptions): string {
  return JSON.stringify(new TextDecoder(label, options).decode(new Uint8Array(bytes)));
}

export function run(): string {
  const encoder = new TextEncoder();
  out(encoder.encoding, encoder.encode(), "|", encoder.encode("añ😀"), "|", encoder.encode("\ud800"));
  const room = new Uint8Array(7);
  const { read, written } = encoder.encodeInto("ñ😀b", room.subarray(1, 6));
  out(read, written, room);
  const whole = encoder.encodeInto("ñ😀b", room);
  out(whole.read, whole.written, room);

  const decoder = new TextDecoder();
  out(decoder.encoding, decoder.fatal, decoder.ignoreBOM);
  out(new TextDecoder(" Latin1 ").encoding, new TextDecoder("SJIS").encoding, new TextDecoder("utf-16").encoding);
  out(decoded("utf-8", [0xef, 0xbb, 0xbf, 0x61, 0xff, 0x62]));
  out(decoded("utf-8", [0xef, 0xbb, 0xbf, 0x61], { ignoreBOM: true }));
  out(decoded("windows-1252", [0x80, 0xe1]), decoded("koi8-r", [0xc1, 0xc2]));
  out(decoded("shift_jis", [0x83, 0x65, 0x83, 0x58, 0xb1]), decoded("euc-jp", [0xa5, 0xc6]));
  out(decoded("gb18030", [0xc4, 0xe3, 0x81, 0x30, 0x81, 0x30]), decoded("big5", [0xa7, 0xda]));
  out(decoded("euc-kr", [0xc7, 0xd1]), decoded("utf-16be", [0, 0x61, 0xd8, 0]));

  const parts = new TextDecoder();
  out(parts.decode(new Uint8Array([0xf0, 0x9f]), { stream: true }).length);
  out(parts.decode(new Uint8Array([0x98, 0x80]), { stream: true }), parts.decode().length);
  out(parts.decode(new Uint8Array([0xf0, 0x9f]), { stream: true }).length, JSON.stringify(parts.decode()));
  out(parts.decode(encoder.encode("buffer").buffer), parts.decode(new DataView(encoder.encode("view").buffer, 1)));

  out(failure(() => new TextDecoder("utf-7")));
  out(failure(() => new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array([0xff]))));

  out(btoa(""), btoa("a"), btoa("ab\xff"), JSON.stringify(atob(" YW\nI= ")), atob("YWI"));
  out(failure(() => btoa("€")), failure(() => atob("a")), failure(() => atob("ab=c")));
  return lines.join("\n");
}
