// The stand-in of the functions of the runtime for `rt:bytes` (020 FR-003). `bytesRead` and `bytesWrite` have none: the
// kind of the element is a type, which is gone from the program that runs here.

/** The bytes of a buffer up to `length`. */
interface Handle {
  data: Uint8Array;
  length: number;
}

function part(bytes: Handle, start: number, end: number): Uint8Array {
  return bytes.data.subarray(start, end);
}

export function numberOf(value: number): number {
  return Number(value);
}

export function wholeOf(value: number): number {
  return Math.trunc(value);
}

export function bytesNew(capacity: number): Handle {
  return { data: new Uint8Array(capacity), length: 0 };
}

export function bytesResize(bytes: Handle, length: number): void {
  if (length > bytes.data.length) {
    const data = new Uint8Array(length * 2);
    data.set(bytes.data);
    bytes.data = data;
  }
  bytes.length = length;
}

export function bytesCopy(to: Handle, place: number, from: Handle, start: number, length: number): void {
  to.data.set(part(from, start, start + length), place);
}

export function bytesOf(array: Uint8Array): Handle {
  const length = array.byteOffset + array.byteLength;
  return { data: new Uint8Array(array.buffer, 0, length), length };
}

export function bytesOfList(list: readonly number[]): Handle {
  return { data: Uint8Array.from(list), length: list.length };
}

export function bytesProtect(): void {
  // Only a development build of rt watches the writes.
}

export function bytesCompare(
  bytes: Handle,
  start: number,
  end: number,
  other: Handle,
  from: number,
  to: number,
): number {
  const [one, two] = [part(bytes, start, end), part(other, from, to)];
  const place = one.findIndex((byte, index) => byte !== two[index]);
  if (place < 0) {
    return Math.sign(one.length - two.length);
  }
  return place >= two.length || (one[place] ?? 0) > (two[place] ?? 0) ? 1 : -1;
}

export function bytesIndexOf(
  bytes: Handle,
  start: number,
  end: number,
  other: Handle,
  from: number,
  to: number,
): number {
  for (let place = start; place + to - from <= end; place += 1) {
    if (bytesSame(bytes, place, other, from, to - from)) {
      return place;
    }
  }
  return -1;
}

export function bytesIndexOfByte(bytes: Handle, start: number, end: number, byte: number): number {
  const place = part(bytes, start, end).indexOf(byte);
  return place < 0 ? -1 : start + place;
}

export function bytesSame(bytes: Handle, start: number, other: Handle, from: number, length: number): boolean {
  return bytesCompare(bytes, start, start + length, other, from, from + length) === 0;
}

export function bytesToText(bytes: Handle, start: number, end: number, isFatal: boolean): string {
  return new TextDecoder("utf-8", { fatal: isFatal, ignoreBOM: true }).decode(part(bytes, start, end));
}

export function bytesInText(text: string): number {
  return new TextEncoder().encode(text).length;
}

export function bytesPutText(bytes: Handle, place: number, text: string): void {
  bytes.data.set(new TextEncoder().encode(text), place);
}

export function bytesToHex(bytes: Handle, start: number, end: number): string {
  return Array.from(part(bytes, start, end), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function bytesToBase64(
  bytes: Handle,
  start: number,
  end: number,
  isUrl: boolean,
  isPadded: boolean,
): string {
  const text = btoa(String.fromCharCode(...part(bytes, start, end)));
  const padded = isPadded ? text : text.replace(/=+$/, "");
  return isUrl ? padded.replaceAll("+", "-").replaceAll("/", "_") : padded;
}
