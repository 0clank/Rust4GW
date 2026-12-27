//! Sines, powers and so on, always with the same result.
//!
//! Those of the standard library come from the operating system, and differ in the last digit between Windows, Linux and the browser. That
//! is enough for a simulated fight to end in another way. So whatever a run depends on takes these, and clippy says where one was forgotten:
//! see `clippy.toml`.

pub fn sin(angle: f32) -> f32 {
    libm::sinf(angle)
}

pub fn cos(angle: f32) -> f32 {
    libm::cosf(angle)
}

/// Sine and cosine.
pub fn sin_cos(angle: f32) -> (f32, f32) {
    (sin(angle), cos(angle))
}

/// The angle of the way to a point.
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

/// The distance to a point.
pub fn hypot(x: f32, y: f32) -> f32 {
    libm::hypotf(x, y)
}

pub fn hypot_f64(x: f64, y: f64) -> f64 {
    libm::hypot(x, y)
}

pub fn exp(number: f32) -> f32 {
    libm::expf(number)
}

pub fn ln(number: f32) -> f32 {
    libm::logf(number)
}

pub fn ln_f64(number: f64) -> f64 {
    libm::log(number)
}

pub fn powf(number: f32, exponent: f32) -> f32 {
    libm::powf(number, exponent)
}

pub fn powf_f64(number: f64, exponent: f64) -> f64 {
    libm::pow(number, exponent)
}
