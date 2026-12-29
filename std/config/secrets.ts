// The settings that nobody sees (039 FR-003): what `rt:log` and `/_rt/config` write goes through here.

import type { Group } from "./spec.ts";
import { fieldsOf } from "./tree.ts";

/** What takes the place of a secret. */
export const MASK = "***";

const secrets = new Set<string>();

/** Notes a value that no log has to show. */
export function remember(secret: string): void {
  if (secret !== "") {
    secrets.add(secret);
  }
}

/** A text with `***` in the place of each secret, the longest ones first. */
export function masked(text: string): string {
  if (secrets.size === 0) {
    return text;
  }
  const longest = [...secrets].sort((a, b) => b.length - a.length);
  return longest.reduce((shown, secret) => shown.replaceAll(secret, MASK), text);
}

/** The JSON of some settings, given as JSON, without their secrets. */
export function shown(group: Group, json: string): string {
  const members: string[] = [];
  for (const [name, value] of fieldsOf(json)) {
    const member = group.members.get(name);
    if (member !== undefined) {
      const own = member.kind === "group"
        ? shown(member, value)
        : member.isSecret
        ? JSON.stringify(MASK)
        : value;
      members.push(`${JSON.stringify(name)}:${own}`);
    }
  }
  return `{${members.join(",")}}`;
}
