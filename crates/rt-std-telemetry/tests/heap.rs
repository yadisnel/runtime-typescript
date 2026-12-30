//! The statistics of the heaps in JSON (053 FR-013).

use rt_gc::census::{Census, Retainer, TypeCount};
use rt_std_telemetry::heap::{CoreHeap, json};

#[test]
fn each_core_has_its_types_and_its_retainers() {
    let types =
        vec![TypeCount { type_id: 300, objects: 2, bytes: 64 }, TypeCount { type_id: 4, objects: 1, bytes: 32 }];
    let retainers = vec![Retainer { type_id: 300, bytes: 32, retained: 96 }];
    let cores = [
        CoreHeap { core: 0, limit: 1000, census: Census { types, retainers: Some(retainers) } },
        CoreHeap { core: 1, limit: 1000, census: Census { types: Vec::new(), retainers: None } },
    ];
    let body = json(&cores, |id| (id == 300).then(|| "A.b".to_owned()));
    let expected = concat!(
        r#"{"cores":[{"core":0,"limit":1000,"objects":3,"bytes":96,"types":["#,
        r#"{"id":300,"name":"A.b","objects":2,"bytes":64},{"id":4,"name":null,"objects":1,"bytes":32}],"#,
        r#""retainers":[{"id":300,"name":"A.b","bytes":32,"retained":96}]},"#,
        r#"{"core":1,"limit":1000,"objects":0,"bytes":0,"types":[],"retainers":null}]}"#
    );
    assert_eq!(String::from_utf8(body).expect("a text"), expected);
}
