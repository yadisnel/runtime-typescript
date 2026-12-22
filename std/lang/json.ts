// `JSON` (019 `contracts/api-json.md`). The runtime reads a text and makes its value.

import { elementAt, jsonObject, jsonParse } from "./native.ts";

type Reviver = (key: string, value: unknown) => unknown;

export function parse(text: string): unknown {
  const made: unknown[] = [];
  jsonParse(text, made);
  return elementAt(made, 0);
}

export function parse$2(text: string, reviver: Reviver | undefined): unknown {
  const value = parse(text);
  return reviver === undefined ? value : revived("", value, reviver);
}

/** What `reviver` makes of `value`, after what it holds. */
function revived(key: string, value: unknown, reviver: Reviver): unknown {
  if (Array.isArray(value)) {
    const list: unknown[] = value;
    for (let index = 0; index < list.length; index += 1) {
      list[index] = revived(`${index}`, elementAt(list, index), reviver);
    }
    return reviver(key, list);
  }
  if (typeof value !== "object" || value === null) {
    return reviver(key, value);
  }
  const names = Object.keys(value);
  const values: unknown[] = Object.values(value);
  const kept: string[] = [];
  const held: unknown[] = [];
  for (let index = 0; index < names.length; index += 1) {
    const name = elementAt(names, index);
    const made = revived(name, elementAt(values, index), reviver);
    if (made !== undefined) {
      kept.push(name);
      held.push(made);
    }
  }
  const object: unknown[] = [];
  jsonObject(kept, held, object);
  return reviver(key, elementAt(object, 0));
}
