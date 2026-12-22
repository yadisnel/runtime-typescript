import { notFound, useRouter } from "rt:ui";

export function leave(): void {
  useRouter().back();
}

export function missing(): never {
  return notFound();
}
