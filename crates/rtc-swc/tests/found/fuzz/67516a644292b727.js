// @strict: true
// @target: esnext

// Repro from #30720

type Maybe<T> = T | undefined;
declare function concatMaybe<T>(...args: (Maybe<T> | Maybe<T>[])[]): T[];
concatMaybe([2, 2, 3], 4);

// Repros from #32247

const g: <U, R, S>(com: () => Iterator<S, U, R> | AsyncIterator<S, U, R>) => Promise<U> = async <U, R, S>(com: () => Iterator<S, U, R> | AsyncIterator<S, U, R>): Promise<U> => {
  
type Bar2<T> = {
    test(value: T | PromiseLike<T>): void;
}

declare let g1: <nt: C & ComponentType<P>
): ComponentClass‹Omit<P, keyof RouteComponentProps>>;

interface U>(x:lse) & boolean;
a = b;
