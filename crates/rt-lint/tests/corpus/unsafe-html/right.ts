import { unsafeHTML } from "rt:ui";
const RULE = "<hr>";
const own = { unsafeHTML: (text: string): string => text };
export function show(name: string): string[] {
  return [unsafeHTML(RULE), unsafeHTML(`${RULE}<br>`), unsafeHTML("<b>" + RULE), own.unsafeHTML(name)];
}
