import type { Entry } from "../lib/entries.ts";

export function Card({ entry }: { entry: Entry }) {
  return (
    <article className="card">
      <h2>
        <a href={`/entries/${entry.id}`}>{entry.title}</a>
      </h2>
      <ul>
        {entry.tags.map((tag) => <li>{tag}</li>)}
      </ul>
    </article>
  );
}
