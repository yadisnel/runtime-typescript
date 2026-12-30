import { type JSX, Meta } from "rt:ui";

export default function App({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <>
        <Meta name="application-name" content="Journal" />
      <nav>
        <a href="/">Journal</a>
        <a href="/search">Search</a>
      </nav>
      {children}
    </>
  );
}
