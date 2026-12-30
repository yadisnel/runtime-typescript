import type { ErrorPageProps, JSX } from "rt:ui";

export default function Missing({ error, status }: ErrorPageProps): JSX.Element {
  return <p id="missing">{status} {error.message}</p>;
}
