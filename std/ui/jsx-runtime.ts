import type { Child as Inside, Element as Shown } from "./html.ts";
// The types of JSX (042 `contracts/api-rt-ui.md`): the elements of HTML and SVG with their attributes. A module with
// elements imports this one without writing it.
import "./elements.ts";
import type { StyleProperties } from "./style.ts";

export declare namespace JSX {
  type Element = Shown;

  /** What a component gives and what goes inside a tag. */
  type Child = Inside;

  /** The attributes of every element. */
  interface GlobalAttributes {
    children?: Element;
    style?: string | StyleProperties;
    tabIndex?: number;
    hidden?: boolean;
    inert?: boolean;
    autoFocus?: boolean;
    itemscope?: boolean;
    contentEditable?: boolean | "true" | "false";
    draggable?: boolean | "true" | "false";
    spellCheck?: boolean | "true" | "false";
    translate?: "yes" | "no";
    id?: string;
    class?: string;
    className?: string;
    title?: string;
    lang?: string;
    dir?: string;
    role?: string;
    slot?: string;
    part?: string;
    is?: string;
    itemid?: string;
    itemprop?: string;
    itemref?: string;
    itemtype?: string;
    nonce?: string;
    accessKey?: string;
    enterKeyHint?: string;
    inputMode?: string;
    popover?: string;
    "aria-activedescendant"?: string;
    "aria-atomic"?: boolean | string;
    "aria-autocomplete"?: string;
    "aria-braillelabel"?: string;
    "aria-brailleroledescription"?: string;
    "aria-busy"?: boolean | string;
    "aria-checked"?: boolean | string;
    "aria-colcount"?: string | number;
    "aria-colindex"?: string | number;
    "aria-colindextext"?: string;
    "aria-colspan"?: string | number;
    "aria-controls"?: string;
    "aria-current"?: boolean | string;
    "aria-describedby"?: string;
    "aria-description"?: string;
    "aria-details"?: string;
    "aria-disabled"?: boolean | string;
    "aria-errormessage"?: string;
    "aria-expanded"?: boolean | string;
    "aria-flowto"?: string;
    "aria-haspopup"?: boolean | string;
    "aria-hidden"?: boolean | string;
    "aria-invalid"?: boolean | string;
    "aria-keyshortcuts"?: string;
    "aria-label"?: string;
    "aria-labelledby"?: string;
    "aria-level"?: string | number;
    "aria-live"?: string;
    "aria-modal"?: boolean | string;
    "aria-multiline"?: boolean | string;
    "aria-multiselectable"?: boolean | string;
    "aria-orientation"?: string;
    "aria-owns"?: string;
    "aria-placeholder"?: string;
    "aria-posinset"?: string | number;
    "aria-pressed"?: boolean | string;
    "aria-readonly"?: boolean | string;
    "aria-relevant"?: string;
    "aria-required"?: boolean | string;
    "aria-roledescription"?: string;
    "aria-rowcount"?: string | number;
    "aria-rowindex"?: string | number;
    "aria-rowindextext"?: string;
    "aria-rowspan"?: string | number;
    "aria-selected"?: boolean | string;
    "aria-setsize"?: string | number;
    "aria-sort"?: string;
    "aria-valuemax"?: string | number;
    "aria-valuemin"?: string | number;
    "aria-valuenow"?: string | number;
    "aria-valuetext"?: string;
  }

  /** The handlers of the events of the browser, which only an island has. */
  interface HTMLAttributes extends GlobalAttributes {
    onClick?: (event: MouseEvent) => void;
    onDblClick?: (event: MouseEvent) => void;
    onMouseDown?: (event: MouseEvent) => void;
    onMouseUp?: (event: MouseEvent) => void;
    onMouseEnter?: (event: MouseEvent) => void;
    onMouseLeave?: (event: MouseEvent) => void;
    onMouseMove?: (event: MouseEvent) => void;
    onInput?: (event: InputEvent) => void;
    onChange?: (event: Event) => void;
    onSubmit?: (event: SubmitEvent) => void;
    onReset?: (event: Event) => void;
    onFocus?: (event: Event) => void;
    onBlur?: (event: Event) => void;
    onKeyDown?: (event: KeyboardEvent) => void;
    onKeyUp?: (event: KeyboardEvent) => void;
    onPointerDown?: (event: MouseEvent) => void;
    onPointerUp?: (event: MouseEvent) => void;
    onPointerMove?: (event: MouseEvent) => void;
    onScroll?: (event: Event) => void;
    onToggle?: (event: Event) => void;
    onLoad?: (event: Event) => void;
    onError?: (event: Event) => void;
  }

  interface AnchorHTMLAttributes extends HTMLAttributes {
    download?: string | number;
    ping?: string;
    href?: string;
    hreflang?: string;
    rel?: string;
    target?: string;
    type?: string;
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
  }

  interface AreaHTMLAttributes extends HTMLAttributes {
    alt?: string;
    coords?: string;
    download?: string | number;
    href?: string;
    ping?: string;
    rel?: string;
    shape?: string;
    target?: string;
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
  }

  interface BaseHTMLAttributes extends HTMLAttributes {
    href?: string;
    target?: string;
  }

  interface ButtonHTMLAttributes extends HTMLAttributes {
    disabled?: boolean;
    form?: string;
    formAction?: string;
    formEncType?: string;
    formMethod?: string;
    formNoValidate?: boolean;
    formTarget?: string;
    name?: string;
    type?: string;
    value?: string | number;
    popovertarget?: string;
    popovertargetaction?: string;
  }

  interface CanvasHTMLAttributes extends HTMLAttributes {
    height?: string | number;
    width?: string | number;
  }

  interface ChangeHTMLAttributes extends HTMLAttributes {
    cite?: string;
    dateTime?: string;
  }

  interface ColHTMLAttributes extends HTMLAttributes {
    span?: string | number;
  }

  interface DataHTMLAttributes extends HTMLAttributes {
    value?: string | number;
  }

  interface DetailsHTMLAttributes extends HTMLAttributes {
    open?: boolean;
    name?: string;
  }

  interface DialogHTMLAttributes extends HTMLAttributes {
    open?: boolean;
  }

  interface EmbedHTMLAttributes extends HTMLAttributes {
    height?: string | number;
    src?: string;
    type?: string;
    width?: string | number;
  }

  interface FieldsetHTMLAttributes extends HTMLAttributes {
    disabled?: boolean;
    form?: string;
    name?: string;
  }

  interface FormHTMLAttributes extends HTMLAttributes {
    action?: string;
    autoComplete?: string;
    encType?: string;
    method?: string;
    name?: string;
    noValidate?: boolean;
    rel?: string;
    target?: string;
  }

  interface HtmlHTMLAttributes extends HTMLAttributes {
    xmlns?: string;
  }

  interface IframeHTMLAttributes extends HTMLAttributes {
    allow?: string;
    allowFullScreen?: boolean;
    height?: string | number;
    loading?: "lazy" | "eager";
    name?: string;
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
    sandbox?: string;
    src?: string;
    width?: string | number;
  }

  interface ImgHTMLAttributes extends HTMLAttributes {
    alt?: string;
    crossOrigin?: "anonymous" | "use-credentials" | "";
    decoding?: string;
    fetchPriority?: "high" | "low" | "auto";
    height?: string | number;
    isMap?: boolean;
    loading?: "lazy" | "eager";
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
    sizes?: string;
    src?: string;
    srcSet?: string;
    useMap?: string;
    width?: string | number;
  }

  interface InputHTMLAttributes extends HTMLAttributes {
    accept?: string;
    alt?: string;
    autoComplete?: string;
    capture?: boolean;
    checked?: boolean;
    disabled?: boolean;
    form?: string;
    formAction?: string;
    formEncType?: string;
    formMethod?: string;
    formNoValidate?: boolean;
    formTarget?: string;
    height?: string | number;
    list?: string;
    max?: string | number;
    maxLength?: string | number;
    min?: string | number;
    minLength?: string | number;
    multiple?: boolean;
    name?: string;
    pattern?: string;
    placeholder?: string;
    readOnly?: boolean;
    required?: boolean;
    size?: string | number;
    src?: string;
    step?: string | number;
    type?: string;
    value?: string | number;
    width?: string | number;
  }

  interface LabelHTMLAttributes extends HTMLAttributes {
    for?: string;
    htmlFor?: string;
  }

  interface LiHTMLAttributes extends HTMLAttributes {
    value?: string | number;
  }

  interface LinkHTMLAttributes extends HTMLAttributes {
    as?: string;
    crossOrigin?: "anonymous" | "use-credentials" | "";
    fetchPriority?: "high" | "low" | "auto";
    href?: string;
    hreflang?: string;
    integrity?: string;
    media?: string;
    rel?: string;
    sizes?: string;
    type?: string;
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
  }

  interface MapHTMLAttributes extends HTMLAttributes {
    name?: string;
  }

  interface MediaHTMLAttributes extends HTMLAttributes {
    autoPlay?: boolean;
    controls?: boolean;
    loop?: boolean;
    muted?: boolean;
    preload?: string;
    src?: string;
    crossOrigin?: "anonymous" | "use-credentials" | "";
  }

  interface MetaHTMLAttributes extends HTMLAttributes {
    charset?: string;
    content?: string;
    httpEquiv?: string;
    media?: string;
    name?: string;
    property?: string;
  }

  interface MeterHTMLAttributes extends HTMLAttributes {
    form?: string;
    high?: string | number;
    low?: string | number;
    max?: string | number;
    min?: string | number;
    optimum?: string | number;
    value?: string | number;
  }

  interface ObjectHTMLAttributes extends HTMLAttributes {
    data?: string;
    form?: string;
    height?: string | number;
    name?: string;
    type?: string;
    width?: string | number;
  }

  interface OlHTMLAttributes extends HTMLAttributes {
    reversed?: boolean;
    start?: string | number;
    type?: string;
  }

  interface OptGroupHTMLAttributes extends HTMLAttributes {
    disabled?: boolean;
    label?: string;
  }

  interface OptionHTMLAttributes extends HTMLAttributes {
    disabled?: boolean;
    label?: string;
    selected?: boolean;
    value?: string | number;
  }

  interface OutputHTMLAttributes extends HTMLAttributes {
    for?: string;
    form?: string;
    htmlFor?: string;
    name?: string;
  }

  interface ProgressHTMLAttributes extends HTMLAttributes {
    max?: string | number;
    value?: string | number;
  }

  interface QuoteHTMLAttributes extends HTMLAttributes {
    cite?: string;
  }

  interface ScriptHTMLAttributes extends HTMLAttributes {
    async?: boolean;
    crossOrigin?: "anonymous" | "use-credentials" | "";
    defer?: boolean;
    fetchPriority?: "high" | "low" | "auto";
    integrity?: string;
    noModule?: boolean;
    nonce?: string;
    referrerPolicy?:
      | "no-referrer"
      | "no-referrer-when-downgrade"
      | "origin"
      | "origin-when-cross-origin"
      | "same-origin"
      | "strict-origin"
      | "strict-origin-when-cross-origin"
      | "unsafe-url";
    src?: string;
    type?: string;
  }

  interface SelectHTMLAttributes extends HTMLAttributes {
    autoComplete?: string;
    disabled?: boolean;
    form?: string;
    multiple?: boolean;
    name?: string;
    required?: boolean;
    size?: string | number;
  }

  interface SlotHTMLAttributes extends HTMLAttributes {
    name?: string;
  }

  interface SourceHTMLAttributes extends HTMLAttributes {
    height?: string | number;
    media?: string;
    sizes?: string;
    src?: string;
    srcSet?: string;
    type?: string;
    width?: string | number;
  }

  interface StyleHTMLAttributes extends HTMLAttributes {
    media?: string;
    nonce?: string;
  }

  interface TdHTMLAttributes extends HTMLAttributes {
    colSpan?: string | number;
    headers?: string;
    rowSpan?: string | number;
  }

  interface TemplateHTMLAttributes extends HTMLAttributes {
    shadowrootmode?: string;
  }

  interface TextareaHTMLAttributes extends HTMLAttributes {
    autoComplete?: string;
    cols?: string | number;
    disabled?: boolean;
    form?: string;
    maxLength?: string | number;
    minLength?: string | number;
    name?: string;
    placeholder?: string;
    readOnly?: boolean;
    required?: boolean;
    rows?: string | number;
    wrap?: string;
  }

  interface ThHTMLAttributes extends HTMLAttributes {
    abbr?: string;
    colSpan?: string | number;
    headers?: string;
    rowSpan?: string | number;
    scope?: string;
  }

  interface TimeHTMLAttributes extends HTMLAttributes {
    dateTime?: string;
  }

  interface TrackHTMLAttributes extends HTMLAttributes {
    default?: boolean;
    kind?: string;
    label?: string;
    src?: string;
    srcLang?: string;
  }

  interface VideoHTMLAttributes extends HTMLAttributes {
    autoPlay?: boolean;
    controls?: boolean;
    crossOrigin?: "anonymous" | "use-credentials" | "";
    height?: string | number;
    loop?: boolean;
    muted?: boolean;
    playsInline?: boolean;
    poster?: string;
    preload?: string;
    src?: string;
    width?: string | number;
  }

  interface SVGAttributes extends HTMLAttributes {
    accumulate?: string;
    additive?: string;
    attributeName?: string;
    baseFrequency?: string;
    begin?: string;
    by?: string;
    calcMode?: string;
    "clip-path"?: string;
    "clip-rule"?: string;
    clipPathUnits?: string;
    cx?: string | number;
    cy?: string | number;
    d?: string;
    "dominant-baseline"?: string;
    dur?: string;
    dx?: string | number;
    dy?: string | number;
    end?: string;
    fill?: string;
    "fill-opacity"?: string | number;
    "fill-rule"?: string;
    filter?: string;
    filterUnits?: string;
    "flood-color"?: string;
    "flood-opacity"?: string | number;
    "font-family"?: string;
    "font-size"?: string | number;
    "font-weight"?: string | number;
    from?: string;
    fx?: string | number;
    fy?: string | number;
    gradientTransform?: string;
    gradientUnits?: string;
    height?: string | number;
    href?: string;
    in?: string;
    in2?: string;
    k1?: string | number;
    k2?: string | number;
    k3?: string | number;
    k4?: string | number;
    keySplines?: string;
    keyTimes?: string;
    lengthAdjust?: string;
    "marker-end"?: string;
    "marker-mid"?: string;
    "marker-start"?: string;
    markerHeight?: string | number;
    markerUnits?: string;
    markerWidth?: string | number;
    mask?: string;
    maskContentUnits?: string;
    maskUnits?: string;
    mode?: string;
    numOctaves?: string | number;
    offset?: string | number;
    opacity?: string | number;
    operator?: string;
    orient?: string;
    pathLength?: string | number;
    patternContentUnits?: string;
    patternTransform?: string;
    patternUnits?: string;
    points?: string;
    preserveAspectRatio?: string;
    primitiveUnits?: string;
    r?: string | number;
    radius?: string | number;
    refX?: string | number;
    refY?: string | number;
    repeatCount?: string | number;
    repeatDur?: string;
    result?: string;
    rotate?: string | number;
    rx?: string | number;
    ry?: string | number;
    scale?: string | number;
    seed?: string | number;
    spreadMethod?: string;
    startOffset?: string | number;
    stdDeviation?: string | number;
    "stop-color"?: string;
    "stop-opacity"?: string | number;
    stroke?: string;
    "stroke-dasharray"?: string | number;
    "stroke-dashoffset"?: string | number;
    "stroke-linecap"?: string;
    "stroke-linejoin"?: string;
    "stroke-miterlimit"?: string | number;
    "stroke-opacity"?: string | number;
    "stroke-width"?: string | number;
    tableValues?: string;
    "text-anchor"?: string;
    textLength?: string | number;
    to?: string;
    transform?: string;
    type?: string;
    values?: string;
    "vector-effect"?: string;
    version?: string;
    viewBox?: string;
    width?: string | number;
    x?: string | number;
    x1?: string | number;
    x2?: string | number;
    xmlns?: string;
    y?: string | number;
    y1?: string | number;
    y2?: string | number;
    z?: string | number;
  }

  interface IntrinsicElements {
    a: AnchorHTMLAttributes;
    abbr: HTMLAttributes;
    address: HTMLAttributes;
    animate: SVGAttributes;
    animateMotion: SVGAttributes;
    animateTransform: SVGAttributes;
    area: AreaHTMLAttributes;
    article: HTMLAttributes;
    aside: HTMLAttributes;
    audio: MediaHTMLAttributes;
    b: HTMLAttributes;
    base: BaseHTMLAttributes;
    bdi: HTMLAttributes;
    bdo: HTMLAttributes;
    blockquote: QuoteHTMLAttributes;
    body: HTMLAttributes;
    br: HTMLAttributes;
    button: ButtonHTMLAttributes;
    canvas: CanvasHTMLAttributes;
    circle: SVGAttributes;
    cite: HTMLAttributes;
    clipPath: SVGAttributes;
    code: HTMLAttributes;
    col: ColHTMLAttributes;
    colgroup: ColHTMLAttributes;
    data: DataHTMLAttributes;
    datalist: HTMLAttributes;
    dd: HTMLAttributes;
    defs: SVGAttributes;
    del: ChangeHTMLAttributes;
    desc: SVGAttributes;
    details: DetailsHTMLAttributes;
    dfn: HTMLAttributes;
    dialog: DialogHTMLAttributes;
    div: HTMLAttributes;
    dl: HTMLAttributes;
    dt: HTMLAttributes;
    ellipse: SVGAttributes;
    em: HTMLAttributes;
    embed: EmbedHTMLAttributes;
    feBlend: SVGAttributes;
    feColorMatrix: SVGAttributes;
    feComponentTransfer: SVGAttributes;
    feComposite: SVGAttributes;
    feConvolveMatrix: SVGAttributes;
    feDiffuseLighting: SVGAttributes;
    feDisplacementMap: SVGAttributes;
    feDropShadow: SVGAttributes;
    feFlood: SVGAttributes;
    feFuncA: SVGAttributes;
    feFuncB: SVGAttributes;
    feFuncG: SVGAttributes;
    feFuncR: SVGAttributes;
    feGaussianBlur: SVGAttributes;
    feImage: SVGAttributes;
    feMerge: SVGAttributes;
    feMergeNode: SVGAttributes;
    feMorphology: SVGAttributes;
    feOffset: SVGAttributes;
    fePointLight: SVGAttributes;
    feSpecularLighting: SVGAttributes;
    feSpotLight: SVGAttributes;
    feTile: SVGAttributes;
    feTurbulence: SVGAttributes;
    fieldset: FieldsetHTMLAttributes;
    figcaption: HTMLAttributes;
    figure: HTMLAttributes;
    filter: SVGAttributes;
    footer: HTMLAttributes;
    foreignObject: SVGAttributes;
    form: FormHTMLAttributes;
    g: SVGAttributes;
    h1: HTMLAttributes;
    h2: HTMLAttributes;
    h3: HTMLAttributes;
    h4: HTMLAttributes;
    h5: HTMLAttributes;
    h6: HTMLAttributes;
    head: HTMLAttributes;
    header: HTMLAttributes;
    hgroup: HTMLAttributes;
    hr: HTMLAttributes;
    html: HtmlHTMLAttributes;
    i: HTMLAttributes;
    iframe: IframeHTMLAttributes;
    image: SVGAttributes;
    img: ImgHTMLAttributes;
    input: InputHTMLAttributes;
    ins: ChangeHTMLAttributes;
    kbd: HTMLAttributes;
    label: LabelHTMLAttributes;
    legend: HTMLAttributes;
    li: LiHTMLAttributes;
    line: SVGAttributes;
    linearGradient: SVGAttributes;
    link: LinkHTMLAttributes;
    main: HTMLAttributes;
    map: MapHTMLAttributes;
    mark: HTMLAttributes;
    marker: SVGAttributes;
    mask: SVGAttributes;
    menu: HTMLAttributes;
    meta: MetaHTMLAttributes;
    metadata: SVGAttributes;
    meter: MeterHTMLAttributes;
    mpath: SVGAttributes;
    nav: HTMLAttributes;
    noscript: HTMLAttributes;
    object: ObjectHTMLAttributes;
    ol: OlHTMLAttributes;
    optgroup: OptGroupHTMLAttributes;
    option: OptionHTMLAttributes;
    output: OutputHTMLAttributes;
    p: HTMLAttributes;
    path: SVGAttributes;
    pattern: SVGAttributes;
    picture: HTMLAttributes;
    polygon: SVGAttributes;
    polyline: SVGAttributes;
    pre: HTMLAttributes;
    progress: ProgressHTMLAttributes;
    q: QuoteHTMLAttributes;
    radialGradient: SVGAttributes;
    rect: SVGAttributes;
    rp: HTMLAttributes;
    rt: HTMLAttributes;
    ruby: HTMLAttributes;
    s: HTMLAttributes;
    samp: HTMLAttributes;
    script: ScriptHTMLAttributes;
    search: HTMLAttributes;
    section: HTMLAttributes;
    select: SelectHTMLAttributes;
    set: SVGAttributes;
    slot: SlotHTMLAttributes;
    small: HTMLAttributes;
    source: SourceHTMLAttributes;
    span: HTMLAttributes;
    stop: SVGAttributes;
    strong: HTMLAttributes;
    style: StyleHTMLAttributes;
    sub: HTMLAttributes;
    summary: HTMLAttributes;
    sup: HTMLAttributes;
    svg: SVGAttributes;
    switch: SVGAttributes;
    symbol: SVGAttributes;
    table: HTMLAttributes;
    tbody: HTMLAttributes;
    td: TdHTMLAttributes;
    template: TemplateHTMLAttributes;
    text: SVGAttributes;
    textPath: SVGAttributes;
    textarea: TextareaHTMLAttributes;
    tfoot: HTMLAttributes;
    th: ThHTMLAttributes;
    thead: HTMLAttributes;
    time: TimeHTMLAttributes;
    title: HTMLAttributes;
    tr: HTMLAttributes;
    track: TrackHTMLAttributes;
    tspan: SVGAttributes;
    u: HTMLAttributes;
    ul: HTMLAttributes;
    use: SVGAttributes;
    var: HTMLAttributes;
    video: VideoHTMLAttributes;
    view: SVGAttributes;
    wbr: HTMLAttributes;
  }
}
