export interface Author {
  id: number;
  name: string;
}

export interface Book {
  id: number;
  title: string;
  authorId: number;
  pages: number | null;
  isLent: boolean;
}
