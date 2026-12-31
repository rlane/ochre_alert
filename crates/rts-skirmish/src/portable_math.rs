//! Replaces the C library's mathematical functions in every program that links this crate.
//!
//! C libraries round some results differently, and one different bit soon makes a different match.
//! Rust's WASM target uses the functions of the `libm` crate, so natively built programs must use
//! them too in order to repeat what happened in a browser.

macro_rules! replace_unary {
    ($($name:ident: $float:ty),* $(,)?) => {$(
        #[no_mangle]
        extern "C" fn $name(x: $float) -> $float {
            libm::$name(x)
        }
    )*};
}

macro_rules! replace_binary {
    ($($name:ident: $float:ty),* $(,)?) => {$(
        #[no_mangle]
        extern "C" fn $name(x: $float, y: $float) -> $float {
            libm::$name(x, y)
        }
    )*};
}

replace_unary! {
    sinf: f32, cosf: f32, tanf: f32, asinf: f32, acosf: f32, atanf: f32, expf: f32, logf: f32,
    sin: f64, cos: f64, tan: f64, asin: f64, acos: f64, atan: f64, exp: f64, log: f64,
}
replace_binary! {
    atan2f: f32, hypotf: f32, powf: f32,
    atan2: f64, hypot: f64, pow: f64,
}

// The compiler merges a sine and a cosine of the same number into one call of these.

#[cfg(not(target_vendor = "apple"))]
#[no_mangle]
unsafe extern "C" fn sincosf(x: f32, sin: *mut f32, cos: *mut f32) {
    // SAFETY: the C interface demands valid pointers.
    unsafe {
        *sin = libm::sinf(x);
        *cos = libm::cosf(x);
    }
}

#[cfg(not(target_vendor = "apple"))]
#[no_mangle]
unsafe extern "C" fn sincos(x: f64, sin: *mut f64, cos: *mut f64) {
    // SAFETY: the C interface demands valid pointers.
    unsafe {
        *sin = libm::sin(x);
        *cos = libm::cos(x);
    }
}

// On Apple Darwin targets, LLVM merges sin/cos pairs into `__sincos{,f}_stret`.

#[cfg(target_vendor = "apple")]
#[repr(C)]
struct Float2 {
    sin: f32,
    cos: f32,
}

#[cfg(target_vendor = "apple")]
#[repr(C)]
struct Double2 {
    sin: f64,
    cos: f64,
}

#[cfg(target_vendor = "apple")]
#[no_mangle]
extern "C" fn __sincosf_stret(x: f32) -> Float2 {
    Float2 {
        sin: libm::sinf(x),
        cos: libm::cosf(x),
    }
}

#[cfg(target_vendor = "apple")]
#[no_mangle]
extern "C" fn __sincos_stret(x: f64) -> Double2 {
    Double2 {
        sin: libm::sin(x),
        cos: libm::cos(x),
    }
}

// On Windows MSVC, `hypot` lowers to `_hypot` / `_hypotf`.

#[cfg(target_env = "msvc")]
#[no_mangle]
extern "C" fn _hypotf(x: f32, y: f32) -> f32 {
    libm::hypotf(x, y)
}

#[cfg(target_env = "msvc")]
#[no_mangle]
extern "C" fn _hypot(x: f64, y: f64) -> f64 {
    libm::hypot(x, y)
}

/// Asserts that Rust's float math calls resolve to this module's `libm` overrides.
///
/// Calling this also ensures single-pass linkers pull in this object file before downstream
/// crates and the system math library.
#[inline(never)]
pub fn assert_active() {
    check_replacements(1..10_000);
}

fn check_replacements(range: std::ops::Range<u32>) {
    use std::hint::black_box;

    for i in range {
        let x = black_box(i as f32 * 0.0137);
        let y = black_box(1.0 + (i % 977) as f32 * 0.31);
        let u = black_box((i % 199) as f32 / 100.0 - 0.99);
        assert_eq!(
            black_box(x).sin().to_bits(),
            libm::sinf(x).to_bits(),
            "sin {x}"
        );
        assert_eq!(
            black_box(x).cos().to_bits(),
            libm::cosf(x).to_bits(),
            "cos {x}"
        );
        let (s, c) = x.sin_cos();
        assert_eq!(s.to_bits(), libm::sinf(x).to_bits(), "sin_cos.0 {x}");
        assert_eq!(c.to_bits(), libm::cosf(x).to_bits(), "sin_cos.1 {x}");
        assert_eq!(x.tan().to_bits(), libm::tanf(x).to_bits(), "tan {x}");
        assert_eq!(u.asin().to_bits(), libm::asinf(u).to_bits(), "asin {u}");
        assert_eq!(u.acos().to_bits(), libm::acosf(u).to_bits(), "acos {u}");
        assert_eq!(x.atan().to_bits(), libm::atanf(x).to_bits(), "atan {x}");
        assert_eq!(
            x.atan2(y).to_bits(),
            libm::atan2f(x, y).to_bits(),
            "atan2 {x} {y}"
        );
        assert_eq!(
            x.hypot(y).to_bits(),
            libm::hypotf(x, y).to_bits(),
            "hypot {x} {y}"
        );
        assert_eq!(x.ln().to_bits(), libm::logf(x).to_bits(), "ln {x}");
        let (base, power) = (x / 100.0, y / 50.0);
        assert_eq!(
            base.powf(power).to_bits(),
            libm::powf(base, power).to_bits(),
            "powf {base} {power}"
        );
        assert_eq!(
            (-power).exp().to_bits(),
            libm::expf(-power).to_bits(),
            "exp {power}"
        );
        let xd = black_box(f64::from(i) * 0.0137);
        let yd = black_box(1.0 + f64::from(i % 977) * 0.31);
        let (sd, cd) = xd.sin_cos();
        assert_eq!(sd.to_bits(), libm::sin(xd).to_bits(), "f64 sin_cos.0 {xd}");
        assert_eq!(cd.to_bits(), libm::cos(xd).to_bits(), "f64 sin_cos.1 {xd}");
        assert_eq!(
            xd.atan2(yd).to_bits(),
            libm::atan2(xd, yd).to_bits(),
            "f64 atan2 {xd} {yd}"
        );
        assert_eq!(
            xd.hypot(yd).to_bits(),
            libm::hypot(xd, yd).to_bits(),
            "f64 hypot {xd} {yd}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::check_replacements;

    /// Fails with glibc's functions, which round many of these differently.
    #[test]
    fn floats_use_the_replacements() {
        check_replacements(1..200_000);
    }
}
