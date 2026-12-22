import { notFound, useRouter } from "next/navigation";

export function leave(): void {
  useRouter().back();
}

export function missing(): never {
  return notFound();
}
