+++
severity = "error"
summary = "`next/navigation` or `next/router` is imported."
help = "Import `useRouter`, `usePathname`, `useSearchParams`, `useParams` and `notFound` from `rt:ui`, and `redirect` from `rt:http`."
+++

The functions have the same names in rt. `usePathname`, `useSearchParams` and `useParams` give a function that reads the current value, as a signal does.

```ts wrong
import { useRouter } from "next/navigation";
export function leave(): void {
  useRouter().back();
}
```

```ts right
import { useRouter } from "rt:ui";
export function leave(): void {
  useRouter().back();
}
```
