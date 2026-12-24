//! An append-only sequence in chunks. Growth does not copy the elements.

const BITS: usize = 12;
const SIZE: usize = 1 << BITS;

pub(super) struct Store<T> {
    chunks: Vec<Vec<T>>,
    len: usize,
}

impl<T> Store<T> {
    pub(super) fn new() -> Self {
        Self {
            chunks: Vec::new(),
            len: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn push(&mut self, value: T) {
        let chunk = self.len >> BITS;
        self.len += 1;
        if let Some(chunk) = self.chunks.get_mut(chunk) {
            chunk.push(value);
            return;
        }
        // The first chunk grows, because most inputs are small.
        let mut values = Vec::with_capacity(if chunk == 0 { 64 } else { SIZE });
        values.push(value);
        self.chunks.push(values);
    }
}

impl<T> std::ops::Index<usize> for Store<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.chunks[index >> BITS][index & (SIZE - 1)]
    }
}

impl<T> std::ops::IndexMut<usize> for Store<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.chunks[index >> BITS][index & (SIZE - 1)]
    }
}
