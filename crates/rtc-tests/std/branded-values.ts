// A string, a number or an array with a brand has the members that it has without one.
import { style } from "rt:cli";

type Id = string & { readonly mark?: "id" };
type Few = string[] & { readonly most?: 3 };
type Small = number & { readonly least?: 1 };

interface Account {
  id: Id;
  tags: Few;
  age: Small;
  other?: Id;
}

function told(account: Account): string {
  const { id, tags, age } = account;
  tags.push("c");
  const last = tags.at(-1);
  return `${id.toUpperCase()} ${id.length} ${id[0]} ${tags.join("-")} ${tags.length} ${last} ${age.toFixed(1)}`;
}

export function run(): string {
  const account: Account = { id: "ab", tags: ["a", "b"], age: 3 };
  const upper = account.tags.map((tag) => tag.toUpperCase()).filter((tag) => tag !== "B");
  let out = `${told(account)};${upper.join("")} ${account.other?.trim() ?? "none"}`;
  for (const tag of account.tags) {
    out += tag;
  }
  for (const letter of account.id) {
    out += letter;
  }
  return `${out} ${[...account.tags, ...account.id].length} ${typeof style}`;
}
