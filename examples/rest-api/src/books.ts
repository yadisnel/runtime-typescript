/** A book of the catalogue. */
interface Book {
  readonly id: i32;
  readonly title: string;
  readonly author: string;
  readonly year: i32;
}

export const BOOKS: readonly Book[] = [
  { id: 1, title: "A Wizard of Earthsea", author: "ursula-k-le-guin", year: 1968 },
  { id: 2, title: "Kindred", author: "octavia-e-butler", year: 1979 },
  { id: 3, title: "The Dispossessed", author: "ursula-k-le-guin", year: 1974 },
];

/** What a list of books may ask for. */
export interface Filter {
  readonly author?: string;
  /** The first year. */
  readonly from?: i32;
}

/** The books of the catalogue that a filter lets through. */
export function search({ author, from }: Filter): readonly Book[] {
  return BOOKS.filter((book) =>
    (author === undefined || book.author === author) && (from === undefined || book.year >= from));
}
