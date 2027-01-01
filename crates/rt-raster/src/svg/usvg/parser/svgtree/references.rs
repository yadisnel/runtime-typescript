// Copyright 2021 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What the elements of a drawing refer to: the references that go round in circles, and what converting all the others
//! costs.

use std::collections::{HashMap, HashSet};
use std::vec::IntoIter;

use crate::svg::usvg::parser::work::Work;

use super::{AId, Document, EId, NodeId, SvgNode};

/// What an element costs, with all that it refers to.
#[derive(Clone, Copy, Default)]
pub(super) struct Cost {
    /// The work of converting it, which is done again for each reference.
    pub(super) work: u64,
    /// How many elements are one inside another.
    pub(super) depth: u32,
}

/// The references of `doc` that go round in circles, and the cost of its drawing without them.
pub(super) fn follow(doc: &Document) -> (HashSet<(NodeId, AId)>, Cost) {
    let mut search = CycleSearch::default();
    for node in doc.descendants().filter(|n| is_resource(*n)) {
        search.visit(node);
    }
    let root = doc.root_element();
    search.visit(root);

    let cost = search.costs.get(&root.id).copied().unwrap_or_default();
    (search.circular_references, cost)
}

#[derive(PartialEq)]
enum Visit {
    InProgress,
    Done,
}

/// An element whose references are being followed.
struct Visited<'a, 'input: 'a> {
    id: NodeId,
    references: IntoIter<Reference<'a, 'input>>,
    cost: Cost,
    own_depth: u32,
    /// How many times the element that refers to it does so.
    times: u64,
}

impl<'a, 'input: 'a> Visited<'a, 'input> {
    fn new(node: SvgNode<'a, 'input>, times: u64) -> Self {
        let mut cost = Cost::default();
        add_own_cost(node, 1, &mut cost);
        Self { id: node.id, references: references(node).into_iter(), cost, own_depth: cost.depth, times }
    }

    fn add(&mut self, target: Cost, times: u64) {
        self.cost.work = self.cost.work.saturating_add(target.work.saturating_mul(times));
        self.cost.depth = self.cost.depth.max(self.own_depth.saturating_add(target.depth));
    }
}

#[derive(Default)]
struct CycleSearch {
    visits: HashMap<NodeId, Visit>,
    costs: HashMap<NodeId, Cost>,
    templates: HashMap<NodeId, NodeId>,
    chain: Vec<NodeId>,
    circular_references: HashSet<(NodeId, AId)>,
}

impl CycleSearch {
    fn visit(&mut self, node: SvgNode) {
        let node = self.with_content(node);
        if self.visits.contains_key(&node.id) {
            return;
        }

        self.visits.insert(node.id, Visit::InProgress);
        let mut stack = vec![Visited::new(node, 1)];
        while let Some(visited) = stack.last_mut() {
            let Some(Reference { user, aid, target, times }) = visited.references.next() else {
                self.leave(&mut stack);
                continue;
            };
            let content = self.with_content(target);
            match self.visits.get(&content.id) {
                Some(Visit::InProgress) => {
                    crate::svg::log::warn!("Circular reference to '{}' via '{}' ignored.", target.element_id(), aid);
                    self.circular_references.insert((user.id, aid));
                }
                Some(Visit::Done) => {
                    let cost = self.costs.get(&content.id).copied().unwrap_or_default();
                    visited.add(cost, times);
                }
                None => {
                    self.visits.insert(content.id, Visit::InProgress);
                    stack.push(Visited::new(content, times));
                }
            }
        }
    }

    /// Ends the last element of `stack`, whose cost goes to the one that refers to it.
    fn leave(&mut self, stack: &mut Vec<Visited>) {
        let Some(done) = stack.pop() else { return };
        self.visits.insert(done.id, Visit::Done);
        self.costs.insert(done.id, done.cost);
        if let Some(user) = stack.last_mut() {
            user.add(done.cost, done.times);
        }
    }

    /// Returns the first element in the `xlink:href` chain of a pattern, filter or gradient that has
    /// children, since its children are used instead. Elements sharing a template are resolved to
    /// the same element, so its content is only walked once, and results are cached along the
    /// chain.
    fn with_content<'a, 'input: 'a>(&mut self, node: SvgNode<'a, 'input>) -> SvgNode<'a, 'input> {
        if !is_gradient(node) && !matches!(node.tag_name(), Some(EId::Pattern | EId::Filter)) {
            return node;
        }

        let mut current = node;
        let content = loop {
            if let Some(id) = self.templates.get(&current.id) {
                break node.document().get(*id);
            }

            if current.has_children() {
                break current;
            }

            // Resolves to `node` until the chain is done, which also ends an `xlink:href` cycle.
            self.templates.insert(current.id, node.id);
            self.chain.push(current.id);
            match current.try_attribute::<SvgNode>(AId::Href) {
                Some(link) if link.tag_name() == node.tag_name() || (is_gradient(node) && is_gradient(link)) => {
                    current = link;
                }
                _ => break node,
            }
        };

        for id in self.chain.drain(..) {
            self.templates.insert(id, content.id);
        }

        content
    }
}

/// A reference that is followed when an element is rendered.
struct Reference<'a, 'input: 'a> {
    /// The element that uses the reference.
    user: SvgNode<'a, 'input>,
    aid: AId,
    /// The referenced element.
    target: SvgNode<'a, 'input>,
    /// How many times `user` renders `target`.
    times: u64,
}

impl<'a, 'input: 'a> Reference<'a, 'input> {
    fn once(user: SvgNode<'a, 'input>, aid: AId, target: SvgNode<'a, 'input>) -> Self {
        Self { user, aid, target, times: 1 }
    }
}

fn is_gradient(node: SvgNode) -> bool {
    node.tag_name().is_some_and(|tag| tag.is_gradient())
}

/// Adds the elements that are rendered with `node`, itself included, at `depth` inside the one that is referenced.
fn add_own_cost(node: SvgNode, depth: u32, cost: &mut Cost) {
    let length: usize = node.attributes().iter().map(|attribute| attribute.value.len()).sum();
    let text = if node.is_text() { node.text().len() } else { 0 };
    cost.work = cost.work.saturating_add(1 + Work::of_bytes(length + text));
    cost.depth = cost.depth.max(depth);
    for child in node.children().filter(|child| is_content(*child, node)) {
        // A text is no element.
        add_own_cost(child, depth + u32::from(child.is_element()), cost);
    }
}

/// The most vertices of a shape, by the length of their list: each one takes two characters at least.
fn vertices(node: SvgNode) -> u64 {
    let list = [AId::D, AId::Points].into_iter().find_map(|aid| node.attribute::<&str>(aid));
    list.map_or(1, |list| list.len() as u64 / 2 + 1)
}

/// Returns the references that are followed when rendering `node`.
fn references<'a, 'input: 'a>(node: SvgNode<'a, 'input>) -> Vec<Reference<'a, 'input>> {
    let mut references = Vec::new();
    match node.tag_name() {
        // The stops of a gradient refer to nothing.
        Some(tag) if tag.is_gradient() => {}
        // Masks, filters, paint servers and markers are ignored inside clip paths.
        Some(EId::ClipPath) => {
            push_link(node, AId::ClipPath, EId::ClipPath, &mut references);
            for_each_content_descendant(node, &mut |child| {
                push_link(child, AId::ClipPath, EId::ClipPath, &mut references)
            });
        }
        Some(EId::Mask) => {
            push_link(node, AId::Mask, EId::Mask, &mut references);
            for_each_content_descendant(node, &mut |child| push_references(child, &mut references));
        }
        Some(EId::Pattern) => {
            for_each_content_descendant(node, &mut |child| push_references(child, &mut references));
        }
        Some(EId::Filter) => {
            for child in node.descendants() {
                if child.tag_name() == Some(EId::FeImage) {
                    if let Some(link) = child.try_attribute::<SvgNode>(AId::Href) {
                        if link
                            .tag_name()
                            .is_some_and(|tag| tag.is_graphic() || matches!(tag, EId::G | EId::Switch | EId::Svg))
                        {
                            references.push(Reference::once(child, AId::Href, link));
                        }
                    }
                }
            }
        }
        Some(EId::Marker) => {
            for_each_content_descendant(node, &mut |child| push_references(child, &mut references));
        }
        // An element referenced by `feImage`.
        _ => {
            push_references(node, &mut references);
            for_each_content_descendant(node, &mut |child| push_references(child, &mut references));
        }
    }

    references
}

/// Calls `f` for each displayed descendant of `node`, skipping nested resources and other
/// definitions. Those are only rendered where they are referenced, and resources are visited on
/// their own.
fn for_each_content_descendant<'a, 'input: 'a>(node: SvgNode<'a, 'input>, f: &mut impl FnMut(SvgNode<'a, 'input>)) {
    for child in node.children().filter(|child| is_content(*child, node)) {
        f(child);
        for_each_content_descendant(child, f);
    }
}

/// Whether `child` is rendered with `node`.
fn is_content(child: SvgNode, node: SvgNode) -> bool {
    // A `use` stores a copy of the `symbol` it references as its child.
    let is_definition = is_resource(child)
        || child.tag_name() == Some(EId::Defs)
        || (child.tag_name() == Some(EId::Symbol) && node.tag_name() != Some(EId::Use));
    let is_hidden = child.attribute(AId::Display) == Some("none");
    !is_definition && !is_hidden
}

fn is_resource(node: SvgNode) -> bool {
    matches!(node.tag_name(), Some(EId::ClipPath | EId::Mask | EId::Pattern | EId::Filter | EId::Marker))
}

fn push_references<'a, 'input: 'a>(node: SvgNode<'a, 'input>, references: &mut Vec<Reference<'a, 'input>>) {
    if !node.is_element() {
        return;
    }

    push_link(node, AId::ClipPath, EId::ClipPath, references);
    push_link(node, AId::Mask, EId::Mask, references);

    if let Some(filters) = node.try_attribute::<Vec<crate::svg::svgtypes::FilterValue>>(AId::Filter) {
        for filter in filters {
            if let crate::svg::svgtypes::FilterValue::Url(id) = filter {
                if let Some(link) = node.document().element_by_id(id) {
                    if link.tag_name() == Some(EId::Filter) {
                        references.push(Reference::once(node, AId::Filter, link));
                    }
                }
            }
        }
    }

    // Paint and markers are inherited, so they have to be resolved like during conversion.
    for aid in [AId::Fill, AId::Stroke] {
        if let Some(value) = node.find_attribute::<&str>(aid) {
            if let Ok(crate::svg::svgtypes::Paint::FuncIRI(id, _)) = crate::svg::svgtypes::Paint::from_str(value) {
                if let Some(link) = node.document().element_by_id(id) {
                    if link.tag_name() == Some(EId::Pattern) || is_gradient(link) {
                        references.push(Reference::once(node, aid, link));
                    }
                }
            }
        }
    }

    let is_shape = matches!(
        node.tag_name(),
        Some(EId::Rect | EId::Circle | EId::Ellipse | EId::Line | EId::Polyline | EId::Polygon | EId::Path)
    );
    // Markers are never drawn inside a clip path.
    if is_shape && !node.ancestors().any(|n| n.tag_name() == Some(EId::ClipPath)) {
        for aid in [AId::MarkerStart, AId::MarkerMid, AId::MarkerEnd] {
            if let Some(link) = node.find_attribute::<SvgNode>(aid) {
                if link.tag_name() == Some(EId::Marker) {
                    let times = if aid == AId::MarkerMid { vertices(node) } else { 1 };
                    references.push(Reference { user: node, aid, target: link, times });
                }
            }
        }
    }
}

fn push_link<'a, 'input: 'a>(
    node: SvgNode<'a, 'input>,
    aid: AId,
    tag_name: EId,
    references: &mut Vec<Reference<'a, 'input>>,
) {
    if let Some(link) = node.try_attribute::<SvgNode>(aid) {
        if link.tag_name() == Some(tag_name) {
            references.push(Reference::once(node, aid, link));
        }
    }
}
