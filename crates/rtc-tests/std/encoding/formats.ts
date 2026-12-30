// The formats of RFC 4648, URLs, forms and UTF-16 (027 FR-002, FR-006).

import { Bytes } from "rt:bytes";
import { base32, base64, hex, url, utf16 } from "rt:encoding";

for (const word of ["", "f", "fo", "foo", "foob", "fooba", "foobar"]) {
  const data = Bytes.from(word);
  const forms = [base64.encode(data), base32.encode(data), hex.encode(data), hex.encode(data, true)];
  console.log(forms.join(" "));
  const back = [
    base64.decode(base64.encode(word), { strict: true }),
    base32.decode(base32.encode(data)),
    base32.decode(base32.encode(data, { alphabet: "crockford" }), { alphabet: "crockford" }),
    hex.decode(hex.encode(data, true)),
  ];
  console.log(back.every((bytes) => bytes.toText() === word));
}

const odd = new Uint8Array([0xfb, 0xff]);
console.log(base64.encode(odd), base64.encode(odd, { url: true }), base64.encode(odd, { url: true, pad: true }));
console.log(base64.encode(odd, { pad: false }), base32.encode(odd, { pad: false }));
console.log(hex.encode(base64.decode("-_8", { url: true })), hex.encode(base64.decode(" +/ 8=\n")));

function refused(run: () => unknown): void {
  try {
    run();
    console.log("accepted");
  } catch (error) {
    console.log(error instanceof SyntaxError ? `${error.code}: ${error.message}` : "another error");
  }
}

refused(() => base64.decode("Zm9*"));
refused(() => base64.decode("Zm 9v", { strict: true }));
refused(() => base32.decode("MZ1W"));
refused(() => hex.decode("0g"));

console.log(url.encodeComponent("a b!'()*-._~ñ/€"), url.decodeComponent("a%20b%C3%B1"));
const form = url.encodeForm([["a b", "1&2"], ["ñ", ""], ["a b", "~*"]]);
console.log(form, JSON.stringify(url.decodeForm(form)), JSON.stringify(url.decodeForm("a&b=c+d&=e")));

console.log(hex.encode(utf16.encode("añ😀")), hex.encode(utf16.encode("añ😀", "be")));
console.log(utf16.decode(utf16.encode("añ😀")), utf16.decode(utf16.encode("añ😀", "be"), "be"));
console.log(utf16.decode(utf16.encode("\ud800")) === "\ud800", utf16.decode(new Uint8Array(0)) === "");
refused(() => utf16.decode(new Uint8Array(3)));

export function run(): string {
  return "";
}
