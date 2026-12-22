//! The roles and the attributes of WAI-ARIA 1.2 (<https://www.w3.org/TR/wai-aria-1.2/>), and what each element of HTML
//! has of them (ARIA in HTML, <https://www.w3.org/TR/html-aria/>).

/// What an attribute may be.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    /// A text, or the `id` of other elements.
    Any,
    Integer,
    Number,
    /// One of these words.
    One(&'static [&'static str]),
    /// Some of these words, with spaces between them.
    Several(&'static [&'static str]),
}

/// How the roles that other documents define start: those of digital books and those of graphics.
pub const NAMED_BY_OTHERS: [&str; 2] = ["doc-", "graphics-"];

/// Every attribute, with what it may be.
pub const ATTRIBUTES: [(&str, Value); 48] = [
    ("aria-activedescendant", Value::Any),
    ("aria-atomic", Value::One(&["false", "true"])),
    ("aria-autocomplete", Value::One(&["both", "inline", "list", "none"])),
    ("aria-busy", Value::One(&["false", "true"])),
    ("aria-checked", Value::One(&["false", "mixed", "true", "undefined"])),
    ("aria-colcount", Value::Integer),
    ("aria-colindex", Value::Integer),
    ("aria-colspan", Value::Integer),
    ("aria-controls", Value::Any),
    ("aria-current", Value::One(&["date", "false", "location", "page", "step", "time", "true"])),
    ("aria-describedby", Value::Any),
    ("aria-details", Value::Any),
    ("aria-disabled", Value::One(&["false", "true"])),
    ("aria-dropeffect", Value::Several(&["copy", "execute", "link", "move", "none", "popup"])),
    ("aria-errormessage", Value::Any),
    ("aria-expanded", Value::One(&["false", "true", "undefined"])),
    ("aria-flowto", Value::Any),
    ("aria-grabbed", Value::One(&["false", "true", "undefined"])),
    ("aria-haspopup", Value::One(&["dialog", "false", "grid", "listbox", "menu", "tree", "true"])),
    ("aria-hidden", Value::One(&["false", "true", "undefined"])),
    ("aria-invalid", Value::One(&["false", "grammar", "spelling", "true"])),
    ("aria-keyshortcuts", Value::Any),
    ("aria-label", Value::Any),
    ("aria-labelledby", Value::Any),
    ("aria-level", Value::Integer),
    ("aria-live", Value::One(&["assertive", "off", "polite"])),
    ("aria-modal", Value::One(&["false", "true"])),
    ("aria-multiline", Value::One(&["false", "true"])),
    ("aria-multiselectable", Value::One(&["false", "true"])),
    ("aria-orientation", Value::One(&["horizontal", "undefined", "vertical"])),
    ("aria-owns", Value::Any),
    ("aria-placeholder", Value::Any),
    ("aria-posinset", Value::Integer),
    ("aria-pressed", Value::One(&["false", "mixed", "true", "undefined"])),
    ("aria-readonly", Value::One(&["false", "true"])),
    ("aria-relevant", Value::Several(&["additions", "all", "removals", "text"])),
    ("aria-required", Value::One(&["false", "true"])),
    ("aria-roledescription", Value::Any),
    ("aria-rowcount", Value::Integer),
    ("aria-rowindex", Value::Integer),
    ("aria-rowspan", Value::Integer),
    ("aria-selected", Value::One(&["false", "true", "undefined"])),
    ("aria-setsize", Value::Integer),
    ("aria-sort", Value::One(&["ascending", "descending", "none", "other"])),
    ("aria-valuemax", Value::Number),
    ("aria-valuemin", Value::Number),
    ("aria-valuenow", Value::Number),
    ("aria-valuetext", Value::Any),
];

/// The attributes that every element takes.
const GLOBAL: [&str; 21] = [
    "aria-atomic",
    "aria-busy",
    "aria-controls",
    "aria-current",
    "aria-describedby",
    "aria-details",
    "aria-disabled",
    "aria-dropeffect",
    "aria-errormessage",
    "aria-flowto",
    "aria-grabbed",
    "aria-haspopup",
    "aria-hidden",
    "aria-invalid",
    "aria-keyshortcuts",
    "aria-label",
    "aria-labelledby",
    "aria-live",
    "aria-owns",
    "aria-relevant",
    "aria-roledescription",
];

/// A role: its name, the attributes it cannot be without, and the others that not every role takes.
type Role = (&'static str, &'static [&'static str], &'static [&'static str]);

/// Every role that an element may be given.
const ROLES: [Role; 82] = [
    ("alert", &[], &[]),
    ("alertdialog", &[], &["aria-modal"]),
    ("application", &[], &["aria-activedescendant", "aria-expanded"]),
    ("article", &[], &["aria-posinset", "aria-setsize"]),
    ("banner", &[], &[]),
    ("blockquote", &[], &[]),
    ("button", &[], &["aria-expanded", "aria-pressed"]),
    ("caption", &[], &[]),
    ("cell", &[], &["aria-colindex", "aria-colspan", "aria-rowindex", "aria-rowspan"]),
    ("checkbox", &["aria-checked"], &["aria-expanded", "aria-readonly", "aria-required"]),
    ("code", &[], &[]),
    (
        "columnheader",
        &[],
        &[
            "aria-colindex",
            "aria-colspan",
            "aria-expanded",
            "aria-readonly",
            "aria-required",
            "aria-rowindex",
            "aria-rowspan",
            "aria-selected",
            "aria-sort",
        ],
    ),
    (
        "combobox",
        &["aria-controls", "aria-expanded"],
        &["aria-activedescendant", "aria-autocomplete", "aria-readonly", "aria-required"],
    ),
    ("complementary", &[], &[]),
    ("contentinfo", &[], &[]),
    ("definition", &[], &[]),
    ("deletion", &[], &[]),
    ("dialog", &[], &["aria-modal"]),
    ("directory", &[], &[]),
    ("document", &[], &[]),
    ("emphasis", &[], &[]),
    ("feed", &[], &[]),
    ("figure", &[], &[]),
    ("form", &[], &[]),
    ("generic", &[], &[]),
    (
        "grid",
        &[],
        &["aria-activedescendant", "aria-colcount", "aria-multiselectable", "aria-readonly", "aria-rowcount"],
    ),
    (
        "gridcell",
        &[],
        &[
            "aria-colindex",
            "aria-colspan",
            "aria-expanded",
            "aria-readonly",
            "aria-required",
            "aria-rowindex",
            "aria-rowspan",
            "aria-selected",
        ],
    ),
    ("group", &[], &["aria-activedescendant"]),
    ("heading", &["aria-level"], &[]),
    ("img", &[], &[]),
    ("insertion", &[], &[]),
    ("link", &[], &["aria-expanded"]),
    ("list", &[], &[]),
    (
        "listbox",
        &[],
        &[
            "aria-activedescendant",
            "aria-expanded",
            "aria-multiselectable",
            "aria-orientation",
            "aria-readonly",
            "aria-required",
        ],
    ),
    ("listitem", &[], &["aria-level", "aria-posinset", "aria-setsize"]),
    ("log", &[], &[]),
    ("main", &[], &[]),
    ("marquee", &[], &[]),
    ("math", &[], &[]),
    ("menu", &[], &["aria-activedescendant", "aria-orientation"]),
    ("menubar", &[], &["aria-activedescendant", "aria-orientation"]),
    ("menuitem", &[], &["aria-expanded", "aria-posinset", "aria-setsize"]),
    ("menuitemcheckbox", &["aria-checked"], &["aria-expanded", "aria-posinset", "aria-setsize"]),
    ("menuitemradio", &[], &["aria-checked", "aria-expanded", "aria-posinset", "aria-setsize"]),
    ("meter", &["aria-valuenow"], &["aria-valuemax", "aria-valuemin", "aria-valuetext"]),
    ("navigation", &[], &[]),
    ("none", &[], &[]),
    ("note", &[], &[]),
    ("option", &["aria-selected"], &["aria-checked", "aria-posinset", "aria-setsize"]),
    ("paragraph", &[], &[]),
    ("presentation", &[], &[]),
    ("progressbar", &[], &["aria-valuemax", "aria-valuemin", "aria-valuenow", "aria-valuetext"]),
    ("radio", &["aria-checked"], &["aria-posinset", "aria-setsize"]),
    ("radiogroup", &[], &["aria-activedescendant", "aria-orientation", "aria-readonly", "aria-required"]),
    ("region", &[], &[]),
    (
        "row",
        &[],
        &[
            "aria-activedescendant",
            "aria-colindex",
            "aria-expanded",
            "aria-level",
            "aria-posinset",
            "aria-rowindex",
            "aria-selected",
            "aria-setsize",
        ],
    ),
    ("rowgroup", &[], &[]),
    (
        "rowheader",
        &[],
        &[
            "aria-colindex",
            "aria-colspan",
            "aria-expanded",
            "aria-readonly",
            "aria-required",
            "aria-rowindex",
            "aria-rowspan",
            "aria-selected",
            "aria-sort",
        ],
    ),
    (
        "scrollbar",
        &["aria-controls", "aria-valuenow"],
        &["aria-orientation", "aria-valuemax", "aria-valuemin", "aria-valuetext"],
    ),
    ("search", &[], &[]),
    (
        "searchbox",
        &[],
        &[
            "aria-activedescendant",
            "aria-autocomplete",
            "aria-multiline",
            "aria-placeholder",
            "aria-readonly",
            "aria-required",
        ],
    ),
    ("separator", &[], &["aria-orientation", "aria-valuemax", "aria-valuemin", "aria-valuenow", "aria-valuetext"]),
    (
        "slider",
        &["aria-valuenow"],
        &["aria-orientation", "aria-readonly", "aria-valuemax", "aria-valuemin", "aria-valuetext"],
    ),
    (
        "spinbutton",
        &[],
        &[
            "aria-activedescendant",
            "aria-readonly",
            "aria-required",
            "aria-valuemax",
            "aria-valuemin",
            "aria-valuenow",
            "aria-valuetext",
        ],
    ),
    ("status", &[], &[]),
    ("strong", &[], &[]),
    ("subscript", &[], &[]),
    ("superscript", &[], &[]),
    ("switch", &["aria-checked"], &["aria-expanded", "aria-readonly", "aria-required"]),
    ("tab", &[], &["aria-expanded", "aria-posinset", "aria-selected", "aria-setsize"]),
    ("table", &[], &["aria-colcount", "aria-rowcount"]),
    ("tablist", &[], &["aria-activedescendant", "aria-multiselectable", "aria-orientation"]),
    ("tabpanel", &[], &[]),
    ("term", &[], &[]),
    (
        "textbox",
        &[],
        &[
            "aria-activedescendant",
            "aria-autocomplete",
            "aria-multiline",
            "aria-placeholder",
            "aria-readonly",
            "aria-required",
        ],
    ),
    ("time", &[], &[]),
    ("timer", &[], &[]),
    ("toolbar", &[], &["aria-activedescendant", "aria-orientation"]),
    ("tooltip", &[], &[]),
    ("tree", &[], &["aria-activedescendant", "aria-multiselectable", "aria-orientation", "aria-required"]),
    (
        "treegrid",
        &[],
        &[
            "aria-activedescendant",
            "aria-colcount",
            "aria-multiselectable",
            "aria-orientation",
            "aria-readonly",
            "aria-required",
            "aria-rowcount",
        ],
    ),
    (
        "treeitem",
        &[],
        &["aria-checked", "aria-expanded", "aria-level", "aria-posinset", "aria-selected", "aria-setsize"],
    ),
];

fn find(role: &str) -> Option<&'static Role> {
    ROLES.iter().find(|(name, ..)| *name == role)
}

/// Whether a role exists.
#[must_use]
pub fn exists(role: &str) -> bool {
    find(role).is_some()
}

/// The attributes a role cannot be without.
#[must_use]
pub fn required(role: &str) -> &'static [&'static str] {
    find(role).map_or(&[], |(_, required, _)| *required)
}

/// Whether elements with a role take an attribute.
#[must_use]
pub fn takes(role: &str, attribute: &str) -> bool {
    GLOBAL.contains(&attribute)
        || find(role).is_none_or(|(_, required, others)| required.contains(&attribute) || others.contains(&attribute))
}

/// The role an element of HTML has without being given one; none when it has none, or when it depends on the page.
#[must_use]
pub fn implicit(tag: &str, ty: Option<&str>, has_href: bool) -> Option<&'static str> {
    Some(match tag {
        "a" | "area" if has_href => "link",
        "a" | "area" | "b" | "bdi" | "bdo" | "data" | "div" | "footer" | "header" | "i" | "pre" | "q" | "samp"
        | "section" | "small" | "span" | "u" => "generic",
        "article" => "article",
        "aside" => "complementary",
        "button" => "button",
        "details" | "fieldset" | "optgroup" | "address" | "hgroup" => "group",
        "dialog" => "dialog",
        "figure" => "figure",
        "form" => "form",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "hr" => "separator",
        "img" => "img",
        "input" => return of_input(ty),
        "li" => "listitem",
        "main" => "main",
        "menu" | "ol" | "ul" => "list",
        "meter" => "meter",
        "nav" => "navigation",
        "option" => "option",
        "output" => "status",
        "p" => "paragraph",
        "progress" => "progressbar",
        "search" => "search",
        // The attributes of a list are those of a box that drops down, and more.
        "select" => "listbox",
        "table" => "table",
        "tbody" | "tfoot" | "thead" => "rowgroup",
        // In a grid it is a `gridcell`, which takes more than a `cell`.
        "td" => "gridcell",
        "textarea" => "textbox",
        "th" => "columnheader",
        "tr" => "row",
        _ => return None,
    })
}

fn of_input(ty: Option<&str>) -> Option<&'static str> {
    Some(match ty.unwrap_or("text") {
        "button" | "image" | "reset" | "submit" => "button",
        "checkbox" => "checkbox",
        "number" => "spinbutton",
        "radio" => "radio",
        "range" => "slider",
        "search" => "searchbox",
        "email" | "tel" | "text" | "url" => "textbox",
        _ => return None,
    })
}

/// What a button may be instead.
const OF_BUTTON: &[&str] = &[
    "button",
    "checkbox",
    "combobox",
    "gridcell",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "separator",
    "slider",
    "switch",
    "tab",
    "treeitem",
];
/// What a list may be instead.
const OF_LIST: &[&str] = &[
    "group",
    "list",
    "listbox",
    "menu",
    "menubar",
    "none",
    "presentation",
    "radiogroup",
    "tablist",
    "toolbar",
    "tree",
];
/// What a link may be instead.
const OF_LINK: &[&str] = &[
    "button",
    "checkbox",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "switch",
    "tab",
    "treeitem",
];

/// The roles an element of HTML may be given; none when it may be given any.
#[must_use]
pub fn permitted(tag: &str, ty: Option<&str>, has_href: bool) -> Option<&'static [&'static str]> {
    Some(match tag {
        "a" if has_href => OF_LINK,
        "area" if has_href => &["link"],
        "area" => &["button", "generic", "link"],
        "article" => &["application", "article", "document", "feed", "main", "none", "presentation", "region"],
        "aside" => &["complementary", "feed", "none", "note", "presentation", "region", "search"],
        "audio" | "video" => &["application"],
        "body" => &["generic"],
        "br" | "wbr" => &["none", "presentation"],
        "button" => OF_BUTTON,
        "caption" => &["caption"],
        "datalist" => &["listbox"],
        "details" | "optgroup" => &["group"],
        "dialog" => &["alertdialog", "dialog"],
        "dl" => &["group", "list", "none", "presentation"],
        "dt" => &["listitem"],
        "embed" | "iframe" => &["application", "document", "img", "none", "presentation"],
        "fieldset" => &["group", "none", "presentation", "radiogroup"],
        "figcaption" => &["group", "none", "presentation"],
        "footer" => &["contentinfo", "generic", "group", "none", "presentation"],
        "form" => &["form", "none", "presentation", "search"],
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => &["heading", "none", "presentation", "tab"],
        "header" => &["banner", "generic", "group", "none", "presentation"],
        "hr" => &["none", "presentation", "separator"],
        "html" => &["document", "generic"],
        "input" => return permitted_of_input(ty),
        "main" => &["main"],
        "math" => &["math"],
        "menu" | "ol" | "ul" => OF_LIST,
        "meter" => &["meter"],
        "nav" => &["menu", "menubar", "navigation", "none", "presentation", "tablist"],
        "object" => &["application", "document", "img"],
        "option" => &["option"],
        "progress" => &["progressbar"],
        "search" => &["form", "group", "none", "presentation", "region", "search"],
        "select" => &["combobox", "listbox", "menu"],
        "textarea" => &["textbox"],
        "base" | "col" | "colgroup" | "dd" | "head" | "legend" | "link" | "map" | "meta" | "noscript" | "param"
        | "picture" | "script" | "slot" | "source" | "style" | "template" | "title" | "track" => &[],
        _ => return None,
    })
}

fn permitted_of_input(ty: Option<&str>) -> Option<&'static [&'static str]> {
    Some(match ty.unwrap_or("text") {
        "button" | "image" | "reset" | "submit" => OF_BUTTON,
        "checkbox" => &["button", "checkbox", "menuitemcheckbox", "option", "switch"],
        "number" => &["spinbutton"],
        "radio" => &["menuitemradio", "radio"],
        "range" => &["slider"],
        "text" => &["combobox", "searchbox", "spinbutton", "textbox"],
        // With a list of suggestions they are a `combobox`.
        "search" => &["combobox", "searchbox"],
        "email" | "tel" | "url" => &["combobox", "textbox"],
        "color" | "date" | "datetime-local" | "file" | "hidden" | "month" | "password" | "time" | "week" => &[],
        _ => return None,
    })
}
