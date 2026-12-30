import { type JSX, Suspense } from "rt:ui";

async function Slow(): Promise<JSX.Element> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 200);
  });
  return <b>late</b>;
}

export default function Page(): JSX.Element {
  return <Suspense fallback={<i>wait</i>}><Slow /></Suspense>;
}
