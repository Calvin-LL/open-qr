use std::hash::{Hash, Hasher};

use crate::generate::canvas::Vertex;

pub mod count_bits;
pub mod round_up_to_odd;
pub mod to_precision;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XY<T>(pub T, pub T)
where
    T: Copy + Clone;

impl<T: Copy + Clone> XY<T> {
    pub fn x(&self) -> T {
        self.0
    }
    pub fn y(&self) -> T {
        self.1
    }
    pub fn row(&self) -> T {
        self.y()
    }
    pub fn col(&self) -> T {
        self.x()
    }

    pub fn to_row_col(&self) -> RowCol<T> {
        RowCol(self.1, self.0)
    }
}

impl<T: Hash + Copy + Clone> Hash for XY<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.hash(state);
    }
}

impl<T: Eq + Copy + Clone> Eq for XY<T> {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowCol<T>(pub T, pub T)
where
    T: Copy + Clone;

impl<T: Copy + Clone> RowCol<T> {
    pub fn row(&self) -> T {
        self.0
    }
    pub fn col(&self) -> T {
        self.1
    }
    pub fn x(&self) -> T {
        self.col()
    }
    pub fn y(&self) -> T {
        self.row()
    }
}

impl<T: Copy + Clone + Into<f32>> RowCol<T> {
    pub fn to_vertex(&self) -> Vertex {
        Vertex::new(self.x().into(), self.y().into())
    }
}

impl<T: Hash + Copy + Clone> Hash for RowCol<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.hash(state);
    }
}

impl<T: Eq + Copy + Clone> Eq for RowCol<T> {}
