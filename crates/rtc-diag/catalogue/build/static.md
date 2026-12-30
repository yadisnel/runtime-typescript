+++
severity = "error"
summary = "`rt build --static` finds something that needs a server."
help = "Take it out of the site, or build the program with `rt build` and run it."
+++

`rt build --static` writes a site as files for a host that runs no program. The build makes each page once, and everybody
gets the same one, so nothing can depend on a request. These need the program that `rt build` makes:

- a route that exports a function for a method, such as `GET` or `POST`;
- a middleware;
- a query, an action, a form or a stream of a `*.server.ts` file;
- a page with `prerender = false`;
- an `opengraph-image.tsx`, whose PNG can be in `public/`;
- a route of a host, since the files are those of one site.
