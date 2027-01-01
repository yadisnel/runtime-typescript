// The addresses of a program under a `base_path`, on the server and in the browser.

/** The address in the browser of `path`, one of the program. That of a file, in `/_a/`, has the `base_path` already. */
export function underBase(path: string, base: string): string {
  return path.startsWith(`${base}/_a/`) ? path : base + path;
}
