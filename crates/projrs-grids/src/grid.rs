// Upstream: PROJ/src/grids.cpp
// Upstream: PROJ/src/grids.hpp

//! Grids and the grids inside them.

use std::fmt;
use std::sync::Arc;

use crate::{Extent, GridError};

/// How far a point may lie outside a horizontal grid, in cells.
pub(crate) const EDGE_TOLERANCE: f64 = 1e-5;

/// What a grid holds. The three kinds are [`Horizontal`], [`Vertical`], and
/// [`Generic`].
pub trait GridKind: Sized + 'static {
    /// Reads the values.
    type Values: ?Sized + Send + Sync;

    /// How far a point may lie outside a grid.
    fn edge_tolerance(_extent: &Extent) -> f64 {
        0.0
    }

    /// Opens the grids of a file.
    ///
    /// # Errors
    /// Returns an error if the file is no grid of this kind.
    fn open(files: &dyn crate::GridFiles, name: &str) -> Result<crate::GridSet<Self>, GridError>;

    /// A value from the metadata of the file, or an empty text.
    fn metadata<'a>(values: &'a Self::Values, key: &str) -> &'a str;

    /// Whether the file has changed since it was opened.
    fn has_changed(values: &Self::Values) -> bool;
}

/// Shifts of longitude and latitude, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    /// Shift of the longitude.
    pub longitude: f32,
    /// Shift of the latitude.
    pub latitude: f32,
}

/// Marks grids with shifts of longitude and latitude.
#[derive(Clone, Copy, Debug)]
pub enum Horizontal {}

/// Marks grids with shifts of the height.
#[derive(Clone, Copy, Debug)]
pub enum Vertical {}

/// Marks grids with any number of values per node.
#[derive(Clone, Copy, Debug)]
pub enum Generic {}

/// Values of a [`Horizontal`] grid. Column 0 is in the west, and row 0 in the south.
pub trait HorizontalValues: Send + Sync {
    /// The shift at a node.
    ///
    /// Files of the NTv1, NTv2, and `CTable2` formats count western longitudes as
    /// positive. With `is_east_positive`, their longitude shift changes its sign.
    ///
    /// # Errors
    /// Returns an error if there is no such node or the file cannot be read.
    fn shift_at(&self, x: usize, y: usize, is_east_positive: bool) -> Result<Shift, GridError>;

    /// As [`GridKind::metadata`].
    fn metadata(&self, _key: &str) -> &str {
        ""
    }

    /// As [`GridKind::has_changed`].
    fn has_changed(&self) -> bool;
}

/// Values of a [`Vertical`] grid. Column 0 is in the west, and row 0 in the south.
pub trait VerticalValues: Send + Sync {
    /// The value at a node.
    ///
    /// # Errors
    /// Returns an error if there is no such node or the file cannot be read.
    fn value_at(&self, x: usize, y: usize) -> Result<f32, GridError>;

    /// Whether a value stands for no data. `multiplier` is the factor of the
    /// operation that uses the grid.
    fn is_missing(&self, value: f32, multiplier: f64) -> bool;

    /// As [`GridKind::metadata`].
    fn metadata(&self, _key: &str) -> &str {
        ""
    }

    /// As [`GridKind::has_changed`].
    fn has_changed(&self) -> bool;
}

/// Values of a [`Generic`] grid. Column 0 is in the west, and row 0 in the south.
pub trait GenericValues: Send + Sync {
    /// The number of values per node.
    fn sample_count(&self) -> usize;

    /// The unit of a sample, or an empty text.
    fn unit(&self, sample: usize) -> &str;

    /// What a sample means, such as `east_offset`, or an empty text.
    fn description(&self, sample: usize) -> &str;

    /// What the grid is for, such as `HORIZONTAL_OFFSET` (`TYPE` in the metadata).
    fn purpose(&self) -> &str;

    /// One value of a node.
    ///
    /// # Errors
    /// Returns an error if there is no such node or sample, or if the file cannot be
    /// read.
    fn value_at(&self, x: usize, y: usize, sample: usize) -> Result<f32, GridError>;

    /// The values of `samples` for a block of nodes, row by row. Returns false if one
    /// of them stands for no data; the values are not complete then.
    ///
    /// # Errors
    /// As [`GenericValues::value_at`].
    fn values_at(
        &self,
        start: [usize; 2],
        count: [usize; 2],
        samples: &[usize],
        values: &mut Vec<f32>,
    ) -> Result<bool, GridError> {
        values.clear();
        for y in start[1]..start[1] + count[1] {
            for x in start[0]..start[0] + count[0] {
                for sample in samples {
                    values.push(self.value_at(x, y, *sample)?);
                }
            }
        }
        Ok(true)
    }

    /// A value from the metadata, of one sample or of the whole grid.
    fn metadata(&self, key: &str, sample: Option<usize>) -> &str;

    /// As [`GridKind::has_changed`].
    fn has_changed(&self) -> bool;
}

/// One grid, and finer grids for parts of its area.
pub struct Grid<K: GridKind> {
    name: String,
    width: usize,
    height: usize,
    extent: Extent,
    children: Vec<Arc<Grid<K>>>,
    /// `None` for the grid `null`.
    values: Option<Box<K::Values>>,
}

impl<K: GridKind> Grid<K> {
    /// Creates a grid without children.
    #[must_use]
    pub fn new(
        name: String,
        [width, height]: [usize; 2],
        extent: Extent,
        values: Box<K::Values>,
    ) -> Self {
        Self {
            name,
            width,
            height,
            extent,
            children: Vec::new(),
            values: Some(values),
        }
    }

    /// The grid `null`, which covers the world and changes nothing.
    pub(crate) fn null() -> Self {
        Self {
            name: "null".to_owned(),
            width: 3,
            height: 3,
            extent: Extent::world(),
            children: Vec::new(),
            values: None,
        }
    }

    /// The name of the grid.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The number of columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// The number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// The area.
    #[must_use]
    pub const fn extent(&self) -> &Extent {
        &self.extent
    }

    /// The finer grids inside.
    #[must_use]
    pub fn children(&self) -> &[Arc<Self>] {
        &self.children
    }

    /// The values, or `None` for the grid `null`.
    #[must_use]
    pub fn values(&self) -> Option<&K::Values> {
        self.values.as_deref()
    }

    /// Whether this is the grid `null`.
    #[must_use]
    pub const fn is_null(&self) -> bool {
        self.values.is_none()
    }

    /// Whether the file has changed since it was opened.
    #[must_use]
    pub fn has_changed(&self) -> bool {
        self.values().is_some_and(K::has_changed)
    }

    fn metadata(&self, key: &str) -> &str {
        self.values().map_or("", |values| K::metadata(values, key))
    }

    /// The finest grid for a point. The point must be inside this grid.
    #[must_use]
    pub fn finest_at(self: &Arc<Self>, x: f64, y: f64) -> &Arc<Self> {
        let mut grid = self;
        while let Some(child) = find_at(&grid.children, x, y) {
            grid = child;
        }
        grid
    }
}

/// The first of several grids that covers a point.
pub(crate) fn find_at<K: GridKind>(
    grids: &[Arc<Grid<K>>],
    x: f64,
    y: f64,
) -> Option<&Arc<Grid<K>>> {
    grids.iter().find(|grid| {
        let extent = &grid.extent;
        grid.is_null() || extent.contains_point(x, y, K::edge_tolerance(extent))
    })
}

impl<K: GridKind> fmt::Debug for Grid<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Grid")
            .field("name", &self.name)
            .field("size", &[self.width, self.height])
            .field("extent", &self.extent)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

/// Puts the grids of a file inside each other.
///
/// Grids come in the order of the file. A parent must come before its children.
pub struct Hierarchy<K: GridKind> {
    nodes: Vec<Node<K>>,
    names: std::collections::HashMap<Vec<u8>, usize>,
}

struct Node<K: GridKind> {
    grid: Grid<K>,
    parent: Option<usize>,
}

impl<K: GridKind> Default for Hierarchy<K> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            names: std::collections::HashMap::new(),
        }
    }
}

impl<K: GridKind> Hierarchy<K> {
    /// Adds a grid of an NTv2 file. Only the names count.
    pub(crate) fn add_named(&mut self, name: &[u8], parent: &[u8], grid: Grid<K>) {
        let parent = self.names.get(parent).copied();
        self.names.insert(name.to_owned(), self.nodes.len());
        self.nodes.push(Node { grid, parent });
    }

    /// Adds a grid by the names of itself and its parent. Without usable names, the
    /// extents decide (`insertIntoHierarchy`).
    pub fn add(&mut self, name: &str, parent_name: &str, grid: Grid<K>) {
        let parent = if parent_name.is_empty() && !name.is_empty() {
            None
        } else {
            let named = if parent_name == name {
                // Upstream registers a grid before it looks for the parent, and then
                // would put it into itself.
                None
            } else {
                self.names.get(parent_name.as_bytes()).copied()
            };
            named
                .filter(|_| !parent_name.is_empty())
                .filter(|index| self.nodes[*index].grid.extent.contains(&grid.extent))
                .or_else(|| self.find_parent(&grid))
        };
        if !name.is_empty() {
            self.names
                .insert(name.as_bytes().to_owned(), self.nodes.len());
        }
        self.nodes.push(Node { grid, parent });
    }

    /// The deepest grid whose extent holds that of `grid`.
    fn find_parent(&self, grid: &Grid<K>) -> Option<usize> {
        let purpose = grid.metadata("TYPE");
        let is_suitable = |index: &usize| {
            let candidate = &self.nodes[*index].grid;
            candidate.extent.contains(&grid.extent)
        };
        let has_purpose = |index: &usize| {
            purpose.is_empty() || self.nodes[*index].grid.metadata("TYPE") == purpose
        };
        let mut parent = self
            .children_of(None)
            .filter(has_purpose)
            .find(is_suitable)?;
        while let Some(child) = self.children_of(Some(parent)).find(is_suitable) {
            parent = child;
        }
        Some(parent)
    }

    fn children_of(&self, parent: Option<usize>) -> impl Iterator<Item = usize> + '_ {
        let nodes = self.nodes.iter().enumerate();
        nodes
            .filter(move |(_, node)| node.parent == parent)
            .map(|(index, _)| index)
    }

    /// The grids that are in no other one, with their children.
    #[must_use]
    pub fn finish(self) -> Vec<Arc<Grid<K>>> {
        let mut top = Vec::new();
        let mut children: Vec<Vec<Arc<Grid<K>>>> = Vec::new();
        children.resize_with(self.nodes.len(), Vec::new);
        // A parent comes before its children, so the last grid is complete.
        for (index, node) in self.nodes.into_iter().enumerate().rev() {
            let mut grid = node.grid;
            grid.children = std::mem::take(&mut children[index]);
            grid.children.reverse();
            match node.parent {
                Some(parent) => children[parent].push(Arc::new(grid)),
                None => top.push(Arc::new(grid)),
            }
        }
        top.reverse();
        top
    }
}

impl GridKind for Horizontal {
    type Values = dyn HorizontalValues;

    fn edge_tolerance(extent: &Extent) -> f64 {
        (extent.step_x + extent.step_y) * EDGE_TOLERANCE
    }

    fn open(files: &dyn crate::GridFiles, name: &str) -> Result<crate::GridSet<Self>, GridError> {
        crate::format::open_horizontal(files, name)
    }

    fn metadata<'a>(values: &'a Self::Values, key: &str) -> &'a str {
        values.metadata(key)
    }

    fn has_changed(values: &Self::Values) -> bool {
        values.has_changed()
    }
}

impl GridKind for Vertical {
    type Values = dyn VerticalValues;

    fn open(files: &dyn crate::GridFiles, name: &str) -> Result<crate::GridSet<Self>, GridError> {
        crate::format::open_vertical(files, name)
    }

    fn metadata<'a>(values: &'a Self::Values, key: &str) -> &'a str {
        values.metadata(key)
    }

    fn has_changed(values: &Self::Values) -> bool {
        values.has_changed()
    }
}

impl GridKind for Generic {
    type Values = dyn GenericValues;

    fn open(files: &dyn crate::GridFiles, name: &str) -> Result<crate::GridSet<Self>, GridError> {
        crate::format::open_generic(files, name)
    }

    fn metadata<'a>(values: &'a Self::Values, key: &str) -> &'a str {
        values.metadata(key, None)
    }

    fn has_changed(values: &Self::Values) -> bool {
        values.has_changed()
    }
}
