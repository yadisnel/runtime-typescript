// `manifest.ts`: the manifest of a web application (068 FR-004), with the names of the W3C.

/** How much of the browser an installed application shows. */
export type DisplayMode = "fullscreen" | "standalone" | "minimal-ui" | "browser";

/** An image of a web application manifest. */
export interface ManifestImage {
  src: string;
  /** As `192x192`, several with a space between them, or `any`. */
  sizes?: string;
  type?: string;
  /** `any`, `maskable` or `monochrome`, or several with a space between them. */
  purpose?: string;
}

/** A picture of the application for the dialog that installs it. */
export interface ManifestScreenshot extends ManifestImage {
  label?: string;
  form_factor?: "narrow" | "wide";
}

/** A page that the icon of an installed application opens from its menu. */
export interface ManifestShortcut {
  name: string;
  short_name?: string;
  description?: string;
  url: string;
  icons?: ManifestImage[];
}

/**
 * What a browser needs to install the site as an application, which `manifest.ts` gives.
 * @example
 * ```ts
 * export default function manifest(): WebAppManifest {
 *   return { name: "Shop", start_url: "/", display: "standalone" };
 * }
 * ```
 */
export interface WebAppManifest {
  name: string;
  short_name?: string;
  description?: string;
  id?: string;
  start_url?: string;
  scope?: string;
  display?: DisplayMode;
  orientation?:
    | "any"
    | "natural"
    | "landscape"
    | "landscape-primary"
    | "landscape-secondary"
    | "portrait"
    | "portrait-primary"
    | "portrait-secondary";
  background_color?: string;
  theme_color?: string;
  lang?: string;
  dir?: "ltr" | "rtl" | "auto";
  categories?: string[];
  icons?: ManifestImage[];
  screenshots?: ManifestScreenshot[];
  shortcuts?: ManifestShortcut[];
}

export const MANIFEST_TYPE = "application/manifest+json";

/** The text of `/manifest.webmanifest`. */
export function manifestText(manifest: WebAppManifest): string {
  return JSON.stringify(manifest);
}
