import { Link } from "rt:ui";
function Icon() {
  return <svg />;
}
export function bar(name: string, open: boolean, rest: { title: string }) {
  return (
    <nav>
      <button type="button">Close</button>
      <button type="button">{name}</button>
      <button type="button">{open ? "Hide" : "Show"}</button>
      <button type="button" aria-label="Close">
        <svg />
      </button>
      <button type="button">
        <svg>
          <title>Close</title>
        </svg>
      </button>
      <button type="button">
        <Icon />
      </button>
      <button type="button" {...rest} />
      <button type="button" aria-hidden="true" />
      <button type="button">
        <>
          <b>Go</b>
        </>
      </button>
      <a href="/home">
        <img src="/home.svg" alt="Home" />
      </a>
      <a id="top" />
      <Link href="/more">More</Link>
      <div role="button" tabIndex={0}>
        Open
      </div>
      <input type="button" value="Send" />
      <input type="submit" />
    </nav>
  );
}
