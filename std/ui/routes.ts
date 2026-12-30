// The routes of the program, for `Link`, `Form` and `href`. This is what a program without `src/routes/`
// has, where any address may be right. The compiler puts another text in its place for one with routes.

/**
 * What a parameter of a route may be: its text is what goes in the address.
 *
 * @example
 * ```ts
 * import { href } from "rt:ui";
 *
 * const slug: RouteValue = "a post";
 * console.log(href("/blog/:slug", { slug })); // /blog/a%20post
 * ```
 */
export type RouteValue = string | number | i64;

/** The patterns of the routes, such as `/blog/:slug` for `src/routes/blog/[slug].tsx`. */
export type RoutePattern = string;

/** The parameters that the pattern `P` needs. Those of a `[...rest]` are a list, with a value for each segment. */
export type ParamsOf<P extends RoutePattern> = P extends string ? object : never;

/** The addresses of the routes. */
export type RoutePath = string;

/** The `routing.base_path` of `rt.toml`, which is before every address that the browser sees. */
export const BASE_PATH: string = "";

/** The module that follows the links in the browser. The compiler writes it for a program with a `Link`. */
export const ROUTER: string = "";
