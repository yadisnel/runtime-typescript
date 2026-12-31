# Contract: the generated router

`rt build` writes the module `rt:application.ts` for a project with files under `src/routes/` (`routes.md`). Nobody
imports it; its errors are reported at the route file they come from. A project with route files whose `src/main.ts` also
exports an application by default does not compile (`route::two-applications`, at the export).

## What the module has

- an import of each route file and of each `middleware.ts`;
- the decision tree of the patterns (`rtc-resolve`, `route_tree.rs`), the hosts and the list of the routes, each one the
  result of a call of `comptime`: the build makes them, with the confinement of the calls of the project, and they are
  read-only data of the executable. `rt build --explain-comptime` leaves them out;
- a function for each method of each route, which makes the `Ctx` with the type that the handler declares and calls it
  inside its middleware;
- for each page, a call that gives `std/ui/page.ts` its component inside the layouts and the error pages of its folders, its
  `loader` and the metadata of all of them;
- the function `handle`, which the server calls.

`std/web/router.ts` has what does not depend on the project: it walks the tree, and answers 404, 405 and `OPTIONS`.

## From a request to a handler

1. The path is split at each `/`, and then each segment is decoded, so `%2F` in a parameter is a `/` of its value. A `%`
   that encodes nothing, or bytes that are not UTF-8, answer 400 before any middleware runs: such a path has no folder.
2. The host of the URL chooses the routes of its folder `(host=…)`, and those for any host come after them. The tree
   gives the route and the texts of its parameters. A path without a route answers 404. `/a/` is `/a`, and only a
   catch-all gets the empty segment: the server has already redirected the one that `[routing] trailing_slash` does not
   want.
3. The method chooses the function. Without a `HEAD`, `GET` answers and its body is not sent. Without an `OPTIONS`, the
   answer is 204 with `Allow`. Any other method that the route does not export answers 405 with `Allow`, which names the
   methods in the order `GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS`.
4. The texts of the parameters become the type `P` of the `Ctx<P>` of the handler. A text that is no value of its type
   answers 404. A handler whose `P` names a parameter that its pattern does not have, or gives a type that no text has,
   does not compile (`route::parameter`). Neither does a `ctx.query<Q>()` whose `Q` has such a type, nor a layout whose
   `generateMetadata` needs a parameter that one of its pages does not have.
5. The middleware runs from `src/middleware.ts` to the one of the innermost folder, and then the handler. The middleware
   also runs for the answers 404, 405 and `OPTIONS` of the paths under its folder, so a log or a CORS header has them.
   The folder of a path without a route is the one whose pattern has most of its segments. A folder with a group in its
   path, such as `(admin)`, has no pattern of its own, so its middleware runs only for its routes.

## Middleware

A `middleware.ts` exports by default a `Middleware`, or a list of them that run in order and add nothing to the types.
Any other export by default, or a `Middleware` whose `In` has what no step before it sets, does not compile
(`route::middleware`). A handler whose state has what no step sets does not compile either (`route::handler`).

What a handler throws goes through the middleware as the rejection of `next()`, and one that catches it may answer. An
error that nobody catches is answered with a 500, with the headers that `ctx.header` and `ctx.cookies` have added, except
`Content-Type`, `Cache-Control`, `ETag` and `Last-Modified`, which speak of the answer that there is not.

An export of a route file that is a function with the name of a method and is no handler does not compile
(`route::handler`). A route file that exports no method does not compile either (`route::empty`). A page, a layout or an
error page does not compile without a component by default, or with one that wants other props (`route::page`). `sitemap.ts`, `robots.ts` and `manifest.ts` need a default export that
gives their file (`route::site-file`).

## Texts

A path parameter, a value of a query and a field of a form are texts, which become the type that the program declares:

| Type | Texts |
| --- | --- |
| `string`, and the refinements | any text; the refinement is checked after |
| `i8` to `i64`, `u8` to `u64` | decimal digits, with a `-` before them in a signed type, in the range of the type |
| `number`, `f64`, `f32` | a decimal number as JSON writes it |
| `boolean` | `true` and `false` |
| a literal, an enum | the text of the literal, or of the value of the member |
| a union | the first member that has the text, the texts themselves last |
| `T[]` | in a query or a form, every value of the name, in order; in a path, the segments of a catch-all, whose parameter is always a list |
| `T \| undefined`, an optional property | absent when the name is |

`007`, `+7`, `7.0` and ` 7` are no `i64`: two texts of the same number would be two addresses of the same page. A name of a
query that the type does not have is ignored. A name that comes twice for a type that is no list answers 400.

## Problems

A query or a body that does not fit its type answers 400 with `application/problem+json` (RFC 9457): `type` is
`about:blank`, `title` is the text of the status, `status`, and `errors`, a list with the `pointer`, the `code` and the
`detail` of each issue. In a development build, a parameter that answers 404 says in `detail` which one it was.
