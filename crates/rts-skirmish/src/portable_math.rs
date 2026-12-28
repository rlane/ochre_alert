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

#[no_mangle]
unsafe extern "C" fn sincosf(x: f32, sin: *mut f32, cos: *mut f32) {
    // SAFETY: the C interface demands valid pointers.
    unsafe {
        *sin = libm::sinf(x);
        *cos = libm::cosf(x);
    }
}

#[no_mangle]
unsafe extern "C" fn sincos(x: f64, sin: *mut f64, cos: *mut f64) {
    // SAFETY: the C interface demands valid pointers.
    unsafe {
        *sin = libm::sin(x);
        *cos = libm::cos(x);
    }
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;

    /// Fails with glibc's functions, which round many of these differently.
    #[test]
    fn floats_use_the_replacements() {
        for i in 1..200_000 {
            let x = black_box(i as f32 * 0.0137);
            let y = black_box(1.0 + (i % 977) as f32 * 0.31);
            assert_eq!(x.sin().to_bits(), libm::sinf(x).to_bits(), "sin {x}");
            assert_eq!(x.cos().to_bits(), libm::cosf(x).to_bits(), "cos {x}");
            assert_eq!(x.sin_cos().1.to_bits(), libm::cosf(x).to_bits());
            assert_eq!(x.atan2(y).to_bits(), libm::atan2f(x, y).to_bits());
            assert_eq!(x.hypot(y).to_bits(), libm::hypotf(x, y).to_bits());
            assert_eq!(x.ln().to_bits(), libm::logf(x).to_bits(), "ln {x}");
            let (base, power) = (x / 100.0, y / 50.0);
            assert_eq!(
                base.powf(power).to_bits(),
                libm::powf(base, power).to_bits()
            );
            assert_eq!((-power).exp().to_bits(), libm::expf(-power).to_bits());
        }
    }
}
