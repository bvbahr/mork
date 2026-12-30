//! A first-in first-out queue of fixed capacity, for use under a lock. It lives inside the process
//! block, so queueing allocates nothing.

pub struct Fifo<T: Copy, const N: usize> {
    items: [T; N],
    head: usize,
    len: usize,
}

impl<T: Copy, const N: usize> Fifo<T, N> {
    /// An empty queue; `filler` is what the unused places hold.
    pub const fn new(filler: T) -> Self {
        Self { items: [filler; N], head: 0, len: 0 }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    /// False when full.
    pub fn push(&mut self, item: T) -> bool {
        if self.len == N {
            return false;
        }
        self.items[(self.head + self.len) % N] = item;
        self.len += 1;
        true
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let item = self.items[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_order_across_the_wrap_and_reports_full() {
        let mut fifo = Fifo::<u32, 3>::new(0);
        assert!(fifo.push(1) && fifo.push(2) && fifo.push(3));
        assert!(!fifo.push(4));
        assert_eq!((fifo.pop(), fifo.pop()), (Some(1), Some(2)));
        assert!(fifo.push(4) && fifo.push(5));
        assert_eq!([fifo.pop(), fifo.pop(), fifo.pop(), fifo.pop()], [Some(3), Some(4), Some(5), None]);
    }
}
