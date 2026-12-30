import { useFetcher } from "@remix-run/react";

export function Search() {
  const fetcher = useFetcher();
  return <fetcher.Form action="/api/books.json" />;
}
