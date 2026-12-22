import { unsafeHTML } from "rt:ui";
import * as ui from "rt:ui";
let changed = "<b>";
changed += "</b>";
export function show(name: string): string[] {
  return [
    unsafeHTML(name), // finds lint::unsafe-html
    ui.unsafeHTML(`<b>${name}</b>`), // finds lint::unsafe-html
    unsafeHTML("<b>" + name), // finds lint::unsafe-html
    unsafeHTML(changed), // finds lint::unsafe-html
  ];
}
