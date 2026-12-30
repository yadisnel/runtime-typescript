import type { ErrorPageProps, JSX } from "rt:ui";

export default function Wrong({ error, status }: ErrorPageProps): JSX.Element {
  return <p id="wrong">{status} {error.message}</p>;
}
