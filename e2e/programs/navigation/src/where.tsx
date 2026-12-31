import {
  island,
  type JSX,
  navigate,
  signal,
  useParams,
  usePathname,
  useRouter,
  useSearchParams,
} from "rt:ui";

interface Query {
  page?: i32;
  tags?: string[];
}

/** What an island knows of the page, wherever it is, and a state of its own. */
export const Where = island(({ of }: { of: string }): JSX.Element => {
  const path = usePathname();
  const query = useSearchParams<Query>();
  const params = useParams<{ team?: string; id?: string }>();
  const [count, setCount] = signal(0);
  return (
    <p id={`where-${of}`}>
      <button onClick={() => setCount((before) => before + 1)}>{count()}</button>
      <output>
        {path()} {params().team ?? "-"} {params().id ?? "-"} {query().page ?? 0} {(
          query().tags ?? []
        ).join("+")}
      </output>
    </p>
  );
});

/** What an island does with the router. */
export const Moves = island((): JSX.Element => {
  const router = useRouter();
  return (
    <p id="moves">
      <button id="refresh" onClick={() => void router.refresh()}>refresh</button>
      <button id="replace" onClick={() => void navigate("/teams/red", { replace: true })}>
        replace
      </button>
      <button id="keep" onClick={() => void router.navigate("/teams/red", { scroll: false })}>
        keep
      </button>
      <button id="outside" onClick={() => void navigate("data:text/plain,outside")}>outside</button>
    </p>
  );
});
