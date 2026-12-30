// The page that an element is: whole, or in the chunks in which it is sent (042 FR-004, FR-005).
import { type Block, type Element, Output, Page } from "./html.ts";

const DOCTYPE = "<!DOCTYPE html>";
/** Puts the content of a block in its place, and its elements of the head before the others: the first title wins. */
const SWAP =
  "$rs=(i,g=x=>document.getElementById(x+i))=>{let a=g(\"s\"),t=g(\"t\"),h=g(\"h\"),n;" +
  "while((n=a.nextSibling).data!=\"/s\"+i)n.remove();n.remove();a.replaceWith(t.content);t.remove();" +
  "h&&(document.head.prepend(h.content),h.remove())};";

function started(element: Element, page: Page): Output {
  const output = new Output(page, { block: null, choice: null, boundary: null });
  output.element(element);
  return output;
}

function shellOf(output: Output): string {
  const html = output.text();
  const head = output.page.takeHead();
  const start = html.startsWith("<html") ? DOCTYPE : "";
  const end = html.indexOf("</head>");
  // Without a `<head>`, a browser puts there the elements of one that are at the start.
  return end < 0
    ? start + (start === "" ? head + html : withHead(html, head))
    : start + html.slice(0, end) + head + html.slice(end);
}

/** The document `html`, which has no `<head>`, with one. */
function withHead(html: string, head: string): string {
  const end = html.indexOf(">") + 1;
  return head === "" ? html : `${html.slice(0, end)}<head>${head}</head>${html.slice(end)}`;
}

/** The HTML of an element, after every part of it. */
export async function renderToString(element: Element): Promise<string> {
  const output = started(element, new Page(true));
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  return shellOf(output);
}

/** A block whose content is known. */
interface Ready {
  readonly block: Block;
  readonly content: Output;
}

/** The chunks of a page: what is around the blocks that wait, and each one when it is ready, in any order. */
export async function* chunksOf(element: Element): AsyncGenerator<string, void, void> {
  const page = new Page(false);
  const output = started(element, page);
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  yield shellOf(output);
  const waiting = new Map<Block, Promise<Ready>>();
  const sent = new Set<Block>();
  const held: Ready[] = [];
  let script = SWAP;
  while (page.blocks.length > 0 || waiting.size > 0) {
    for (const block of page.blocks.splice(0)) {
      if (block.content !== null) {
        waiting.set(block, block.content.then((content) => ({ block, content })));
      }
    }
    const ready = await Promise.race(waiting.values());
    waiting.delete(ready.block);
    held.push(ready);
    // The place of a block is in the content of the one around it.
    let next = held.findIndex(({ block }) => block.parent === null || sent.has(block.parent));
    while (next >= 0) {
      for (const { block, content } of held.splice(next, 1)) {
        sent.add(block);
        yield chunkOf(block, content, script);
        script = "";
      }
      next = held.findIndex(({ block }) => block.parent === null || sent.has(block.parent));
    }
  }
}

function chunkOf(block: Block, content: Output, script: string): string {
  const { id } = block;
  const head = content.page.takeHead();
  const added = head === "" ? "" : `<template id="h${id}">${head}</template>`;
  return `<template id="t${id}">${content.text()}</template>${added}<script>${script}$rs(${id})</script>`;
}
