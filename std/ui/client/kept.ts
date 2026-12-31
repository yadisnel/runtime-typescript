// What a person put in the fields of an island before its code came: it stays, and the island is told of it.
import { document, type DomElement, type DomField } from "./dom.ts";

const FIELDS = "input,textarea,select";

/** An `input` as the server wrote it. A copy would have what the person put. */
function writtenInput(field: DomField): DomField {
  const made = document.createElement("input");
  for (const { name, value } of field.attributes) {
    made.setAttribute(name, value);
  }
  return made as DomField;
}

function chosen(select: DomElement): string {
  let all = "";
  for (const option of select.querySelectorAll("option")) {
    all += (option as DomField).selected ? "1" : "0";
  }
  return all;
}

/** Whether a field does not have what the server wrote. */
export function isChanged(node: DomElement): boolean {
  const field = node as DomField;
  if (node.localName === "input") {
    const written = writtenInput(field);
    return field.checked !== written.checked || field.value !== written.value;
  }
  if (node.localName === "select") {
    // The copy of an option has what its attributes say.
    return chosen(node) !== chosen(node.cloneNode(true));
  }
  return node.localName === "textarea" && field.value !== node.textContent;
}

/** What a person put in a field. */
interface Written {
  readonly value: string;
  readonly isOn: boolean;
}

/** A field that is the same thing with other code. */
function kindOf(field: DomElement): string {
  return [field.localName, field.getAttribute("type"), field.getAttribute("name")].join(" ");
}

/** The fields of `node`, by their kind and their place among those of it. */
function fieldsOf(node: DomElement): Map<string, DomField> {
  const counts = new Map<string, number>();
  const all = new Map<string, DomField>();
  for (const field of node.querySelectorAll(FIELDS)) {
    const kind = kindOf(field);
    const at = counts.get(kind) ?? 0;
    counts.set(kind, at + 1);
    all.set(`${kind} ${at}`, field as DomField);
  }
  return all;
}

/** What a person put in the fields of `node`. */
export function written(node: DomElement): Map<string, Written> {
  const all = new Map<string, Written>();
  for (const [place, field] of fieldsOf(node)) {
    // Only a person chooses a file.
    if (field.getAttribute("type") !== "file" && isChanged(field)) {
      all.set(place, { value: field.value, isOn: field.checked });
    }
  }
  return all;
}

/** Puts in the fields of `node` what others like them had. The signals have what the events of a person said. */
export function restore(node: DomElement, all: Map<string, Written>): void {
  for (const [place, field] of fieldsOf(node)) {
    const before = all.get(place);
    if (before !== undefined && field.value !== before.value) {
      field.value = before.value;
    }
    if (before !== undefined && field.checked !== before.isOn) {
      field.checked = before.isOn;
    }
  }
}

/** Tells the island of `node` what its fields have, with the events of a person that changes them. */
export function tell(node: DomElement): void {
  for (const field of node.querySelectorAll(FIELDS)) {
    // A browser says nothing of the button that another one of its group turns off.
    const isOff = field.getAttribute("type") === "radio" && !(field as DomField).checked;
    if (!isOff && isChanged(field)) {
      field.dispatchEvent(new Event("input", { bubbles: true }));
      field.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }
}
