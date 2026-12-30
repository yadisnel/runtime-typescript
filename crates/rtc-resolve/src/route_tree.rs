//! The decision tree of the routes: one step for each segment of a path, where a static segment goes before
//! a parameter and a parameter before a catch-all. A path that a branch does not serve goes back to the one after it, so
//! `/users/new/edit` finds `/users/:id/edit` beside `/users/new`.

/// A place of the tree, after the segments that lead to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    /// The route that ends here.
    pub route: Option<usize>,
    /// The place after each static segment, in the order of their texts.
    pub fixed: Vec<(String, usize)>,
    /// The place after a segment of any text.
    pub parameter: Option<usize>,
    /// The route that takes all the segments left, one at least.
    pub rest: Option<usize>,
}

/// The tree of some routes, which are the numbers of their patterns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    /// The places; the first one is the root of the routes for any host.
    pub nodes: Vec<Node>,
    /// The root of the routes of each host.
    pub hosts: Vec<(String, usize)>,
}

/// The route of a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The number of its pattern.
    pub route: usize,
    /// The value of each parameter, in the order of the pattern. That of a catch-all has its segments with `/` between
    /// them.
    pub values: Vec<String>,
}

/// The segments of a pattern or of a path.
fn segments(path: &str) -> impl Iterator<Item = &str> {
    let path = path.strip_prefix('/').unwrap_or(path);
    path.split('/').filter(move |_| !path.is_empty())
}

impl Tree {
    /// The tree of `patterns`, such as `/users/:id`. Of two that are the same route, the first one stays.
    #[must_use]
    pub fn new<'p>(patterns: impl IntoIterator<Item = &'p str>) -> Self {
        Self::of_hosts(patterns.into_iter().map(|pattern| (None, pattern)))
    }

    /// The same of patterns that may be of one host.
    #[must_use]
    pub fn of_hosts<'p>(patterns: impl IntoIterator<Item = (Option<&'p str>, &'p str)>) -> Self {
        let mut tree = Self { nodes: vec![Node::default()], hosts: Vec::new() };
        for (route, (host, pattern)) in patterns.into_iter().enumerate() {
            tree.add(route, host, pattern);
        }
        tree
    }

    fn add(&mut self, route: usize, host: Option<&str>, pattern: &str) {
        if let Some((before, _)) = pattern.split_once("/*") {
            let at = self.place(host, before);
            self.nodes[at].rest.get_or_insert(route);
        } else {
            let at = self.place(host, pattern);
            self.nodes[at].route.get_or_insert(route);
        }
    }

    /// The place after the segments of `pattern`, which has no catch-all, for the requests of `host`. A place that was
    /// not there has no route.
    pub fn place(&mut self, host: Option<&str>, pattern: &str) -> usize {
        let mut at = host.map_or(0, |host| self.root(host));
        for segment in segments(pattern) {
            at = if segment.starts_with(':') { self.after_parameter(at) } else { self.after(at, segment) };
        }
        at
    }

    fn root(&mut self, host: &str) -> usize {
        if let Some((_, root)) = self.hosts.iter().find(|(own, _)| own == host) {
            return *root;
        }
        let root = self.new_node();
        self.hosts.push((host.to_owned(), root));
        root
    }

    fn new_node(&mut self) -> usize {
        self.nodes.push(Node::default());
        self.nodes.len() - 1
    }

    fn after_parameter(&mut self, at: usize) -> usize {
        if let Some(next) = self.nodes[at].parameter {
            return next;
        }
        let next = self.new_node();
        self.nodes[at].parameter = Some(next);
        next
    }

    fn after(&mut self, at: usize, segment: &str) -> usize {
        match self.nodes[at].fixed.binary_search_by(|(own, _)| own.as_str().cmp(segment)) {
            Ok(place) => self.nodes[at].fixed[place].1,
            Err(place) => {
                let next = self.new_node();
                self.nodes[at].fixed.insert(place, (segment.to_owned(), next));
                next
            }
        }
    }

    /// The route of `path`, whose segments are as they come in the URL. Each place of the tree is looked at once at
    /// most, whatever the path.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<Found> {
        let segments: Vec<&str> = segments(path).collect();
        let mut values = Vec::new();
        let route = self.find_from(0, &segments, &mut values)?;
        Some(Found { route, values })
    }

    fn find_from(&self, at: usize, segments: &[&str], values: &mut Vec<String>) -> Option<usize> {
        let node = &self.nodes[at];
        // `/about/` is `/about`, as in `std/web/router.ts`.
        if *segments == [""] && node.route.is_some() {
            return node.route;
        }
        let Some((segment, after)) = segments.split_first() else { return node.route };
        let fixed = node.fixed.binary_search_by(|(own, _)| own.as_str().cmp(segment)).ok();
        if let Some(found) = fixed.and_then(|place| self.find_from(node.fixed[place].1, after, values)) {
            return Some(found);
        }
        // An empty segment is the value of no parameter.
        if let Some(next) = node.parameter.filter(|_| !segment.is_empty()) {
            values.push((*segment).to_owned());
            if let Some(found) = self.find_from(next, after, values) {
                return Some(found);
            }
            values.pop();
        }
        node.rest.inspect(|_| values.push(segments.join("/")))
    }
}
