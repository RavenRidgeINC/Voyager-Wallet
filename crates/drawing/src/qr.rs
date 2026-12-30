//! A small QR code maker for addresses: plain bytes, lowest error level, sizes 1 to 5.
//! It always uses mask 0. Readers accept every mask, so there is no need to score them.

/// A square QR code. `dark` holds `size` rows of `size` modules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Qr {
    pub size: usize,
    pub dark: Vec<bool>,
}

/// Data and check bytes for sizes 1 to 5. Each of them is a single block.
const CAPACITY: [(usize, usize); 5] = [(19, 7), (34, 10), (55, 15), (80, 20), (108, 26)];
/// Error level L and mask 0 with their own check bits, first bit first.
const FORMAT: u16 = 0b111_0111_1100_0100;
const FORMAT_PLACES: [(usize, usize); 15] = [
    (8, 0),
    (8, 1),
    (8, 2),
    (8, 3),
    (8, 4),
    (8, 5),
    (8, 7),
    (8, 8),
    (7, 8),
    (5, 8),
    (4, 8),
    (3, 8),
    (2, 8),
    (1, 8),
    (0, 8),
];

/// Up to 106 bytes, enough for every address Voyager accepts.
pub fn qr(text: &str) -> Option<Qr> {
    let version = CAPACITY
        .iter()
        .position(|&(data, _)| text.len() + 2 <= data)?;
    let (data, check) = CAPACITY[version];
    let mut bytes = encode(text.as_bytes(), data);
    bytes.extend(check_bytes(&bytes, check));

    let mut grid = Grid::new(version + 1);
    grid.fixed_patterns(version > 0);
    let bits = bytes
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1 == 1));
    grid.place(bits);
    Some(Qr {
        size: grid.size,
        dark: grid
            .modules
            .into_iter()
            .map(|module| module == Some(true))
            .collect(),
    })
}

/// Byte mode, the length, the text and padding up to the capacity.
fn encode(text: &[u8], capacity: usize) -> Vec<u8> {
    // The four mode bits shift everything after them by half a byte.
    let mut bytes = Vec::with_capacity(capacity + CAPACITY[4].1);
    let mut previous = 4;
    for &byte in [text.len() as u8].iter().chain(text).chain(&[0]) {
        bytes.push(previous << 4 | byte >> 4);
        previous = byte & 0xf;
    }
    let padding = [0xec, 0x11].into_iter().cycle();
    bytes.extend(padding.take(capacity - bytes.len()));
    bytes
}

/// Multiplication in the field that QR codes use for their Reed-Solomon check bytes.
fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0;
    while b > 0 {
        if b & 1 == 1 {
            product ^= a;
        }
        a = a << 1 ^ if a > 127 { 0x1d } else { 0 };
        b >>= 1;
    }
    product
}

fn check_bytes(data: &[u8], count: usize) -> Vec<u8> {
    // Coefficients after the leading 1, highest first.
    let mut generator = vec![0; count];
    generator[count - 1] = 1;
    let mut root = 1;
    for _ in 0..count {
        for index in 0..count {
            let next = generator.get(index + 1).copied().unwrap_or(0);
            generator[index] = multiply(generator[index], root) ^ next;
        }
        root = multiply(root, 2);
    }
    let mut rest = vec![0; count];
    for &byte in data {
        let factor = byte ^ rest[0];
        rest.rotate_left(1);
        rest[count - 1] = 0;
        for (value, &coefficient) in rest.iter_mut().zip(&generator) {
            *value ^= multiply(coefficient, factor);
        }
    }
    rest
}

struct Grid {
    size: usize,
    modules: Vec<Option<bool>>,
}

impl Grid {
    fn new(version: usize) -> Self {
        let size = 17 + 4 * version;
        Self {
            size,
            modules: vec![None; size * size],
        }
    }

    fn set(&mut self, row: usize, column: usize, dark: bool) {
        self.modules[row * self.size + column] = Some(dark);
    }

    fn fixed_patterns(&mut self, aligned: bool) {
        let size = self.size;
        // Corner squares with their light border. Rows and columns are counted from outside the grid.
        for (top, left) in [(0, 0), (0, size - 7), (size - 7, 0)] {
            for row in 0..9_usize {
                for column in 0..9_usize {
                    let distance = row.abs_diff(4).max(column.abs_diff(4));
                    let (row, column) =
                        ((top + row).wrapping_sub(1), (left + column).wrapping_sub(1));
                    if row < size && column < size {
                        self.set(row, column, distance != 2 && distance != 4);
                    }
                }
            }
        }
        if aligned {
            for row in 0..5_usize {
                for column in 0..5_usize {
                    let distance = row.abs_diff(2).max(column.abs_diff(2));
                    self.set(size - 9 + row, size - 9 + column, distance != 1);
                }
            }
        }
        for index in 8..size - 8 {
            self.set(6, index, index % 2 == 0);
            self.set(index, 6, index % 2 == 0);
        }
        for (index, (row, column)) in FORMAT_PLACES.into_iter().enumerate() {
            let dark = FORMAT >> (14 - index) & 1 == 1;
            self.set(row, column, dark);
            if index < 7 {
                self.set(size - 1 - index, 8, dark);
            } else {
                self.set(8, size - 15 + index, dark);
            }
        }
        self.set(size - 8, 8, true);
    }

    /// Fills what is left in columns of two, up and down from the right, and applies mask 0.
    fn place(&mut self, mut bits: impl Iterator<Item = bool>) {
        let mut up = true;
        // Column 6 holds the timing pattern and is skipped.
        for right in (7..self.size).rev().step_by(2).chain([5, 3, 1]) {
            for step in 0..self.size {
                let row = if up { self.size - 1 - step } else { step };
                for column in [right, right - 1] {
                    if self.modules[row * self.size + column].is_none() {
                        let dark = bits.next().unwrap_or(false) ^ ((row + column) % 2 == 0);
                        self.set(row, column, dark);
                    }
                }
            }
            up = !up;
        }
    }
}

#[cfg(test)]
mod tests;
