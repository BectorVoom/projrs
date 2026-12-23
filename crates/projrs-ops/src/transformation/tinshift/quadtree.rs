// Upstream: PROJ/src/quadtree.hpp

//! A small quadtree for point-in-rectangle searches.

const DEFAULT_SPLIT_RATIO: f64 = 0.55;
const BUCKET_CAPACITY: usize = 8;

/// An axis-aligned rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub(crate) minx: f64,
    pub(crate) miny: f64,
    pub(crate) maxx: f64,
    pub(crate) maxy: f64,
}

impl Rect {
    pub(crate) const fn new(minx: f64, miny: f64, maxx: f64, maxy: f64) -> Self {
        Self {
            minx,
            miny,
            maxx,
            maxy,
        }
    }

    fn is_contained_by(self, other: Self) -> bool {
        self.minx >= other.minx
            && self.maxx <= other.maxx
            && self.miny >= other.miny
            && self.maxy <= other.maxy
    }

    fn contains(self, x: f64, y: f64) -> bool {
        self.minx <= x && self.maxx >= x && self.miny <= y && self.maxy >= y
    }

    fn is_same(self, other: Self) -> bool {
        self.minx == other.minx
            && self.miny == other.miny
            && self.maxx == other.maxx
            && self.maxy == other.maxy
    }
}

#[derive(Clone, Debug)]
struct Node {
    rect: Rect,
    features: Vec<(u32, Rect)>,
    subnodes: Vec<Node>,
}

impl Node {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            features: Vec::new(),
            subnodes: Vec::new(),
        }
    }
}

/// A quadtree that stores item indices by their bounds.
#[derive(Clone, Debug)]
pub(crate) struct QuadTree {
    root: Node,
}

impl QuadTree {
    pub(crate) fn new(global_bounds: Rect) -> Self {
        Self {
            root: Node::new(global_bounds),
        }
    }

    pub(crate) fn insert(&mut self, feature: u32, feature_bounds: Rect) {
        insert(&mut self.root, feature, feature_bounds);
    }

    pub(crate) fn search(&self, x: f64, y: f64, features: &mut Vec<u32>) {
        search(&self.root, x, y, features);
    }
}

fn split_bounds(input: Rect) -> (Rect, Rect) {
    let mut out1 = input;
    let mut out2 = input;

    if (input.maxx - input.minx) > (input.maxy - input.miny) {
        let range = input.maxx - input.minx;
        out1.maxx = input.minx + range * DEFAULT_SPLIT_RATIO;
        out2.minx = input.maxx - range * DEFAULT_SPLIT_RATIO;
    } else {
        let range = input.maxy - input.miny;
        out1.maxy = input.miny + range * DEFAULT_SPLIT_RATIO;
        out2.miny = input.maxy - range * DEFAULT_SPLIT_RATIO;
    }
    (out1, out2)
}

fn insert(node: &mut Node, feature: u32, feature_bounds: Rect) {
    if node.subnodes.is_empty() {
        if node.features.len() >= BUCKET_CAPACITY {
            let (half1, half2) = split_bounds(node.rect);
            let (quad1, quad2) = split_bounds(half1);
            let (quad3, quad4) = split_bounds(half2);

            if !node.rect.is_same(quad1)
                && !node.rect.is_same(quad2)
                && !node.rect.is_same(quad3)
                && !node.rect.is_same(quad4)
                && (feature_bounds.is_contained_by(quad1)
                    || feature_bounds.is_contained_by(quad2)
                    || feature_bounds.is_contained_by(quad3)
                    || feature_bounds.is_contained_by(quad4))
            {
                let old = core::mem::take(&mut node.features);
                node.subnodes = vec![
                    Node::new(quad1),
                    Node::new(quad2),
                    Node::new(quad3),
                    Node::new(quad4),
                ];
                for (old_feature, old_bounds) in old {
                    insert(node, old_feature, old_bounds);
                }
                insert(node, feature, feature_bounds);
                return;
            }
        }
    } else {
        for subnode in &mut node.subnodes {
            if feature_bounds.is_contained_by(subnode.rect) {
                insert(subnode, feature, feature_bounds);
                return;
            }
        }
    }

    node.features.push((feature, feature_bounds));
}

fn search(node: &Node, x: f64, y: f64, features: &mut Vec<u32>) {
    if !node.rect.contains(x, y) {
        return;
    }

    for (feature, rect) in &node.features {
        if rect.contains(x, y) {
            features.push(*feature);
        }
    }

    for subnode in &node.subnodes {
        search(subnode, x, y, features);
    }
}
