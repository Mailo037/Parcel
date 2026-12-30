//! The tree of an HTML page. html5ever reads the page as a browser would, the nodes lie in one vector.
//! Reading stops as soon as a page turns out to be a bomb.

use std::borrow::Cow;
use std::cell::RefCell;
use std::time::{Duration, Instant};

use html5ever::interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, LocalName, Namespace, QualName, local_name, ns, parse_document};

const MAX_NODES: usize = 100_000;
const MAX_DEPTH: u32 = 1_000;
/// Deeper tags are left out when writing, their text stays. WebKit shows nothing at 2,000 levels.
const MAX_WRITTEN_DEPTH: usize = 250;
/// A single tag with 100,000 attributes or a broken nesting can keep the parser busy without adding many nodes.
const MAX_TIME: Duration = Duration::from_secs(2);
/// The limits are checked after each piece of this many bytes.
const PIECE: usize = 1024;

/// Elements that vanish with everything in them.
pub const DROPPED: &[&str] = &[
    "applet",
    "audio",
    "canvas",
    "embed",
    "head",
    "iframe",
    "math",
    "noembed",
    "noframes",
    "noscript",
    "object",
    "plaintext",
    "script",
    "select",
    "style",
    "svg",
    "template",
    "textarea",
    "title",
    "video",
    "xmp",
];

const VOID: &[&str] =
    &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];

pub type Id = usize;
const ROOT: Id = 0;

pub enum Data {
    Element(Element),
    Text(StrTendril),
    /// The page itself, comments and the like.
    Other,
}

pub struct Element {
    name: QualName,
    attrs: Vec<Attribute>,
    annotation: bool,
    template: Option<Id>,
}

impl Element {
    /// Empty for elements of SVG and MathML.
    pub fn tag(&self) -> &str {
        if self.name.ns == ns!(html) { &self.name.local } else { "" }
    }

    pub fn rename(&mut self, tag: &str) {
        self.name.local = tag.into();
    }

    pub fn is_dropped(&self) -> bool {
        self.name.ns != ns!(html) || DROPPED.contains(&self.tag())
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|attr| &*attr.name.local == name).map(|attr| &*attr.value)
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.remove(name);
        let name = QualName::new(None, ns!(), LocalName::from(name));
        self.attrs.push(Attribute { name, value: value.into() });
    }

    pub fn remove(&mut self, name: &str) {
        self.attrs.retain(|attr| &*attr.name.local != name);
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&str, &str) -> bool) {
        self.attrs.retain(|attr| keep(&attr.name.local, &attr.value));
    }

    #[cfg(test)]
    pub fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        self.attrs.iter().map(|attr| (&*attr.name.local, &*attr.value))
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.get("class").is_some_and(|all| all.split_ascii_whitespace().any(|one| one.eq_ignore_ascii_case(class)))
    }
}

struct Node {
    data: Data,
    depth: u32,
    parent: Option<Id>,
    before: Option<Id>,
    after: Option<Id>,
    first: Option<Id>,
    last: Option<Id>,
}

#[derive(Default)]
pub struct Tree {
    nodes: Vec<Node>,
    deepest: u32,
}

/// One step on the way through a part of the tree.
#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    Enter(Id),
    Leave(Id),
}

impl Tree {
    /// `Err` holds what was read before a limit was reached. Good enough for its text.
    pub fn parse(html: &str) -> Result<Tree, Tree> {
        let mut tree = Tree::default();
        tree.add(Data::Other);
        let mut parser = parse_document(Sink(RefCell::new(tree)), Default::default());
        let started = Instant::now();
        let mut rest = html;
        while !rest.is_empty() {
            let (piece, tail) = rest.split_at(rest.floor_char_boundary(PIECE));
            rest = tail;
            parser.process(piece.into());
            if parser.tokenizer.sink.sink.0.borrow().is_too_much() || started.elapsed() > MAX_TIME {
                return Err(parser.finish());
            }
        }
        let tree = parser.finish();
        if tree.is_too_much() { Err(tree) } else { Ok(tree) }
    }

    fn is_too_much(&self) -> bool {
        self.nodes.len() > MAX_NODES || self.deepest > MAX_DEPTH
    }

    /// The `<body>`, or the whole page when there is none.
    pub fn body(&self) -> Id {
        self.page().and_then(|page| self.children(page).find(|id| self.tag(*id) == "body")).unwrap_or(ROOT)
    }

    /// The `<html>` element.
    pub fn page(&self) -> Option<Id> {
        self.children(ROOT).find(|id| self.tag(*id) == "html")
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn data(&self, id: Id) -> &Data {
        &self.nodes[id].data
    }

    pub fn element(&self, id: Id) -> Option<&Element> {
        match &self.nodes[id].data {
            Data::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn element_mut(&mut self, id: Id) -> Option<&mut Element> {
        match &mut self.nodes[id].data {
            Data::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn tag(&self, id: Id) -> &str {
        self.element(id).map_or("", Element::tag)
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.nodes[id].parent
    }

    pub fn before(&self, id: Id) -> Option<Id> {
        self.nodes[id].before
    }

    pub fn after(&self, id: Id) -> Option<Id> {
        self.nodes[id].after
    }

    pub fn children(&self, id: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(self.nodes[id].first, |id| self.nodes[*id].after)
    }

    pub fn walk(&self, from: Id) -> Walk<'_> {
        Walk { tree: self, from, next: Some(Step::Enter(from)) }
    }

    /// All nodes below `from` in the order of the page.
    pub fn below(&self, from: Id) -> impl Iterator<Item = Id> {
        self.walk(from).filter_map(|step| if let Step::Enter(id) = step { Some(id) } else { None }).skip(1)
    }

    pub fn detach(&mut self, id: Id) {
        let node = &mut self.nodes[id];
        let (parent, before, after) = (node.parent.take(), node.before.take(), node.after.take());
        match before {
            Some(before) => self.nodes[before].after = after,
            None => parent.into_iter().for_each(|parent| self.nodes[parent].first = after),
        }
        match after {
            Some(after) => self.nodes[after].before = before,
            None => parent.into_iter().for_each(|parent| self.nodes[parent].last = before),
        }
    }

    pub fn append(&mut self, parent: Id, id: Id) {
        self.detach(id);
        let last = self.nodes[parent].last.replace(id);
        match last {
            Some(last) => self.nodes[last].after = Some(id),
            None => self.nodes[parent].first = Some(id),
        }
        self.placed(id, parent, last, None);
    }

    pub fn insert_before(&mut self, sibling: Id, id: Id) {
        self.detach(id);
        let Some(parent) = self.nodes[sibling].parent else { return };
        let before = self.nodes[sibling].before.replace(id);
        match before {
            Some(before) => self.nodes[before].after = Some(id),
            None => self.nodes[parent].first = Some(id),
        }
        self.placed(id, parent, before, Some(sibling));
    }

    fn placed(&mut self, id: Id, parent: Id, before: Option<Id>, after: Option<Id>) {
        let depth = self.nodes[parent].depth + 1;
        self.deepest = self.deepest.max(depth);
        let node = &mut self.nodes[id];
        (node.parent, node.before, node.after, node.depth) = (Some(parent), before, after, depth);
    }

    fn add(&mut self, data: Data) -> Id {
        self.nodes.push(Node { data, depth: 0, parent: None, before: None, after: None, first: None, last: None });
        self.nodes.len() - 1
    }

    pub fn add_element(&mut self, tag: &str) -> Id {
        let name = QualName::new(None, ns!(html), LocalName::from(tag));
        self.add(Data::Element(Element { name, attrs: vec![], annotation: false, template: None }))
    }

    /// Joins `text` with the text node in front of the place, if there is one.
    fn add_text(&mut self, before: Option<Id>, text: StrTendril) -> Option<Id> {
        if let Some(Data::Text(there)) = before.map(|id| &mut self.nodes[id].data) {
            there.push_tendril(&text);
            return None;
        }
        Some(self.add(Data::Text(text)))
    }

    /// Writes `from` and everything in it, except what is dropped anyway.
    pub fn write(&self, from: Id) -> String {
        let mut out = String::new();
        let mut depth = 0;
        let mut walk = self.walk(from);
        while let Some(step) = walk.next() {
            match step {
                Step::Enter(id) => match self.data(id) {
                    Data::Element(element) if element.is_dropped() => walk.skip_children(),
                    Data::Element(element) => {
                        depth += 1;
                        if depth <= MAX_WRITTEN_DEPTH {
                            write_tag(element, &mut out);
                        }
                    }
                    Data::Text(text) => escape(text, &mut out),
                    Data::Other => {}
                },
                Step::Leave(id) => {
                    if let Some(element) = self.element(id).filter(|element| !element.is_dropped()) {
                        if depth <= MAX_WRITTEN_DEPTH && !VOID.contains(&element.tag()) {
                            out.push_str("</");
                            out.push_str(element.tag());
                            out.push('>');
                        }
                        depth -= 1;
                    }
                }
            }
        }
        out
    }
}

fn write_tag(element: &Element, out: &mut String) {
    out.push('<');
    out.push_str(element.tag());
    for attr in &element.attrs {
        let name = &*attr.name.local;
        // Names like `"><script` are possible.
        if name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':')) {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            escape(&attr.value, out);
            out.push('"');
        }
    }
    out.push('>');
}

pub fn escape(text: &str, out: &mut String) {
    let mut done = 0;
    for (at, byte) in text.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => continue,
        };
        out.push_str(&text[done..at]);
        out.push_str(entity);
        done = at + 1;
    }
    out.push_str(&text[done..]);
}

/// Goes through a part of the tree without recursion, so that depth costs no stack.
pub struct Walk<'t> {
    tree: &'t Tree,
    from: Id,
    next: Option<Step>,
}

impl Walk<'_> {
    /// After `Enter`: goes on with `Leave` of the same node.
    pub fn skip_children(&mut self) {
        if let Some(Step::Enter(child)) = self.next {
            self.next = self.tree.parent(child).map(Step::Leave);
        }
    }
}

impl Iterator for Walk<'_> {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        let step = self.next?;
        self.next = match step {
            Step::Enter(id) => Some(self.tree.nodes[id].first.map_or(Step::Leave(id), Step::Enter)),
            Step::Leave(id) if id == self.from => None,
            Step::Leave(id) => {
                let node = &self.tree.nodes[id];
                node.after.map(Step::Enter).or(node.parent.map(Step::Leave))
            }
        };
        Some(step)
    }
}

/// What html5ever builds the tree with.
struct Sink(RefCell<Tree>);

#[derive(Debug)]
struct Name(QualName);

impl ElemName for Name {
    fn ns(&self) -> &Namespace {
        &self.0.ns
    }

    fn local_name(&self) -> &LocalName {
        &self.0.local
    }
}

impl TreeSink for Sink {
    type Handle = Id;
    type Output = Tree;
    type ElemName<'a> = Name;

    fn finish(self) -> Tree {
        self.0.into_inner()
    }

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> Id {
        ROOT
    }

    fn elem_name<'a>(&'a self, id: &'a Id) -> Name {
        let empty = || QualName::new(None, ns!(), local_name!(""));
        Name(self.0.borrow().element(*id).map_or_else(empty, |element| element.name.clone()))
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Id {
        let mut tree = self.0.borrow_mut();
        let template = flags.template.then(|| tree.add(Data::Other));
        tree.add(Data::Element(Element { name, attrs, annotation: flags.mathml_annotation_xml_integration_point, template }))
    }

    fn create_comment(&self, _: StrTendril) -> Id {
        self.0.borrow_mut().add(Data::Other)
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Id {
        self.0.borrow_mut().add(Data::Other)
    }

    fn append(&self, parent: &Id, child: NodeOrText<Id>) {
        let mut tree = self.0.borrow_mut();
        let last = tree.nodes[*parent].last;
        let id = match child {
            NodeOrText::AppendNode(id) => Some(id),
            NodeOrText::AppendText(text) => tree.add_text(last, text),
        };
        if let Some(id) = id {
            tree.append(*parent, id);
        }
    }

    fn append_before_sibling(&self, sibling: &Id, child: NodeOrText<Id>) {
        let mut tree = self.0.borrow_mut();
        let before = tree.before(*sibling);
        let id = match child {
            NodeOrText::AppendNode(id) => Some(id),
            NodeOrText::AppendText(text) => tree.add_text(before, text),
        };
        if let Some(id) = id {
            tree.insert_before(*sibling, id);
        }
    }

    fn append_based_on_parent_node(&self, element: &Id, other: &Id, child: NodeOrText<Id>) {
        let has_parent = self.0.borrow().parent(*element).is_some();
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(other, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, id: &Id) -> Id {
        self.0.borrow().element(*id).and_then(|element| element.template).unwrap_or(ROOT)
    }

    fn same_node(&self, one: &Id, other: &Id) -> bool {
        one == other
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn add_attrs_if_missing(&self, id: &Id, attrs: Vec<Attribute>) {
        if let Some(element) = self.0.borrow_mut().element_mut(*id) {
            for attr in attrs {
                if element.attrs.iter().all(|there| there.name != attr.name) {
                    element.attrs.push(attr);
                }
            }
        }
    }

    fn remove_from_parent(&self, id: &Id) {
        self.0.borrow_mut().detach(*id);
    }

    fn reparent_children(&self, from: &Id, to: &Id) {
        let mut tree = self.0.borrow_mut();
        while let Some(child) = tree.nodes[*from].first {
            tree.append(*to, child);
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, id: &Id) -> bool {
        self.0.borrow().element(*id).is_some_and(|element| element.annotation)
    }
}
