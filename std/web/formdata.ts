// `FormData` (021 FR-008), with the two ways in which a body has it: `multipart/form-data` and that of a URL.
import { ArrayBuffer } from "../lang/array_buffer.ts";
import { Iterator } from "../lang/iterator.ts";
import { elementAt } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { Blob, type BlobPart, File } from "./blob.ts";
import { TextDecoder } from "./encoding.ts";
import { FormCount, type FormLimits } from "./form_limits.ts";
import { formPairs, formParts } from "./native.ts";

/** The value of a field of a form: a text or a file. */
export type FormDataEntryValue = File | string;

interface Entry {
  readonly name: string;
  readonly value: FormDataEntryValue;
}

const FILE_NAME = "blob";
const ANY_TYPE = "application/octet-stream";
/** What `formParts` gives of each part: name, whether it is a file, name of the file, type, and the ends of its bytes. */
export const PART_TEXTS = 6;
/** The random numbers of a boundary, and the digits of each one: no value has them all by chance. */
const BOUNDARY_PARTS = 2;
/** The digits of each part: every boundary has one length, so equal forms have bodies of one size. */
const PART_DIGITS = 17;
const LINE_END = /\r\n|\r|\n/g;

/** The value as the form keeps it: a blob is a file with a name. */
function valueOf(value: string | Blob, fileName: string | undefined): FormDataEntryValue {
  if (typeof value === "string") {
    return value.toWellFormed();
  }
  if (value instanceof File) {
    const { type, lastModified } = value;
    return fileName === undefined ? value : new File([value], fileName, { type, lastModified });
  }
  return new File([value], fileName ?? FILE_NAME, { type: value.type });
}

/** Goes over the entries, those added on the way included. */
abstract class Listed<T> extends Iterator<T> {
  private place = 0;

  constructor(private readonly form: FormData) {
    super();
  }

  protected abstract read(entry: Entry): T;

  override get [Symbol.toStringTag](): string {
    return "FormData Iterator";
  }

  override next(): IteratorResult<T, undefined> {
    const entry = this.form.at$(this.place);
    if (entry === undefined) {
      return { done: true, value: undefined };
    }
    this.place += 1;
    return { done: false, value: this.read(entry) };
  }
}

class Entries extends Listed<[string, FormDataEntryValue]> {
  protected override read({ name, value }: Entry): [string, FormDataEntryValue] {
    return [name, value];
  }
}

class Names extends Listed<string> {
  protected override read({ name }: Entry): string {
    return name;
  }
}

class Values extends Listed<FormDataEntryValue> {
  protected override read({ value }: Entry): FormDataEntryValue {
    return value;
  }
}

/**
 * The fields and the files of a form.
 * @example
 * ```ts
 * const form = new FormData();
 * form.append("name", "Ada");
 * console.log(form.get("name")); // Ada
 * ```
 */
export class FormData {
  #entries: Entry[] = [];

  get [Symbol.toStringTag](): string {
    return "FormData";
  }

  append(name: string, value: string | Blob, fileName?: string): void {
    this.#entries.push({ name: name.toWellFormed(), value: valueOf(value, fileName) });
  }

  delete(name: string): void {
    const key = name.toWellFormed();
    this.#entries = this.#entries.filter((entry) => entry.name !== key);
  }

  get(name: string): FormDataEntryValue | null {
    const key = name.toWellFormed();
    return this.#entries.find((entry) => entry.name === key)?.value ?? null;
  }

  getAll(name: string): FormDataEntryValue[] {
    const key = name.toWellFormed();
    return this.#entries.filter((entry) => entry.name === key).map((entry) => entry.value);
  }

  has(name: string): boolean {
    const key = name.toWellFormed();
    return this.#entries.some((entry) => entry.name === key);
  }

  set(name: string, value: string | Blob, fileName?: string): void {
    const made: Entry = { name: name.toWellFormed(), value: valueOf(value, fileName) };
    const first = this.#entries.findIndex((entry) => entry.name === made.name);
    if (first < 0) {
      this.#entries.push(made);
      return;
    }
    this.#entries[first] = made;
    this.#entries = this.#entries.filter((entry, place) =>
      place <= first || entry.name !== made.name);
  }

  forEach(visit: (value: FormDataEntryValue, key: string, parent: FormData) => void): void {
    for (const [name, value] of this) {
      visit(value, name, this);
    }
  }

  entries(): Iterator<[string, FormDataEntryValue]> {
    return new Entries(this);
  }

  keys(): Iterator<string> {
    return new Names(this);
  }

  values(): Iterator<FormDataEntryValue> {
    return new Values(this);
  }

  [Symbol.iterator](): Iterator<[string, FormDataEntryValue]> {
    return this.entries();
  }

  at$(place: number): Entry | undefined {
    return place < this.#entries.length ? elementAt(this.#entries, place) : undefined;
  }
}

/** A name in the header of a part (HTML, "multipart/form-data encoding algorithm"). */
function escaped(name: string): string {
  return name.replaceAll("\n", "%0A").replaceAll("\r", "%0D").replaceAll("\"", "%22");
}

function lines(text: string): string {
  return text.replace(LINE_END, "\r\n");
}

function newBoundary(): string {
  let digits = "";
  for (let part = 0; part < BOUNDARY_PARTS; part += 1) {
    digits += Math.random().toString().slice(2).padStart(PART_DIGITS, "0").slice(-PART_DIGITS);
  }
  return `----rt-form-${digits}`;
}

/** The body of `form`, whose type has the boundary of its parts. */
export function multipartOf(form: FormData): Blob {
  const boundary = newBoundary();
  const parts: BlobPart[] = [];
  for (const [name, value] of form) {
    const start = `--${boundary}\r\nContent-Disposition: form-data; name="${escaped(lines(name))}"`;
    if (typeof value === "string") {
      parts.push(`${start}\r\n\r\n${lines(value)}\r\n`);
    } else {
      const type = value.type === "" ? ANY_TYPE : value.type;
      const fileName = escaped(value.name);
      parts.push(
        `${start}; filename="${fileName}"\r\nContent-Type: ${type}\r\n\r\n`,
        value,
        "\r\n",
      );
    }
  }
  parts.push(`--${boundary}--\r\n`);
  return new Blob(parts, { type: `multipart/form-data; boundary=${boundary}` });
}

export function malformed(): TypeError {
  const error = new TypeError("The body is not a form of its type");
  error.code = "ERR_FORM_DATA";
  return error;
}

/** Adds to `form` the part whose texts of `formParts` start at `place`, with its `value`, once `count` lets it. */
export function appendPart(
  form: FormData,
  texts: readonly string[],
  place: number,
  value: Uint8Array,
  count: FormCount,
): void {
  const name = elementAt(texts, place);
  count.add(elementAt(texts, place + 1) !== "", value.length);
  if (elementAt(texts, place + 1) === "") {
    form.append(name, new TextDecoder("utf-8", { ignoreBOM: true }).decode(value));
    return;
  }
  const type = elementAt(texts, place + 3);
  form.append(name, new File([value], elementAt(texts, place + 2), { type }));
}

/** The form that `bytes`, a body of the type `type`, has. */
export function formOf(bytes: Uint8Array, type: string, limits?: FormLimits): FormData {
  const form = new FormData();
  const [essence] = type.split(";", 1);
  if (
    essence !== undefined && essence.trim().toLowerCase() === "application/x-www-form-urlencoded"
  ) {
    const pairs = formPairs(new TextDecoder("utf-8", { ignoreBOM: true }).decode(bytes));
    for (let place = 0; place + 1 < pairs.length; place += 2) {
      form.append(elementAt(pairs, place), elementAt(pairs, place + 1));
    }
    return form;
  }
  const start = bytes.length === 0 ? 0 : bytes.byteOffset;
  const texts = formParts(ArrayBuffer.bytesOf$(bytes.buffer), start, start + bytes.length, type);
  if (texts.length % PART_TEXTS !== 0) {
    throw malformed();
  }
  const count = new FormCount(limits);
  for (let place = 0; place < texts.length; place += PART_TEXTS) {
    const [from, to] = [elementAt(texts, place + 4), elementAt(texts, place + 5)];
    appendPart(form, texts, place, bytes.subarray(Number(from), Number(to)), count);
  }
  return form;
}
