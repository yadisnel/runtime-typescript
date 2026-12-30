// The `JSX` namespace of `rt:ui` (042 `contracts/api-rt-ui.md`), with the elements that the programs of the suites use.

import type { HashMap } from "rt:collections";

export declare namespace JSX {
  type Element = { readonly html: string } | string | number | boolean | null | undefined | Element[];
  type Child = Element | Promise<Element> | readonly Child[];

  interface HTMLAttributes {
    id?: string;
    class?: string;
    className?: string;
    style?: string | HashMap<string, string | number>;
    title?: string;
    lang?: string;
    role?: string;
    hidden?: boolean;
    tabIndex?: number;
    children?: Element;
    onClick?: (event: MouseEvent) => void;
    onInput?: (event: InputEvent) => void;
    onChange?: (event: Event) => void;
    onSubmit?: (event: SubmitEvent) => void;
    onKeyDown?: (event: KeyboardEvent) => void;
  }
  interface AnchorHTMLAttributes extends HTMLAttributes { href?: string; target?: string; rel?: string }
  interface ButtonHTMLAttributes extends HTMLAttributes { type?: "button" | "submit" | "reset"; disabled?: boolean; name?: string; value?: string }
  interface FormHTMLAttributes extends HTMLAttributes { method?: "get" | "post"; enctype?: string }
  interface ImgHTMLAttributes extends HTMLAttributes { src?: string; alt?: string; width?: number; height?: number }
  interface InputHTMLAttributes extends HTMLAttributes { type?: string; name?: string; value?: string; checked?: boolean; required?: boolean; disabled?: boolean; placeholder?: string }
  interface LabelHTMLAttributes extends HTMLAttributes { for?: string }
  interface LinkHTMLAttributes extends HTMLAttributes { rel?: string; href?: string; src?: string; type?: string }
  interface MetaHTMLAttributes extends HTMLAttributes { name?: string; content?: string; charset?: string; property?: string }

  interface IntrinsicElements {
    a: AnchorHTMLAttributes;
    article: HTMLAttributes;
    aside: HTMLAttributes;
    body: HTMLAttributes;
    br: HTMLAttributes;
    button: ButtonHTMLAttributes;
    code: HTMLAttributes;
    dd: HTMLAttributes;
    div: HTMLAttributes;
    dl: HTMLAttributes;
    dt: HTMLAttributes;
    em: HTMLAttributes;
    fieldset: HTMLAttributes;
    footer: HTMLAttributes;
    form: FormHTMLAttributes;
    h1: HTMLAttributes;
    h2: HTMLAttributes;
    h3: HTMLAttributes;
    h4: HTMLAttributes;
    h5: HTMLAttributes;
    h6: HTMLAttributes;
    head: HTMLAttributes;
    header: HTMLAttributes;
    hr: HTMLAttributes;
    html: HTMLAttributes;
    i: HTMLAttributes;
    img: ImgHTMLAttributes;
    input: InputHTMLAttributes;
    label: LabelHTMLAttributes;
    legend: HTMLAttributes;
    li: HTMLAttributes;
    link: LinkHTMLAttributes;
    main: HTMLAttributes;
    meta: MetaHTMLAttributes;
    nav: HTMLAttributes;
    ol: HTMLAttributes;
    option: InputHTMLAttributes;
    p: HTMLAttributes;
    pre: HTMLAttributes;
    script: LinkHTMLAttributes;
    section: HTMLAttributes;
    select: InputHTMLAttributes;
    small: HTMLAttributes;
    span: HTMLAttributes;
    strong: HTMLAttributes;
    style: HTMLAttributes;
    table: HTMLAttributes;
    tbody: HTMLAttributes;
    td: HTMLAttributes;
    textarea: InputHTMLAttributes;
    tfoot: HTMLAttributes;
    th: HTMLAttributes;
    thead: HTMLAttributes;
    time: HTMLAttributes;
    title: HTMLAttributes;
    tr: HTMLAttributes;
    ul: HTMLAttributes;
    video: HTMLAttributes;
  }
}
