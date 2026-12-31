// Where the client router is, for the code that does without it: a program has the router only when it has links or
// actions.

/** What the server functions ask of the router. */
interface Soft {
  /** Ends when the page is there. */
  go(url: string): Promise<void>;
  /** Ends when the page is there. */
  refresh(): Promise<void>;
}

export const soft: { router: Soft | null } = { router: null };
