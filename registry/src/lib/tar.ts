// The files that go to a container and come from it, in a tar of POSIX (ustar), which is what the Docker Engine speaks.
import { Bytes } from "rt:bytes";
import { i64 } from "rt:num";

/** The files of a folder, by their paths. */
export type Files = ReadonlyMap<string, Bytes>;

const BLOCK: i64 = 512;
const HEADER = 512;
const NAME = 100;
const SIZE_AT = 124;
const SUM_AT = 148;
const SUM_LENGTH = 8;
const KIND_AT = 156;
const MAGIC_AT = 257;
const PREFIX_AT = 345;
const PREFIX = 155;
const NUMBER = 12;
const OCTAL = 8;
const SPACE = 32;
const FILE_KIND = 48;
/** How a file without a kind is written in the tars of before POSIX. */
const OLD_FILE_KIND = 0;

function octal(value: number, length: number): string {
  return `${value.toString(OCTAL).padStart(length - 1, "0")}\0`;
}

function sumOf(header: Uint8Array): number {
  let sum = 0;
  for (const [at, byte] of header.entries()) {
    sum += at >= SUM_AT && at < SUM_AT + SUM_LENGTH ? SPACE : byte;
  }
  return sum;
}

function headerOf(path: string, size: number): Uint8Array {
  const encoder = new TextEncoder();
  const name = encoder.encode(path);
  if (name.length > NAME) {
    throw new RangeError(`the path \`${path}\` is too long for a tar`);
  }
  const header = new Uint8Array(HEADER);
  header.set(name, 0);
  // The mode, the owner and its group: who uses the container reads the file and nobody writes it.
  header.set(encoder.encode(`${octal(0o644, 8)}${octal(0, 8)}${octal(0, 8)}`), NAME);
  header.set(encoder.encode(`${octal(size, NUMBER)}${octal(0, NUMBER)}`), SIZE_AT);
  header.set([FILE_KIND], KIND_AT);
  header.set(encoder.encode("ustar\0" + "00"), MAGIC_AT);
  header.set(encoder.encode(`${octal(sumOf(header), SUM_LENGTH - 1)} `), SUM_AT);
  return header;
}

/** What a file leaves empty in its last block. */
function padding(size: i64): i64 {
  return (BLOCK - size % BLOCK) % BLOCK;
}

/** The tar of some files, whose folder is there already. */
export function tarOf(files: Files): Bytes {
  const parts: Bytes[] = [];
  for (const [path, bytes] of files) {
    parts.push(Bytes.from(headerOf(path, Number(bytes.length))), bytes);
    parts.push(Bytes.from(new Uint8Array(Number(padding(bytes.length)))));
  }
  parts.push(Bytes.from(new Uint8Array(2 * HEADER)));
  return Bytes.concat(parts);
}

function wrong(): Error {
  return new Error("the container gives a tar that is wrong");
}

function textAt(header: Bytes, at: i64, length: i64): string {
  const [text = ""] = header.slice(at, at + length).toText().split("\0", 1);
  return text;
}

function numberAt(header: Bytes, at: i64, length: i64): i64 {
  const text = textAt(header, at, length).trim();
  if (!/^[0-7]+$/.test(text)) {
    throw wrong();
  }
  return i64(Number.parseInt(text, OCTAL));
}

/** The files of a tar. What is no file is left out: the registry writes none of them in a folder. */
export function filesOf(tar: Bytes): Map<string, Bytes> {
  const files = new Map<string, Bytes>();
  let at: i64 = 0;
  while (at + BLOCK <= tar.length) {
    const header = tar.slice(at, at + BLOCK);
    const name = textAt(header, 0, NAME);
    if (name === "") {
      return files;
    }
    if (Number(numberAt(header, SUM_AT, SUM_LENGTH)) !== sumOf(header.toUint8Array())) {
      throw wrong();
    }
    const size = numberAt(header, SIZE_AT, NUMBER);
    const start = at + BLOCK;
    if (start + size > tar.length) {
      throw wrong();
    }
    const kind = Number(header.at(KIND_AT));
    if (kind === FILE_KIND || kind === OLD_FILE_KIND) {
      const prefix = textAt(header, PREFIX_AT, PREFIX);
      files.set(prefix === "" ? name : `${prefix}/${name}`, tar.slice(start, start + size));
    }
    at = start + size + padding(size);
  }
  return files;
}
