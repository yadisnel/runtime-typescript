// The text of a readme or of a comment, which somebody else wrote. Each part goes through JSX, which escapes it.
import type { JSX } from "rt:ui";

import { type Block, blocksOf, type Inline } from "../lib/markdown.ts";

const NEW_LINKS = "nofollow noopener ugc";
/** The title of the page is above those of the text. */
const FIRST_LEVEL = 2;

function Part({ part }: { part: Inline }): JSX.Element {
  switch (part.kind) {
    case "text":
      return <>{part.text}</>;
    case "code":
      return <code>{part.text}</code>;
    case "strong":
      return <strong><Parts of={part.inside} /></strong>;
    case "em":
      return <em><Parts of={part.inside} /></em>;
    case "link":
      return <a href={part.href} rel={NEW_LINKS}><Parts of={part.inside} /></a>;
  }
}

function Parts({ of: parts }: { of: readonly Inline[] }): JSX.Element {
  return <>{parts.map((part) => <Part part={part} />)}</>;
}

/** A heading of the text, below the ones of the page. */
function Heading({ level, inside }: { level: number; inside: readonly Inline[] }): JSX.Element {
  const parts = <Parts of={inside} />;
  if (level < FIRST_LEVEL) {
    return <h3 class="first">{parts}</h3>;
  }
  return level === FIRST_LEVEL ? <h4>{parts}</h4> : <h5>{parts}</h5>;
}

function BlockOf({ block }: { block: Block }): JSX.Element {
  switch (block.kind) {
    case "heading":
      return <Heading level={block.level} inside={block.inside} />;
    case "paragraph":
      return <p><Parts of={block.inside} /></p>;
    case "code":
      return <pre tabIndex={0}><code>{block.text}</code></pre>;
    case "list": {
      const items = block.items.map(({ depth, inside }) => (
        <li class={`depth-${depth}`}><Parts of={inside} /></li>
      ));
      return block.isOrdered ? <ol>{items}</ol> : <ul>{items}</ul>;
    }
    case "quote":
      return <blockquote>{block.blocks.map((one) => <BlockOf block={one} />)}</blockquote>;
    case "table":
      return (
        <div class="wide" tabIndex={0}>
          <table>
            <thead>
              <tr>{block.head.map((cell) => <th scope="col"><Parts of={cell} /></th>)}</tr>
            </thead>
            <tbody>
              {block.rows.map((row) => <tr>{row.map((cell) => <td><Parts of={cell} /></td>)}</tr>)}
            </tbody>
          </table>
        </div>
      );
    case "rule":
      return <hr />;
  }
}

export function Prose({ text }: { text: string }): JSX.Element {
  return <div class="prose">{blocksOf(text).map((block) => <BlockOf block={block} />)}</div>;
}
