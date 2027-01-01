import { type ErrorPageProps, type JSX, Title } from "rt:ui";

export default function Missing({ status }: ErrorPageProps): JSX.Element {
  return (<main><Title>Missing</Title><h1>missing {status}</h1><template id="summary" /></main>);
}
