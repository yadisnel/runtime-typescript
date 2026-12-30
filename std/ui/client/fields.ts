// The query and the parameters of a path as a type of the program (067 FR-006): `crates/rtc-client/src/props.rs` writes
// what each field is.

/** What each field is: `t` for a text, `n` for a number and `b` for a boolean, with a `*` behind for a list. */
export type Kinds = Readonly<Record<string, string>>;

function valueOf(text: string, kind: string): unknown {
  if (kind.startsWith("n")) {
    return Number(text);
  }
  return kind.startsWith("b") ? text === "true" : text;
}

/** The value of the fields `texts`, before `read` makes what JSON does not have. */
export function fields(texts: string, kinds: Kinds): Record<string, unknown> {
  const all = new URLSearchParams(texts);
  const made: Record<string, unknown> = {};
  for (const [name, kind] of Object.entries(kinds)) {
    const values = all.getAll(name).map((text) => valueOf(text, kind));
    if (values.length > 0) {
      made[name] = kind.endsWith("*") ? values : values[0];
    }
  }
  return made;
}
