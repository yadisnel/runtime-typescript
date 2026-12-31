import { escapeHtml } from "rt:text";

export interface Fortune {
  readonly id: i32;
  readonly message: string;
}

const ADDED: Fortune = { id: 0, message: "Additional fortune added at request time." };

/** The page with `fortunes` and the one that the rules of the benchmark add, by their messages. */
export function page(fortunes: readonly Fortune[]): string {
  const sorted = [...fortunes, ADDED].sort((a, b) => a.message < b.message ? -1 : 1);
  const rows = sorted
    .map(({ id, message }) => `<tr><td>${id}</td><td>${escapeHtml(message)}</td></tr>`)
    .join("");
  return "<!DOCTYPE html><html><head><title>Fortunes</title></head><body><table><tr><th>id</th><th>message</th></tr>" +
    `${rows}</table></body></html>`;
}
