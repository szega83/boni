//! Deterministic colour noise and white speckles.

use image::RgbaImage;

use super::make_rand;

// ------------------------------------------------------------------ effects 34, 35: Noise and White Noise

/// Effects > Noise (filter no. 34, FUN_18002acc0): to one random colour value of every pixel (red, green or blue,
/// each as likely) `amount` (-255 - 255) is added, clamped. The original uses the clock's random numbers; ours a
/// fixed series (ESTIMATED).
pub fn noise(img: &RgbaImage, amount: i32) -> RgbaImage {
    let mut out = img.clone();
    let a = amount.clamp(-255, 255);
    let mut rnd = make_rand(0xA24B_AED4_963E_E407);
    for p in out.pixels_mut() {
        let c = (rnd() % 3) as usize;
        p[c] = (p[c] as i32 + a).clamp(0, 255) as u8;
    }
    out
}

/// Effects > White Noise (Snow) (filter no. 35, FUN_18002d7f0): a pixel is painted white when a random number modulo
/// `amount` (1 - 100) is below 2, i.e. about 2 pixels in `amount`. Random numbers fixed as above (ESTIMATED).
pub fn white_noise(img: &RgbaImage, amount: i32) -> RgbaImage {
    let mut out = img.clone();
    let m = amount.clamp(1, 255);
    let mut rnd = make_rand(0x1F83_D9AB_FB41_BD6B);
    for p in out.pixels_mut() {
        if rnd() % m < 2 {
            p[0] = 255;
            p[1] = 255;
            p[2] = 255;
        }
    }
    out
}
