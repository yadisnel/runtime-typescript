// The documentation of a module, as `rt doc` gives it in `doc.json` (062).
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";
import type { DocItem, DocModule, DocNote } from "../server/details.ts";
import { Label } from "./parts.tsx";
import { Prose } from "./prose.tsx";

function Notes({ title, notes }: { title: string; notes: readonly DocNote[] }): JSX.Element {
  if (notes.length === 0) {
    return <></>;
  }
  return (
    <>
      <p class="small">{title}</p>
      <dl>
        {notes.map(({ name, text }) => (
          <><dt><code>{name}</code></dt><dd><Prose text={text} /></dd></>
        ))}
      </dl>
    </>
  );
}

function Item({ item, id, language }: {
  item: DocItem;
  id: string;
  language: string;
}): JSX.Element {
  const { name, kind, signature, text, params, returns, throws, examples, deprecated, from } = item;
  const errors = throws.map(({ type, text: why }) => ({ name: type ?? "Error", text: why }));
  return (
    <section class="item" id={id}>
      <h3>
        <a href={`#${id}`}>{name}</a>
        {kind === null ? null : <span class="soft">{kind}</span>}
        {
          deprecated === null
            ? null
            : <Label tone="warning">{texts.t("docs.deprecated", {}, language)}</Label>
        }
      </h3>
      {signature === "" ? null : <pre tabIndex={0}><code>{signature}</code></pre>}
      {deprecated === null || deprecated === "" ? null : <Prose text={deprecated} />}
      <Prose text={text} />
      {
        from === null
          ? null
          : <p class="soft">{texts.t("docs.from", { module: from }, language)}</p>
      }
      <Notes title={texts.t("docs.parameters", {}, language)} notes={params} />
      {
        returns === null
          ? null
          : (
              <>
                <p class="small">{texts.t("docs.returns", {}, language)}</p>
                <Prose text={returns} />
              </>
            )
      }
      <Notes title={texts.t("docs.throws", {}, language)} notes={errors} />
      {examples.map((code) => (
        <>
          <p class="small">{texts.t("docs.example", {}, language)}</p>
          <pre tabIndex={0}><code>{code}</code></pre>
        </>
      ))}
      {item.members.map((member) => (
        <Item item={member} id={`${id}.${member.name}`} language={language} />
      ))}
    </section>
  );
}

export function Reference({ module, language }: {
  module: DocModule;
  language: string;
}): JSX.Element {
  const { name, text, items } = module;
  return (
    <>
      <h2>{name}</h2>
      <Prose text={text} />
      {
        items.length === 0
          ? <p>{texts.t("docs.empty", {}, language)}</p>
          : (
              <details class="contents">
                <summary>{texts.t("docs.contents", {}, language)}</summary>
                <ul>{items.map((item) => <li><a href={`#${item.name}`}>{item.name}</a></li>)}</ul>
              </details>
            )
      }
      {items.map((item) => <Item item={item} id={item.name} language={language} />)}
    </>
  );
}
