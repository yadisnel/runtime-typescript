// The components that write the elements of a text (069 FR-001).
import type { JSX } from "../ui/jsx-runtime.ts";
import type { Component } from "../ui/mod.ts";

/**
 * What writes each element of the texts of a folder and of those inside it: the `components` that its
 * `mdx-components.tsx` exports. An element without a component is written as HTML.
 * @example
 * ```ts
 * export const components: MdxComponents = {
 *   h1: (props) => <h1 class="title">{props.children}</h1>,
 * };
 * ```
 */
export interface MdxComponents {
  a?: Component<JSX.AnchorHTMLAttributes>;
  blockquote?: Component<JSX.QuoteHTMLAttributes>;
  br?: Component<JSX.HTMLAttributes>;
  code?: Component<JSX.HTMLAttributes>;
  del?: Component<JSX.ChangeHTMLAttributes>;
  em?: Component<JSX.HTMLAttributes>;
  h1?: Component<JSX.HTMLAttributes>;
  h2?: Component<JSX.HTMLAttributes>;
  h3?: Component<JSX.HTMLAttributes>;
  h4?: Component<JSX.HTMLAttributes>;
  h5?: Component<JSX.HTMLAttributes>;
  h6?: Component<JSX.HTMLAttributes>;
  hr?: Component<JSX.HTMLAttributes>;
  img?: Component<JSX.ImgHTMLAttributes>;
  input?: Component<JSX.InputHTMLAttributes>;
  li?: Component<JSX.LiHTMLAttributes>;
  ol?: Component<JSX.OlHTMLAttributes>;
  p?: Component<JSX.HTMLAttributes>;
  pre?: Component<JSX.HTMLAttributes>;
  section?: Component<JSX.HTMLAttributes>;
  span?: Component<JSX.HTMLAttributes>;
  strong?: Component<JSX.HTMLAttributes>;
  sup?: Component<JSX.HTMLAttributes>;
  table?: Component<JSX.HTMLAttributes>;
  tbody?: Component<JSX.HTMLAttributes>;
  td?: Component<JSX.TdHTMLAttributes>;
  th?: Component<JSX.ThHTMLAttributes>;
  thead?: Component<JSX.HTMLAttributes>;
  tr?: Component<JSX.HTMLAttributes>;
  ul?: Component<JSX.HTMLAttributes>;
}
