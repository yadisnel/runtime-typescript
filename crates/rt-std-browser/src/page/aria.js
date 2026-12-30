// What WAI-ARIA 1.2 says of its roles and its attributes, for the rules of `accessibility` (055 FR-014).

const words = (text) => text.trim().split(SPACES);

/** The attributes that go on any element. */
const GLOBAL = new Set(words(`
  aria-atomic aria-braillelabel aria-brailleroledescription aria-busy aria-controls aria-current aria-describedby
  aria-description aria-details aria-disabled aria-dropeffect aria-errormessage aria-flowto aria-grabbed aria-haspopup
  aria-hidden aria-invalid aria-keyshortcuts aria-label aria-labelledby aria-live aria-owns aria-relevant
  aria-roledescription
`));

const RANGE = "aria-valuemax aria-valuemin aria-valuenow aria-valuetext";
const SET = "aria-posinset aria-setsize";
const INDEXES = "aria-colindex aria-colindextext aria-colspan aria-rowindex aria-rowindextext aria-rowspan";
const HEADER = `${INDEXES} aria-expanded aria-readonly aria-required aria-selected aria-sort`;
const COMPOSITE = "aria-activedescendant aria-orientation";
const TEXT = "aria-activedescendant aria-autocomplete aria-multiline aria-placeholder aria-readonly aria-required";

/** The attributes of each role besides the global ones. */
const ALLOWED = {
  application: "aria-activedescendant aria-expanded",
  article: SET,
  button: "aria-expanded aria-pressed",
  cell: INDEXES,
  checkbox: "aria-checked aria-expanded aria-readonly aria-required",
  columnheader: HEADER,
  combobox: `aria-activedescendant aria-autocomplete aria-expanded aria-placeholder aria-readonly aria-required`,
  grid: "aria-activedescendant aria-colcount aria-multiselectable aria-readonly aria-rowcount",
  gridcell: `${INDEXES} aria-expanded aria-readonly aria-required aria-selected`,
  group: "aria-activedescendant",
  heading: "aria-level aria-expanded",
  dialog: "aria-modal",
  alertdialog: "aria-modal",
  link: "aria-expanded",
  listbox: `${COMPOSITE} aria-expanded aria-multiselectable aria-readonly aria-required`,
  listitem: `${SET} aria-level`,
  menu: COMPOSITE,
  menubar: COMPOSITE,
  menuitem: `${SET} aria-expanded`,
  menuitemcheckbox: `${SET} aria-checked aria-expanded`,
  menuitemradio: `${SET} aria-checked aria-expanded`,
  meter: RANGE,
  option: `${SET} aria-checked aria-selected`,
  progressbar: RANGE,
  radio: `${SET} aria-checked`,
  radiogroup: `${COMPOSITE} aria-readonly aria-required`,
  row: `${SET} aria-activedescendant aria-colindex aria-expanded aria-level aria-rowindex aria-rowindextext aria-selected`,
  rowheader: HEADER,
  scrollbar: `${RANGE} aria-orientation`,
  searchbox: TEXT,
  separator: `${RANGE} aria-orientation`,
  slider: `${RANGE} aria-orientation aria-readonly`,
  spinbutton: `${RANGE} aria-activedescendant aria-readonly aria-required`,
  switch: "aria-checked aria-expanded aria-readonly aria-required",
  tab: `${SET} aria-expanded aria-selected`,
  table: "aria-colcount aria-rowcount",
  tablist: `${COMPOSITE} aria-multiselectable`,
  textbox: TEXT,
  toolbar: COMPOSITE,
  tree: `${COMPOSITE} aria-multiselectable aria-required`,
  treegrid: `${COMPOSITE} aria-colcount aria-multiselectable aria-readonly aria-required aria-rowcount`,
  treeitem: `${SET} aria-checked aria-expanded aria-level aria-selected`,
};

/** The roles without attributes of their own. */
const PLAIN = words(`
  alert banner blockquote caption code complementary contentinfo definition deletion document emphasis feed figure form
  generic img image insertion list log main mark marquee math navigation none note paragraph presentation region rowgroup
  search status strong subscript suggestion superscript tabpanel term time timer tooltip
`);
const OLD_ROLES = new Set(["directory"]);

const ARIA_ROLES = new Set([...Object.keys(ALLOWED), ...PLAIN, ...OLD_ROLES]);

const ATTRIBUTES = new Set([...GLOBAL, ...Object.values(ALLOWED).flatMap(words)]);

/** The roles that a name says nothing about. */
const UNNAMED = new Set(words(`
  caption code definition deletion emphasis generic insertion mark none paragraph presentation strong subscript suggestion
  superscript term time
`));

/** The attributes that a role needs, unless its element has them of its own. */
const REQUIRED = {
  checkbox: "aria-checked", combobox: "aria-expanded", heading: "aria-level", menuitemcheckbox: "aria-checked",
  menuitemradio: "aria-checked", meter: "aria-valuenow", radio: "aria-checked", scrollbar: "aria-valuenow",
  slider: "aria-valuenow", switch: "aria-checked",
};

/** The roles that are only inside others, and the roles that have to have some others inside. */
const PARENTS = {
  cell: "row", columnheader: "row", gridcell: "row", listitem: "list", menuitem: "menu menubar",
  menuitemcheckbox: "menu menubar", menuitemradio: "menu menubar", option: "listbox", row: "grid table treegrid",
  rowheader: "row", tab: "tablist", treeitem: "tree",
};
const CHILDREN = {
  feed: "article", grid: "row", list: "listitem", listbox: "option", menu: "menuitem menuitemcheckbox menuitemradio",
  menubar: "menuitem menuitemcheckbox menuitemradio", row: "cell columnheader gridcell rowheader", rowgroup: "row",
  table: "row", tablist: "tab", tree: "treeitem", treegrid: "row",
};
/** The roles between a parent and its child that change nothing. */
const BETWEEN = new Set(["", "generic", "group", "none", "presentation", "rowgroup"]);

const BOOLEAN = "true false";
const TRISTATE = "true false mixed";

/** The values of the attributes that do not take any text. */
const VALUES = {
  "aria-atomic": BOOLEAN, "aria-autocomplete": "inline list both none", "aria-busy": BOOLEAN, "aria-checked": TRISTATE,
  "aria-current": "page step location date time true false", "aria-disabled": BOOLEAN, "aria-expanded": BOOLEAN,
  "aria-haspopup": "true false menu listbox tree grid dialog", "aria-hidden": BOOLEAN,
  "aria-invalid": "true false grammar spelling", "aria-live": "off polite assertive", "aria-modal": BOOLEAN,
  "aria-multiline": BOOLEAN, "aria-multiselectable": BOOLEAN, "aria-orientation": "horizontal vertical undefined",
  "aria-pressed": TRISTATE, "aria-readonly": BOOLEAN, "aria-required": BOOLEAN, "aria-selected": BOOLEAN,
  "aria-sort": "ascending descending none other",
};
const NUMBERS = new Set(words(`
  aria-colcount aria-colindex aria-colspan aria-level aria-posinset aria-rowcount aria-rowindex aria-rowspan aria-setsize
  aria-valuemax aria-valuemin aria-valuenow
`));
/** The attributes whose ids have to be in the page. */
const IDS = new Set(["aria-activedescendant", "aria-describedby", "aria-labelledby", "aria-owns"]);
