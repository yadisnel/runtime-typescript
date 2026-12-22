import { z } from "zod";

const User = z.object({ name: z.string().min(1), email: z.string().email() });

export function read(value: unknown): string {
  return User.parse(value).name;
}
