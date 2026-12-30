// Where the client router is, for the code that does without it: a page has the router only when it has links.

/** What the server functions ask of the router. */
interface Soft {
  go(url: string): void;
  /** Ends when the page is there. */
  refresh(): Promise<void>;
}

export const soft: { router: Soft | null } = { router: null };
