//! The fields that may be read before they have a value (008 T021, FR-015).

use rtc_analysis::model::Model;
use rtc_analysis::unset_fields::unset_fields;

mod support;

use support::program;

/// The fields found in the objects of the class `C` of `text`, as `Class.field`.
fn found(text: &str) -> String {
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let class = program.classes.iter().position(|c| c.name == "C").expect("the class");
    let fields = unset_fields(&model, [class]);
    let fields = fields.into_iter().map(|(class, name)| format!("{}.{name}", program.classes[class].name));
    fields.collect::<Vec<_>>().join(" ")
}

/// The fields found in a class with the number fields `a` and `b`, `members`, and a constructor with `code`.
fn in_constructor(code: &str, members: &str) -> String {
    found(&format!(
        "declare function use(value: unknown): void;
        declare const some: boolean;
        class C {{ a: number; b: number; {members} constructor() {{ {code} }} }}
        new C();"
    ))
}

#[test]
fn a_class_that_gives_every_value_first_has_none() {
    assert_eq!(in_constructor("this.a = 1; this.b = this.a; use(this);", ""), "");
    assert_eq!(
        found("class C { a = 1; b: number; constructor(readonly c: number) { this.b = this.a + this.c; } }"),
        ""
    );
    assert_eq!(found("class C { a!: number; b?: string; constructor() { this.a = 1; } }"), "");
}

#[test]
fn a_field_that_no_constructor_sets_counts() {
    assert_eq!(found("class C { a!: number; #b!: string; get b(): string { return this.#b; } }"), "C.#b C.a");
    assert_eq!(
        found("declare const some: boolean; class C { a!: number; constructor() { if (some) { this.a = 1; } } }"),
        "C.a"
    );
}

#[test]
fn what_the_constructor_calls_reads_the_fields_without_a_value() {
    let read = "read(): number { return this.b; }";
    assert_eq!(in_constructor("this.a = this.read(); this.b = 1;", read), "C.b");
    assert_eq!(in_constructor("this.b = 1; this.a = this.read();", read), "");
    let through = "read(): number { return this.other(); } other(): number { return this.area; }
        get area(): number { return this.b; }";
    assert_eq!(in_constructor("this.a = this.read(); this.b = 1;", through), "C.b");
    let again = "again(n: number): number { return n > 0 ? this.again(n - 1) : this.b; }";
    assert_eq!(in_constructor("this.a = this.again(2); this.b = 1;", again), "C.b");
    let setter = "set all(value: number) { this.a = value; use(this.b); }";
    assert_eq!(in_constructor("this.all = 1; this.a = 1; this.b = 1;", setter), "C.b");
    assert_eq!(in_constructor("this.a = 1; use(this.nothing); this.b = 1;", "nothing(): void {}"), "");
}

#[test]
fn a_method_gives_values_too() {
    let set = "set(): void { this.a = 1; this.b = 2; }";
    assert_eq!(found(&format!("class C {{ a!: number; b!: number; constructor() {{ this.set(); }} {set} }}")), "");
    let late = "async set(): Promise<void> { await 0; this.a = 1; }";
    assert_eq!(found(&format!("class C {{ a!: number; constructor() {{ void this.set(); }} {late} }}")), "C.a");
    let either = "set(): void { if (some) { this.a = 1; return; } this.a = 2; this.b = 2; }";
    let class = format!("class C {{ a!: number; b!: number; constructor() {{ this.set(); }} {either} }}");
    assert_eq!(found(&format!("declare const some: boolean; {class}")), "C.b");
}

#[test]
fn an_object_that_goes_out_shows_every_field_without_a_value() {
    assert_eq!(in_constructor("use(this); this.a = 1; this.b = 1;", ""), "C.a C.b");
    assert_eq!(in_constructor("this.a = 1; const me = this; use(me); this.b = 1;", ""), "C.b");
    assert_eq!(in_constructor("this.a = 1; use(() => this.b); this.b = 1;", ""), "C.b");
    // Another function has another `this`.
    assert_eq!(in_constructor("use(class { c = 1; d = this.c; }); this.a = 1; this.b = 1;", ""), "");
}

#[test]
fn an_arrow_function_in_a_field_counts_when_something_reads_it() {
    let held = "readonly held = (): number => this.b;";
    assert_eq!(in_constructor("this.a = 1; this.b = 1;", held), "");
    assert_eq!(in_constructor("this.a = this.held(); this.b = 1;", held), "C.b");
}

#[test]
fn every_way_through_the_code_counts() {
    assert_eq!(in_constructor("if (some) { this.a = 1; } else { this.a = 2; } this.b = 1; use(this);", ""), "");
    assert_eq!(in_constructor("this.b = 1; if (some) { this.a = 1; } use(this); this.a = 2;", ""), "C.a");
    assert_eq!(in_constructor("this.b = 1; if (some) { throw new Error(); } else { this.a = 1; } use(this);", ""), "");
    assert_eq!(
        in_constructor("this.b = 1; for (const one of [1]) { this.a = one; } use(this); this.a = 2;", ""),
        "C.a"
    );
    assert_eq!(in_constructor("this.b = 1; some && (this.a = 1); use(this); this.a = 2;", ""), "C.a");
    assert_eq!(in_constructor("this.a = some ? (this.b = 1) : (this.b = 2); use(this);", ""), "");
    let attempt = "try { this.a = 1; this.b = 1; } catch { this.a = 2; this.b = 2; }";
    assert_eq!(in_constructor(&format!("{attempt} use(this);"), ""), "");
    let last = "try { this.a = 1; } finally { this.read(); this.b = 1; }";
    assert_eq!(in_constructor(&format!("{last} use(this);"), "read(): number { return this.a; }"), "C.a");
}

#[test]
fn a_superclass_shows_the_fields_of_the_subclass() {
    let base = "class B { a: number; constructor() { this.a = this.read(); } read(): number { return 0; } }";
    assert_eq!(
        found(&format!("{base} class C extends B {{ b = 1; override read(): number {{ return this.b; }} }}")),
        "C.b"
    );
    assert_eq!(
        found(&format!("{base} class C extends B {{ b = 1; override read(): number {{ return this.a; }} }}")),
        "B.a"
    );
    let above = "override read(): number { return super.read(); }";
    assert_eq!(found(&format!("{base} class C extends B {{ b = 1; {above} }}")), "");
    let own = "constructor() { super(); this.b = this.read(); }";
    assert_eq!(found(&format!("{base} class C extends B {{ b: number; {own} }}")), "");
}

#[test]
fn the_trace_of_an_error_reads_none_of_its_fields() {
    let own = "constructor() { super(\"a\"); this.b = 1; }";
    assert_eq!(found(&format!("class C extends Error {{ b: number; {own} }}")), "");
}
