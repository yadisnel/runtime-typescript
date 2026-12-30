//! The route of each path.

use rtc_resolve::route_tree::Tree;

const ROUTES: [&str; 9] = [
    "/",
    "/users",
    "/users/new",
    "/users/:id",
    "/users/:id/edit",
    "/users/*rest",
    "/files/*path",
    "/:lang/about",
    "/users/new/:step/last",
];

/// The pattern that serves `path` and the values of its parameters.
fn found(path: &str) -> Option<(&'static str, String)> {
    let found = Tree::new(ROUTES).find(path)?;
    Some((ROUTES[found.route], found.values.join(" ")))
}

#[track_caller]
fn serves(path: &str, pattern: &'static str, values: &str) {
    assert_eq!(found(path), Some((pattern, values.to_owned())), "{path}");
}

#[test]
fn a_static_segment_goes_before_a_parameter_and_this_before_a_catch_all() {
    serves("/", "/", "");
    serves("/users", "/users", "");
    serves("/users/new", "/users/new", "");
    serves("/users/7", "/users/:id", "7");
    serves("/users/7/8", "/users/*rest", "7/8");
    serves("/files/a/b/c.txt", "/files/*path", "a/b/c.txt");
    serves("/es/about", "/:lang/about", "es");
}

#[test]
fn a_path_goes_back_when_a_branch_does_not_serve_it() {
    serves("/users/new/edit", "/users/:id/edit", "new");
    serves("/users/new/2/last", "/users/new/:step/last", "2");
    serves("/users/new/2/first", "/users/*rest", "new/2/first");
    serves("/users/about", "/users/:id", "about");
}

#[test]
fn a_path_without_a_route_has_none() {
    assert_eq!(found("/files"), None, "a catch-all takes one segment at least");
    assert_eq!(found("/es"), None);
    assert_eq!(found("/es/about/us"), None);
    assert_eq!(Tree::new([]).find("/"), None);
}

#[test]
fn an_empty_segment_is_no_parameter() {
    assert_eq!(found("//about"), None);
    serves("/files/", "/files/*path", "");
    serves("/files/a//b", "/files/*path", "a//b");
}

#[test]
fn a_slash_at_the_end_changes_no_route() {
    serves("/users/", "/users", "");
    serves("/users/7/", "/users/:id", "7");
    serves("/files/a/", "/files/*path", "a/");
    assert_eq!(found("/es/"), None);
}

#[test]
fn the_first_of_two_equal_patterns_stays() {
    let tree = Tree::new(["/:a", "/:b", "/x/*a", "/x/*b"]);
    assert_eq!(tree.find("/1").map(|found| found.route), Some(0));
    assert_eq!(tree.find("/x/1").map(|found| found.route), Some(2));
    assert_eq!(tree.nodes.len(), 3);
}
