//! The compiler and the runtime lay objects out by the same rule (010 T003): the layouts of this crate are equal to
//! those of `rt-abi` for every order of up to four fields.

use rt_abi::layouts as runtime;
use rtc_analysis::layout::{Absence, FieldSpec, Layout};
use rtc_analysis::repr::Repr;

fn optional(repr: Repr) -> Repr {
    Repr::Optional(Box::new(repr))
}

/// One representation of each size and alignment, with the layout the runtime gives it.
fn representations() -> Vec<(Repr, runtime::Layout)> {
    use runtime::Layout as L;
    let boxed = L::DECIMAL.optional();
    vec![
        (Repr::Bool, L::BYTE),
        (Repr::I32, L::WORD),
        (Repr::Pointer, L::DOUBLE),
        (Repr::Decimal, L::DECIMAL),
        (Repr::Closure, L::CLOSURE),
        (optional(Repr::U8), L::BYTE.optional()),
        (optional(Repr::F32), L::WORD.optional()),
        (optional(Repr::F64), L::DOUBLE.optional()),
        (optional(Repr::Decimal), boxed),
        (Repr::Union(vec![Repr::Bool, Repr::Pointer]), L::union(&[L::BYTE, L::DOUBLE])),
        (Repr::Union(vec![Repr::Pointer, Repr::Decimal]), L::union(&[L::DOUBLE, L::DECIMAL])),
        (Repr::Union(vec![Repr::Bool, optional(Repr::Decimal)]), L::union(&[L::BYTE, boxed])),
        (Repr::Union(vec![Repr::Closure, optional(Repr::Decimal)]), L::union(&[L::CLOSURE, boxed])),
    ]
}

#[test]
fn each_representation_has_the_size_of_the_runtime() {
    for (repr, layout) in representations() {
        assert_eq!(repr.layout(), (layout.size, layout.align), "{repr:?}");
    }
}

/// Lays out `fields` with both rules, as one class and as a superclass with `split` fields and its subclass.
fn check(fields: &[(Repr, runtime::Layout, bool)], split: usize, vtable: bool) {
    let spec = |(repr, _, bit): &(Repr, runtime::Layout, bool)| FieldSpec {
        name: String::new(),
        repr: repr.clone(),
        absence: if *bit { Absence::Bit } else { Absence::Never },
    };
    let field = |(_, layout, presence_bit): &(Repr, runtime::Layout, bool)| runtime::Field {
        layout: *layout,
        presence_bit: *presence_bit,
    };
    let (base, derived) = fields.split_at(split);
    let ours = Layout::new(&[base, derived].map(|level| level.iter().map(spec).collect()), vtable);
    let theirs = [base, derived].iter().fold(runtime::ObjectLayout::new(vtable), |layout, level| {
        layout.with_fields(&level.iter().map(field).collect::<Vec<_>>())
    });
    let places = |f: &rtc_analysis::layout::Field| (f.offset, f.presence.map(|p| (p.offset, 1_u8 << p.bit)));
    let expected: Vec<_> = theirs.fields.iter().map(|f| (f.offset, f.presence)).collect();
    assert_eq!(ours.fields.iter().map(places).collect::<Vec<_>>(), expected, "{fields:?} split at {split}");
    let size = runtime::Layout { size: ours.size, align: ours.align };
    assert_eq!(size, theirs.layout(), "{fields:?} split at {split}");
}

#[test]
fn both_rules_place_every_order_of_fields_alike() {
    const LENGTH: usize = 4;
    let sizes = [Repr::Bool, Repr::I32, Repr::Pointer, Repr::Decimal];
    let all = representations();
    let kinds: Vec<_> = all.into_iter().filter(|(repr, _)| sizes.contains(repr)).collect();
    let choices = kinds.len() * 2;
    for number in 0..choices.pow(4) {
        let digits = std::iter::successors(Some(number), |n| Some(n / choices)).take(LENGTH);
        let fields: Vec<_> = digits
            .map(|n| n % choices)
            .map(|choice| (kinds[choice / 2].0.clone(), kinds[choice / 2].1, choice % 2 == 1))
            .collect();
        for split in 0..=LENGTH {
            check(&fields, split, number % 2 == 0);
        }
    }
}

#[test]
fn both_rules_fill_more_than_one_byte_of_presence_bits() {
    let field = (Repr::Bool, runtime::Layout::BYTE, true);
    for count in 0..=20 {
        for split in 0..=count {
            check(&vec![field.clone(); count], split, false);
        }
    }
}
