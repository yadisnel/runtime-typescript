//! The `module::` codes of `contracts/resolution.md` and of `contracts/api-workspaces.md`, and
//! the `route::` codes of the router.

/// A module of the toolchain's `std/` that does not exist.
pub const UNKNOWN_STD: &str = "module::unknown-std";
/// An `rtx:` module without `[features] rtx = true`.
pub const RTX_DISABLED: &str = "module::rtx-disabled";
/// A package or crate that `rt.toml` does not declare.
pub const NOT_DECLARED: &str = "module::not-declared";
/// A file that does not exist.
pub const NOT_FOUND: &str = "module::not-found";
/// Two files that a specifier without extension names.
pub const AMBIGUOUS: &str = "module::ambiguous";
/// A file whose name matches only when case is ignored.
pub const CASE_MISMATCH: &str = "module::case-mismatch";
/// A file outside the root of the importing module.
pub const OUTSIDE_PROJECT: &str = "module::outside-project";
/// A path a package does not export.
pub const NOT_EXPORTED: &str = "module::not-exported";
/// An export marked `@internal` used outside its package.
pub const INTERNAL: &str = "module::internal";
/// An import against a rule of `[boundaries]` or `[workspace.boundaries]`.
pub const BOUNDARY: &str = "module::boundary";
/// Packages of a workspace that import each other.
pub const PACKAGE_CYCLE: &str = "module::package-cycle";
/// A scheme rt does not resolve.
pub const UNSUPPORTED_SCHEME: &str = "module::unsupported-scheme";
/// An extension rt does not import.
pub const UNSUPPORTED_EXTENSION: &str = rtc_syntax::ext::UNSUPPORTED_EXTENSION;
/// An import of a server-only module into code that reaches the browser.
pub const SERVER_IN_CLIENT: &str = "module::server-in-client";
/// A certain read of a binding before the module that declares it has run.
pub const TDZ_CERTAIN: &str = "module::tdz-certain";
/// A route file that exports no function for a method.
pub const ROUTE_EMPTY: &str = "route::empty";
/// An export of a route file with the name of a method that the router cannot call.
pub const ROUTE_HANDLER: &str = "route::handler";
/// A `sitemap.ts`, `robots.ts` or `manifest.ts` without a function by default that gives what it is for.
pub const ROUTE_SITE_FILE: &str = "route::site-file";
/// A page, a layout or an error page without a component, or with an export that is not of a page.
pub const ROUTE_PAGE: &str = "route::page";
/// What needs a server in a site that is only files.
pub const BUILD_STATIC: &str = "build::static";
/// A `middleware.ts` that exports nothing by default.
pub const ROUTE_MIDDLEWARE: &str = "route::middleware";
/// A folder of a host that is out of its place, or whose host the project does not have.
pub const ROUTE_HOST: &str = "route::host";
/// A route whose address is of the runtime.
pub const ROUTE_RESERVED: &str = "route::reserved";
/// A folder `@name` that no layout can get.
pub const ROUTE_SLOT: &str = "route::slot";
/// An intercepting page that no layout can show, or whose address has no page.
pub const ROUTE_INTERCEPT: &str = "route::intercept";
/// A call of `asset` whose path the build cannot read, or that is outside `assets/`.
pub const ASSET_PATH: &str = "asset::path";
/// A `Script` with `beforeInteractive` outside the first layout.
pub const UI_SCRIPT_PLACE: &str = "ui::script-place";
