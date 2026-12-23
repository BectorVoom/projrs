// Upstream: PROJ/src/projections/igh.cpp
// Upstream: PROJ/src/projections/imoll.cpp

//! One lobe of an interrupted Goode or Mollweide projection.

use projrs_core::TransformError;

use super::{GeneralSinusoidal, Mollweide, Projection};

/// Slack at the edges of a zone.
pub(super) const EPSILON: f64 = 1.0e-10;

/// Whether a value is in a range, with the slack of the zone edges.
pub(super) fn within(value: f64, start: f64, end: f64) -> bool {
    value >= start - EPSILON && value <= end + EPSILON
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Sinusoidal(GeneralSinusoidal),
    Mollweide(Mollweide),
}

/// A sub-projection with its offsets and central meridian.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Zone {
    piece: Piece,
    x0: f64,
    y0: f64,
    lam0: f64,
}

impl Zone {
    pub(super) fn sinusoidal(x0: f64, y0: f64, lam0: f64) -> Self {
        let piece = Piece::Sinusoidal(GeneralSinusoidal::new(0.0, 1.0));
        Self {
            piece,
            x0,
            y0,
            lam0,
        }
    }

    pub(super) fn mollweide(x0: f64, y0: f64, lam0: f64) -> Self {
        let piece = Piece::Mollweide(Mollweide::new());
        Self {
            piece,
            x0,
            y0,
            lam0,
        }
    }

    /// The sub-projection alone, without offsets and central meridian.
    pub(super) fn piece_project(&self, lam: f64, phi: f64) -> Result<(f64, f64), TransformError> {
        match &self.piece {
            Piece::Sinusoidal(piece) => piece.project(lam, phi),
            Piece::Mollweide(piece) => piece.project(lam, phi),
        }
    }

    pub(super) fn project(&self, lam: f64, phi: f64) -> Result<(f64, f64), TransformError> {
        let (x, y) = self.piece_project(lam - self.lam0, phi)?;
        Ok((x + self.x0, y + self.y0))
    }

    pub(super) fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x = x - self.x0;
        let y = y - self.y0;
        let (lam, phi) = match &self.piece {
            Piece::Sinusoidal(piece) => piece.unproject(x, y)?,
            Piece::Mollweide(piece) => piece.unproject(x, y)?,
        };
        Ok((lam + self.lam0, phi))
    }

    /// This zone, moved east so that it meets `other` at a meridian
    /// (`compute_zone_offset`).
    pub(super) fn matched(
        mut self,
        other: &Self,
        lam: f64,
        phi: f64,
        other_phi: f64,
    ) -> Result<Self, TransformError> {
        let (x, _) = self.piece_project(lam - self.lam0, phi)?;
        let (other_x, _) = other.piece_project(lam - other.lam0, other_phi)?;
        self.x0 += (other_x + other.x0) - (x + self.x0);
        Ok(self)
    }
}
