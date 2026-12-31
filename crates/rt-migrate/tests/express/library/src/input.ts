import { z } from "zod";

export const newAuthorSchema = z.object({
  name: z.string().min(1).max(80),
});

export const newBookSchema = z.object({
  title: z.string().min(1).max(200),
  authorId: z.number().int().positive(),
  pages: z.number().int().min(1).nullable(),
});

export type NewBook = z.infer<typeof newBookSchema>;
