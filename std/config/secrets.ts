// The settings as `/_rt/config` shows them.

import { MASK } from "../log/secrets.ts";
import type { Group } from "./spec.ts";
import { fieldsOf } from "./tree.ts";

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
