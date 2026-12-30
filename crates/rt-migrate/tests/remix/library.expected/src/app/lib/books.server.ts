export interface Book {
  id: string;
  title: string;
  likes: number;
}

export interface NewBook {
  title: string;
}

const books: Book[] = [{ id: "1", title: "Kindred", likes: 3 }];

export async function search(query: string): Promise<Book[]> {
  return books.filter((book) => book.title.includes(query));
}

export async function count(): Promise<number> {
  return books.length;
}

export async function oneBook(id: string): Promise<Book | undefined> {
  return books.find((book) => book.id === id);
}

export async function rename(id: string, title: string): Promise<void> {
  const book = await oneBook(id);
  if (book) {
    book.title = title;
  }
}

export async function add(given: NewBook): Promise<Book> {
  const book = { id: String(books.length + 1), title: given.title, likes: 0 };
  books.push(book);
  return book;
}
