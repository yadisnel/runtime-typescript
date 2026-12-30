// What a context knows of a page made for no request: the error of what asks for one, and its holes.

const CODE = "ERR_NO_REQUEST";

/** What `name` throws in such a page. */
export function noRequest(name: string): Error {
  const error = new TypeError(
    `A page with \`prerender\` or \`revalidate\` is made for no request, and it uses \`${name}\``,
  );
  error.code = CODE;
  return error;
}

/** The holes of a page with a shell. `rt:ui` has what they are, and the modules of this folder do not import it. */
export class PageHoles {
  /** Whether the shell is being made; else, what goes in the holes. */
  readonly isShell: boolean;

  constructor(isShell: boolean) {
    this.isShell = isShell;
  }
}

/** Whether `error` says that something is of a request, which no part of the page can handle. */
export function isOfRequest(error: unknown): boolean {
  return error instanceof TypeError && error.code === CODE;
}
