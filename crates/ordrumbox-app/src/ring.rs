//! A single-producer, single-consumer queue of 64-bit words, which the MIDI
//! input and output fill with their messages: one thread writes, another
//! reads, without a lock or an allocation (the audio callback is one side).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// `N` words; past them the newest are lost, and counted.
#[derive(Debug)]
pub struct Ring<const N: usize> {
    slots: [AtomicU64; N],
    /// Next slot to read (the consumer's).
    head: AtomicUsize,
    /// Next slot to write (the producer's).
    tail: AtomicUsize,
    /// Words lost to a full ring since [`Self::take_lost`].
    lost: AtomicUsize,
}

impl<const N: usize> Default for Ring<N> {
    fn default() -> Self {
        Self {
            slots: [const { AtomicU64::new(0) }; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            lost: AtomicUsize::new(0),
        }
    }
}

impl<const N: usize> Ring<N> {
    /// Queue `word`; false when the ring is full and it is lost (counted).
    pub fn push(&self, word: u64) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= N {
            self.lost.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.slots[tail % N].store(word, Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// The oldest word queued.
    pub fn pop(&self) -> Option<u64> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let word = self.slots[head % N].load(Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(word)
    }

    /// Forget the words queued (by the consumer).
    pub fn clear(&self) {
        while self.pop().is_some() {}
    }

    /// The words lost to a full ring since the last call.
    pub fn take_lost(&self) -> usize {
        self.lost.swap(0, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_gives_words_back_in_order_and_refuses_past_its_size() {
        let ring = Ring::<4>::default();
        assert_eq!(ring.pop(), None);
        for word in 0..4 {
            assert!(ring.push(word));
        }
        assert!(!ring.push(9), "full");
        assert_eq!((ring.take_lost(), ring.take_lost()), (1, 0), "counted once");
        assert_eq!(ring.pop(), Some(0));
        assert!(ring.push(u64::MAX), "room again");
        assert_eq!(std::iter::from_fn(|| ring.pop()).collect::<Vec<_>>(), [1, 2, 3, u64::MAX]);
        assert!(ring.push(5));
        ring.clear();
        assert_eq!(ring.pop(), None);
    }
}
