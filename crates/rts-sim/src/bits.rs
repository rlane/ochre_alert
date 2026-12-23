//! Helpers for bitmaps made of `u64` words.

/// Bits `first..=last` as `(word index, mask)` pairs.
#[inline]
pub(crate) fn word_masks(first: usize, last: usize) -> impl Iterator<Item = (usize, u64)> {
    (first / 64..=last / 64).map(move |w| {
        let mut mask = u64::MAX;
        if w == first / 64 {
            mask &= u64::MAX << (first % 64);
        }
        if w == last / 64 {
            mask &= u64::MAX >> (63 - last % 64);
        }
        (w, mask)
    })
}

/// Indices of the bits set in `word`, lowest first.
#[inline]
pub(crate) fn set_bits(mut word: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if word == 0 {
            return None;
        }
        let bit = word.trailing_zeros() as usize;
        word &= word - 1;
        Some(bit)
    })
}
