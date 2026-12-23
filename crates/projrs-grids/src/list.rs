// Upstream: PROJ/src/grids.cpp

//! The grid files of one operation.

use std::fmt;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use crate::grid::{Grid, GridKind, find_at};
use crate::{GridError, GridFiles};

/// The grids of one file.
#[derive(Debug)]
pub struct GridSet<K: GridKind> {
    name: String,
    format: &'static str,
    grids: Vec<Arc<Grid<K>>>,
}

impl<K: GridKind> GridSet<K> {
    /// Creates a set from the grids that are in no other one.
    #[must_use]
    pub const fn new(name: String, format: &'static str, grids: Vec<Arc<Grid<K>>>) -> Self {
        Self {
            name,
            format,
            grids,
        }
    }

    /// The set of the name `null`.
    pub(crate) fn null() -> Self {
        Self::new("null".to_owned(), "null", vec![Arc::new(Grid::null())])
    }

    /// The path or address of the file.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The format, such as `ntv2`.
    #[must_use]
    pub const fn format(&self) -> &'static str {
        self.format
    }

    /// The grids that are in no other one.
    #[must_use]
    pub fn grids(&self) -> &[Arc<Grid<K>>] {
        &self.grids
    }

    /// The finest grid for a point.
    #[must_use]
    pub fn grid_at(&self, x: f64, y: f64) -> Option<&Arc<Grid<K>>> {
        find_at(&self.grids, x, y).map(|grid| grid.finest_at(x, y))
    }
}

/// A grid that was found for a point.
#[derive(Debug)]
pub struct FoundGrid<K: GridKind> {
    /// The grid.
    pub grid: Arc<Grid<K>>,
    /// The file that it is in.
    pub set: Arc<GridSet<K>>,
    index: usize,
}

/// The files of a `+grids` parameter.
pub struct GridList<K: GridKind> {
    files: Arc<dyn GridFiles>,
    names: String,
    slots: OnceLock<Result<Vec<Slot<K>>, GridError>>,
}

/// A file, which is opened again after a change.
#[derive(Debug)]
struct Slot<K: GridKind> {
    name: String,
    current: RwLock<Arc<GridSet<K>>>,
}

impl<K: GridKind> Slot<K> {
    fn current(&self) -> Arc<GridSet<K>> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl<K: GridKind> GridList<K> {
    /// Opens the files of a list such as `first.gsb,@second.gsb`. A missing file with
    /// an `@` in front is left out.
    ///
    /// # Errors
    /// Returns an error if a file without `@` cannot be opened.
    pub fn open(files: Arc<dyn GridFiles>, names: &str) -> Result<Self, GridError> {
        let list = Self::deferred(files, names);
        list.slots()?;
        Ok(list)
    }

    /// Creates a list that opens its files when the first point needs them.
    #[must_use]
    pub fn deferred(files: Arc<dyn GridFiles>, names: &str) -> Self {
        Self {
            files,
            names: names.to_owned(),
            slots: OnceLock::new(),
        }
    }

    fn slots(&self) -> Result<&[Slot<K>], GridError> {
        let slots = self.slots.get_or_init(|| {
            let mut slots = Vec::new();
            for name in self.names.split(',') {
                let (name, is_optional) = match name.strip_prefix('@') {
                    Some(name) => (name, true),
                    None => (name, false),
                };
                match K::open(self.files.as_ref(), name) {
                    Ok(set) => slots.push(Slot {
                        name: name.to_owned(),
                        current: RwLock::new(Arc::new(set)),
                    }),
                    Err(_) if is_optional => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(slots)
        });
        match slots {
            Ok(slots) => Ok(slots),
            Err(error) => Err(error.clone()),
        }
    }

    /// Whether no file could be opened, so that the operation changes nothing.
    ///
    /// # Errors
    /// Returns an error if a required file cannot be opened.
    pub fn is_empty(&self) -> Result<bool, GridError> {
        Ok(self.slots()?.is_empty())
    }

    /// The files, in the order of the list.
    ///
    /// # Errors
    /// As [`GridList::is_empty`].
    pub fn sets(&self) -> Result<Vec<Arc<GridSet<K>>>, GridError> {
        Ok(self.slots()?.iter().map(Slot::current).collect())
    }

    /// The finest grid of the first file that covers a point.
    ///
    /// # Errors
    /// As [`GridList::is_empty`].
    pub fn find(&self, x: f64, y: f64) -> Result<Option<FoundGrid<K>>, GridError> {
        self.find_in(|set| set.grid_at(x, y))
    }

    /// The grid that `choose` takes from the first file that has one.
    ///
    /// # Errors
    /// As [`GridList::is_empty`].
    pub fn find_in(
        &self,
        choose: impl Fn(&GridSet<K>) -> Option<&Arc<Grid<K>>>,
    ) -> Result<Option<FoundGrid<K>>, GridError> {
        for (index, slot) in self.slots()?.iter().enumerate() {
            let set = slot.current();
            if let Some(grid) = choose(&set) {
                let grid = Arc::clone(grid);
                return Ok(Some(FoundGrid { grid, set, index }));
            }
        }
        Ok(None)
    }

    /// Opens a file again that has changed. The search for a grid must then start
    /// again. If another thread was faster, its result stays.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened any more. The next call tries it
    /// again.
    pub fn reopen(&self, found: &FoundGrid<K>) -> Result<(), GridError> {
        let Some(slot) = self.slots()?.get(found.index) else {
            return Ok(());
        };
        let mut current = slot.current.write().unwrap_or_else(PoisonError::into_inner);
        if Arc::ptr_eq(&current, &found.set) {
            *current = Arc::new(K::open(self.files.as_ref(), &slot.name)?);
        }
        Ok(())
    }
}

impl<K: GridKind> fmt::Debug for GridList<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GridList")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}
