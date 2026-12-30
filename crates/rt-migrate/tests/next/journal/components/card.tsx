import Link from "next/link";
import type { Entry } from "../lib/entries";

export function Card({ entry }: { entry: Entry }) {
  return (
    <article className="card">
      <h2>
        <Link href={`/entries/${entry.id}`}>{entry.title}</Link>
      </h2>
      <ul>
        {entry.tags.map((tag) => <li key={tag}>{tag}</li>)}
      </ul>
    </article>
  );
}
