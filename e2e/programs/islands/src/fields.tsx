import { island, type JSX, signal } from "rt:ui";

/** The text of the field that `event` comes from. */
function textOf(event: Event): string {
  const field: unknown = event.target;
  const hasText = typeof field === "object" && field !== null && "value" in field;
  return hasText && typeof field.value === "string" ? field.value : "";
}

/** Whether the field that `event` comes from is ticked. */
function isTicked(event: Event): boolean {
  const field: unknown = event.target;
  return typeof field === "object" &&
    field !== null &&
    "checked" in field &&
    field.checked === true;
}

/** Fields that a person may change before the code of the island is there, and what the island knows of them. */
function Form(): JSX.Element {
  const [name, setName] = signal("ann");
  const [isOn, setOn] = signal(false);
  const [note, setNote] = signal("one");
  const [size, setSize] = signal("m");
  const [color, setColor] = signal("red");
  return (
    <form>
      <input aria-label="name" value={name()} onInput={(event) => setName(textOf(event))} />
      <input
        aria-label="on"
        type="checkbox"
        checked={isOn()}
        onChange={(event) => setOn(isTicked(event))}
      />
      <textarea aria-label="note" onInput={(event) => setNote(textOf(event))}>{note()}</textarea>
      <select aria-label="size" onChange={(event) => setSize(textOf(event))}>
        <option value="m" selected={size() === "m"}>M</option>
        <option value="l" selected={size() === "l"}>L</option>
      </select>
      <input
        type="radio"
        name="color"
        aria-label="red"
        checked={color() === "red"}
        onChange={() => setColor("red")}
      />
      <input
        type="radio"
        name="color"
        aria-label="blue"
        checked={color() === "blue"}
        onChange={() => setColor("blue")}
      />
      <output>{name()} {isOn() ? "on" : "off"} {note()} {size()} {color()}</output>
    </form>
  );
}

export const Fields = island(Form, { load: "interaction", name: "fields" });
