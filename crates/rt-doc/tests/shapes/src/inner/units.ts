/** A length in metres. */
export type Metres = number;

/** Reads a length, as `metres("2 m")`. */
export function metres(text: string): Metres {
  return Number.parseFloat(text);
}
