const when = new Date(2026, 0, 1);
const year: number = when.getFullYear();
when.getTomorrow();
const text: string = when.getTime();
const pattern = /(\d+)-(\d+)/g;
const found = pattern.exec("1-2");
if (found) {
  const at: number = found.index;
  const first: string | undefined = found[1];
  const wrong: number = found[0];
  console.log(at, first, wrong, found.length);
}
pattern.exe("1");
const words = "a b".match(/\w/);
console.log(words?.index?.toFixed(), words?.input);
const error = new Error("no", { cause: new TypeError() });
console.log(error.message.length, error.missing);
const bytes = new Uint8Array(4);
bytes[0] = 1;
bytes[1] = "x";
const byte: number | undefined = bytes[2];
console.log(year, text, byte, bytes.lenght, Math.max(1, 2), Math.maximum(1));
const view = new DataView(new ArrayBuffer(8));
view.setInt8(0, "1");
