//! Chance that comes out the same on every machine: it depends only on the seeds.

#[inline]
fn hash(seed_a: u32, seed_b: u32) -> u64 {
    let mut h = (seed_a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (seed_b as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Symmetric pseudo-random float in `[-1.0, 1.0]`.
#[inline]
pub(super) fn det_signed(seed_a: u32, seed_b: u32) -> f32 {
    ((hash(seed_a, seed_b) & 0xFFFF) as f32) / 32767.5 - 1.0
}

/// Pseudo-random float in `[0.0, 1.0]`.
#[inline]
pub(crate) fn det_unit(seed_a: u32, seed_b: u32) -> f32 {
    (hash(seed_a, seed_b) & 0xFFFF) as f32 / 65535.0
}

/// Whether something with this `chance`, from 0 to 1, happens.
#[inline]
pub(super) fn det_chance(chance: f32, seed_a: u32, seed_b: u32) -> bool {
    ((hash(seed_a, seed_b) & 0xFFFF) as f32) < chance * 65536.0
}

/// A pseudo-random index below `len`, which must not be 0.
#[inline]
pub(super) fn det_index(len: usize, seed_a: u32, seed_b: u32) -> usize {
    ((hash(seed_a, seed_b) >> 32) % len as u64) as usize
}
