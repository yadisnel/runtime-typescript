// The exports of `rt:ui` as its contracts declare them, for the programs of the suites until `std/ui` exists.

import type { HashMap } from "rt:collections";
import type { JSX } from "rt:ui/jsx-runtime";
import type { Action, AnyAction, Ctx, Query, Stream } from "rt:http";

export declare function signal<T>(initial: T, options?: { equals?: (a: T, b: T) => boolean }): [get: () => T, set: (v: T | ((prev: T) => T)) => void];

export declare function computed<T>(f: () => T): () => T;

export declare function effect(f: () => void | (() => void)): void;

export declare function batch<T>(f: () => T): T;

export declare function untrack<T>(f: () => T): T;

export declare function onMount(f: () => void | (() => void)): void;

export declare function onCleanup(f: () => void): void;

export declare function store<T extends object>(initial: T): [state: T, set: SetStoreFunction<T>];

export declare function resource<T, S>(source: () => S, fetcher: (s: S) => Promise<T>): Resource<T>;

export declare function createContext<T>(defaultValue: T): Context<T>;

export declare function useContext<T>(ctx: Context<T>): T;

export declare function Suspense(props: { fallback: JSX.Element; children: JSX.Element }): JSX.Element;

export declare function ErrorBoundary(props: { fallback: (e: Error, reset: () => void) => JSX.Element; children: JSX.Element }): JSX.Element;

export declare function Show<T>(props: { when: T | undefined | null | false; fallback?: JSX.Element; children: JSX.Element | ((v: NonNullable<T>) => JSX.Element) }): JSX.Element;

export declare function For<T>(props: { each: readonly T[]; fallback?: JSX.Element; key?: (v: T) => string | i64; children: (v: T, i: () => i64) => JSX.Element }): JSX.Element;

export declare function Switch(props: { fallback?: JSX.Element; children: JSX.Element }): JSX.Element;

export declare function Match<T>(props: { when: T; children: JSX.Element }): JSX.Element;

export declare function Dynamic<P, E extends JSX.Child>(props: { component: (props: P) => E } & P): E;

export declare function Portal(props: { mount?: string; children: JSX.Element }): JSX.Element;

export declare function Head(props: { children: JSX.Element }): JSX.Element;

export declare function Title(props: { children: string }): JSX.Element;

export declare function Meta(props: JSX.MetaHTMLAttributes): JSX.Element;

export declare function Form(props: { action: AnyAction } & Omit<JSX.FormHTMLAttributes, "action" | "method">): JSX.Element;

export declare function unsafeHTML(html: string): JSX.Element;

export type Layout = Component<{ children: JSX.Element; ctx: Ctx }>;

export interface ErrorPageProps { readonly error: Error; readonly status: i32; readonly ctx: Ctx }

export type Page<D> = Component<{ data: D; ctx: Ctx }>;

export type Loader<P extends object, D> = (ctx: Ctx<P>) => D | Promise<D>;

export declare function render(element: JSX.Element, options?: { status?: i32; headers?: HeadersInit; ctx?: Ctx; stream?: boolean }): Response;

export declare function renderToString(element: JSX.Element): Promise<string>;

export declare function island<P extends Serializable>(component: Component<P>, options?: { load?: "load" | "visible" | "idle" | "interaction" | "never"; name?: string }): Component<P>;

export declare function claim(id: string): HTMLElement;

export interface ActionState<O> { pending: () => boolean; error: () => Error | undefined; result: () => O | undefined }
export type ActionCall<I, O> = [call: (input: I) => Promise<O>, state: ActionState<O>];
export declare function useAction<I, O>(action: Action<I, O>): ActionCall<I, O>;

export declare function useQuery<I, O>(query: Query<I, O>, input: () => I): Resource<O>;

export declare function useStream<I, O>(stream: Stream<I, O>, input: () => I): () => O[];

export declare function navigate(url: string, options?: { replace?: boolean }): Promise<void>;

export declare function Link(props: { href: TypedHref; prefetch?: "viewport" | "hover" | "none"; replace?: boolean; scroll?: boolean; viewTransition?: boolean; children: JSX.Element } & JSX.AnchorHTMLAttributes): JSX.Element;

export type TypedHref = RoutePath | `${RoutePath}?${string}` | `${RoutePath}#${string}`;

export declare function href<P extends RoutePattern>(pattern: P, params: ParamsOf<P>, query?: HashMap<string, string | i64>): TypedHref;

export declare function useRouter(): { navigate(href: TypedHref, options?: { replace?: boolean; scroll?: boolean }): Promise<void>; back(): void; forward(): void; refresh(): Promise<void>; prefetch(href: TypedHref): void };

export declare function usePathname(): () => string;

export declare function useSearchParams<Q>(): () => Q;

export declare function useParams<P extends object>(): () => P;

export declare function notFound(): never;

export declare function forbidden(): never;

export declare function unauthorized(): never;

export declare function jsonLd<T extends SchemaOrgThing>(data: T): JSX.Element;

export declare function ImageResponse(element: JSX.Element, options: { width: i32; height: i32; fonts?: FontAsset[] }): Promise<Response>;

export declare function Image(props: { src: ImageAsset; alt: string; sizes?: string; widths?: i32[]; loading?: "lazy" | "eager"; priority?: boolean; placeholder?: "blur" | "none" } & Omit<JSX.ImgHTMLAttributes, "alt" | "src" | "srcSet">): JSX.Element;

export declare function Font(props: { font: FontAsset; display?: "swap" | "optional" }): JSX.Element;

export declare function asset(path: string): AssetRef;
export declare function asset(file: AssetRef): AssetRef;

export declare function Script(props: { src?: string; strategy?: "beforeInteractive" | "afterInteractive" | "lazyOnload" | "idle"; integrity?: string; children?: string }): JSX.Element;

export declare function useActionState<I, O, S>(action: Action<I, O>, initial: S, reduce?: (state: S, result: O) => S): [state: () => S, submit: (input: I | FormData) => Promise<void>, pending: () => boolean];

export declare function useOptimistic<S, A>(state: () => S, apply: (state: S, change: A) => S): [optimistic: () => S, add: (change: A) => void];

export declare function useFormStatus(): { pending: () => boolean; data: () => FormData | null; method: () => string };

export declare function Field(props: { name: string; label: string } & JSX.InputHTMLAttributes): JSX.Element;

export declare function uploadProgress(form: () => HTMLFormElement | null): () => { loaded: i64; total: i64 } | null;

// What the contracts name and do not declare.

export type { JSX };
export type Component<P> = (props: P) => JSX.Element;
export interface Context<T> { readonly defaultValue: T }
interface ResourceState {
  loading: () => boolean;
  error: () => Error | undefined;
  refetch: () => Promise<void>;
}
type Resource<T> = [get: () => T, state: ResourceState];
export type { Resource, ResourceState };
export type SetStoreFunction<T extends object> = (change: (state: T) => void) => void;
type Serializable = unknown;
// `rt` generates the routes of an application from its files; without them any path is one.
type RoutePath = string;
type RoutePattern = string;
type ParamsOf<P extends RoutePattern> = Record<P extends string ? string : never, string | i64>;
interface SchemaOrgThing { readonly "@type": string }
interface AssetRef { readonly url: string; readonly type: string }
interface ImageAsset extends AssetRef { readonly width: i32; readonly height: i32; readonly blur: string | null; readonly sources: readonly { readonly type: string; readonly width: i32; readonly url: string }[] }
interface FontAsset { readonly family: string; readonly url: string; readonly weight: string; readonly style: string }
