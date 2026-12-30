// What a test asks of a browser, which each protocol does in its own way (055 FR-011).

/** Something that the page wrote in its console, or an error that nobody caught. */
interface Line {
  readonly at: number;
  readonly level: string;
  readonly text: string;
}

/** A request of the page. */
interface Exchange {
  readonly at: number;
  readonly method: string;
  readonly url: string;
  /** 0 when there was no answer. */
  readonly status: number;
}

/** What a page tells while it runs. */
export interface Notes {
  readonly lines: Line[];
  readonly exchanges: Exchange[];
}

/** The document that a navigation gave. */
export interface Loaded {
  readonly status: number;
  readonly headers: [string, string][];
}

export interface PageOptions {
  readonly width: i32;
  readonly height: i32;
  readonly locale: string | undefined;
  readonly colorScheme: "light" | "dark";
  readonly javaScript: boolean;
}

/** A page of a browser. */
export interface Tab {
  readonly notes: Notes;
  goto(url: string): Promise<Loaded>;
  /** The value of an expression in the world of rt, which the page does not see: a text of JSON. */
  evaluate(code: string): Promise<string>;
  /** Presses the button of the pointer at a point of the window and releases it. */
  click(x: number, y: number): Promise<void>;
  /** A PNG in base 64. */
  screenshot(isWhole: boolean): Promise<string>;
  close(): Promise<void>;
}

/** A browser that runs. */
export interface Engine {
  readonly name: "chromium" | "firefox";
  /** A group of pages with cookies and storage of their own. */
  group(): Promise<Group>;
}

export interface Group {
  page(options: PageOptions): Promise<Tab>;
  close(): Promise<void>;
}
