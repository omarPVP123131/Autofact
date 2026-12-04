//! Rejilla del mundo y direcciones.

/// Direcciones cardinales de la rejilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    North,
    East,
    South,
    West,
}

impl Dir {
    /// Desplazamiento `(dx, dy)` en coordenadas de celda.
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::North => (0, -1),
            Dir::East => (1, 0),
            Dir::South => (0, 1),
            Dir::West => (-1, 0),
        }
    }

    /// Rotación 90° en sentido horario.
    pub fn cw(self) -> Self {
        match self {
            Dir::North => Dir::East,
            Dir::East => Dir::South,
            Dir::South => Dir::West,
            Dir::West => Dir::North,
        }
    }

    /// Rotación 90° en sentido antihorario.
    pub fn ccw(self) -> Self {
        match self {
            Dir::North => Dir::West,
            Dir::West => Dir::South,
            Dir::South => Dir::East,
            Dir::East => Dir::North,
        }
    }

    /// Dirección opuesta (180°).
    pub fn opposite(self) -> Self {
        match self {
            Dir::North => Dir::South,
            Dir::East => Dir::West,
            Dir::South => Dir::North,
            Dir::West => Dir::East,
        }
    }

    /// Giros de 90° en sentido horario respecto al Este (`East = 0`, `South = 1`, `West = 2`, `North = 3`).
    /// Todos los sprites direccionales miran al Este en su pose canónica (`0`).
    pub fn quarter_turns_from_east(self) -> u8 {
        match self {
            Dir::East => 0,
            Dir::South => 1,
            Dir::West => 2,
            Dir::North => 3,
        }
    }
}
