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
