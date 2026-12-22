//! Quantization and dequantization helpers for compact network snapshots.

/// Fixed-point sub-tile precision (1/64 tile = 6 fractional bits; supports up to 1024x1024 maps).
pub const COORD_SCALE: f32 = 64.0;

/// Fixed-point unit velocity scale (1/8 tile/sec; range `[-15.875, 15.875]`).
pub const UNIT_VEL_SCALE: f32 = 8.0;

/// Fixed-point ballistic velocity scale (1/64 tile/sec; range `[-512, 511.984]`).
pub const BALLISTIC_VEL_SCALE: f32 = 64.0;

/// Quantizes a world coordinate `[0.0, 1023.984]` into `u16`.
///
/// Uses `.floor()` (truncating to 1/64 tile) rather than `.round()` so that
/// `dequantize_coord(quantize_coord(x)).floor() == x.floor()` holds identically
/// for every coordinate—preventing `.996` boundary positions from rounding across
/// a Fog-of-War tile edge.
#[inline]
pub fn quantize_coord(v: f32) -> u16 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(0.0, 1023.984) * COORD_SCALE).floor() as u16
}

/// Dequantizes a `u16` coordinate back into tile units.
#[inline]
pub fn dequantize_coord(q: u16) -> f32 {
    (q as f32) / COORD_SCALE
}

/// Quantizes a signed world elevation/height `[-512.0, 511.984]` into `i16`.
#[inline]
pub fn quantize_height(v: f32) -> i16 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(-512.0, 511.984) * COORD_SCALE).round() as i16
}

/// Dequantizes an `i16` height back into world Y units.
#[inline]
pub fn dequantize_height(q: i16) -> f32 {
    (q as f32) / COORD_SCALE
}

/// Quantizes a unit velocity component `[-15.875, 15.875]` tiles/sec into `i8`.
#[inline]
pub fn quantize_vel(v: f32) -> i8 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(-15.875, 15.875) * UNIT_VEL_SCALE).round() as i8
}

/// Dequantizes an `i8` unit velocity back into tiles/sec.
#[inline]
pub fn dequantize_vel(q: i8) -> f32 {
    (q as f32) / UNIT_VEL_SCALE
}

/// Quantizes a ballistic projectile velocity component `[-512.0, 511.984]` into `i16`.
#[inline]
pub fn quantize_ballistic_vel(v: f32) -> i16 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(-512.0, 511.984) * BALLISTIC_VEL_SCALE).round() as i16
}

/// Dequantizes an `i16` ballistic velocity component back into tiles/sec.
#[inline]
pub fn dequantize_ballistic_vel(q: i16) -> f32 {
    (q as f32) / BALLISTIC_VEL_SCALE
}

/// Quantizes a heading in radians `[-pi, pi]` (or any finite radians) into `u8` (`0..=255`).
#[inline]
pub fn quantize_angle(rad: f32) -> u8 {
    if !rad.is_finite() {
        return 0;
    }
    let norm = rad.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    ((norm * 256.0).round() as u32 & 0xFF) as u8
}

/// Dequantizes a `u8` heading back into radians `[0, 2*pi)`.
#[inline]
pub fn dequantize_angle(q: u8) -> f32 {
    (q as f32) * (std::f32::consts::TAU / 256.0)
}

/// Quantizes a normalized ratio `[0.0, 1.0]` into `u8` (`0..=255`).
#[inline]
pub fn quantize_ratio(r: f32) -> u8 {
    if !r.is_finite() {
        return 0;
    }
    (r.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Dequantizes a `u8` ratio back into `[0.0, 1.0]`.
#[inline]
pub fn dequantize_ratio(q: u8) -> f32 {
    (q as f32) / 255.0
}

/// Quantizes hit points into `u16` (`0..=65535`).
#[inline]
pub fn quantize_hp(hp: f32) -> u16 {
    if !hp.is_finite() {
        return 0;
    }
    hp.clamp(0.0, u16::MAX as f32).round() as u16
}

/// Quantizes a splash/impact radius `[0.0, 15.9375]` tiles into `u8` (`1/16` tile precision).
#[inline]
pub fn quantize_radius(r: f32) -> u8 {
    if !r.is_finite() {
        return 0;
    }
    (r.clamp(0.0, 15.9375) * 16.0).round() as u8
}

/// Dequantizes a `u8` radius back into tile units.
#[inline]
pub fn dequantize_radius(q: u8) -> f32 {
    (q as f32) / 16.0
}

/// Quantizes an artillery scatter radius `[0.0, 63.75]` tiles into `u8` (`1/4` tile precision).
/// Matches `web/src/net/netClient.ts` (`scatterRadius = r.readU8() / 4.0`).
#[inline]
pub fn quantize_scatter_radius(r: f32) -> u8 {
    if !r.is_finite() {
        return 0;
    }
    (r.clamp(0.0, 63.75) * 4.0).round() as u8
}

/// Dequantizes a `u8` artillery scatter radius back into tile units.
#[inline]
pub fn dequantize_scatter_radius(q: u8) -> f32 {
    (q as f32) / 4.0
}

/// Quantizes a smoke cloud remaining lifetime `[0.0, 6553.5]` seconds into deciseconds (`u16`).
/// Matches `web/src/net/netClient.ts` (`remainingSec = r.readU16() / 10.0`).
#[inline]
pub fn quantize_smoke_remaining(sec: f32) -> u16 {
    if !sec.is_finite() {
        return 0;
    }
    (sec.clamp(0.0, 6553.5) * 10.0).round() as u16
}

/// Dequantizes a `u16` decisecond smoke cloud remaining lifetime back into seconds.
#[inline]
pub fn dequantize_smoke_remaining(q: u16) -> f32 {
    (q as f32) / 10.0
}
