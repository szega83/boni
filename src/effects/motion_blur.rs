//! Radial and zoom blur, sampled around the image center.

use image::{Rgba, RgbaImage};

// ------------------------------------------------------------------ effects 27, 28: Radial Blur and Zoom Blur

/// Effects > Radial Blur (filter no. 27, FUN_18002c640): every pixel becomes the mean (sum / (2n + 1)) of the 2n + 1
/// points obtained by turning it about the centre of the picture by -n .. +n degrees (n = amount 1 - 30; 0 = off).
pub fn radial_blur(img: &RgbaImage, amount: i32) -> RgbaImage {
    let n = amount.clamp(0, 30);
    if n == 0 {
        return img.clone();
    }
    let step = f64::from_bits(0x3F91_DF46_7707_C94D); // pi / 180
    let mut out = img.clone();
    let sampler = BottomUpSampler::new(img);
    let center = (sampler.width as f64 * 0.5, sampler.height as f64 * 0.5);
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let (radius, angle) = sampler.polar(x as i32, y as i32);
        let samples = (-n..=n).map(|i| {
            let a = i as f64 * step + angle;
            sampler.sample(center.0 - a.cos() * radius, center.1 - a.sin() * radius)
        });
        *pixel = average(samples, i64::from(2 * n + 1));
    }
    out
}

/// Effects > Zoom Blur (filter no. 28, FUN_18002f950): along the line from every pixel to the centre of the picture,
/// the values of the points 0, 1, 2 ... pixels nearer to the centre are averaged; how many points depends on the
/// distance: amount * 10 * distance / diagonal (amount 0 - 100; 0 = off). The sum is divided by
/// (int)(count + 1), as in the original.
pub fn zoom_blur(img: &RgbaImage, amount: i32) -> RgbaImage {
    let a = amount.clamp(0, 100) * 10;
    if a == 0 {
        return img.clone();
    }
    let mut out = img.clone();
    let sampler = BottomUpSampler::new(img);
    let center = (f64::from(sampler.width / 2), f64::from(sampler.height / 2));
    let (w, h) = (f64::from(sampler.width), f64::from(sampler.height));
    let inverse_diagonal = 1.0 / (w * w + h * h).sqrt();
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let (radius, angle) = sampler.polar(x as i32, y as i32);
        let count = a as f64 * radius * inverse_diagonal;
        if count <= 0.0 {
            continue;
        }
        let (cos, sin) = (angle.cos(), angle.sin());
        let samples = (0..count.ceil() as i32).map(|i| {
            let distance = radius - f64::from(i);
            sampler.sample(center.0 - distance * cos, center.1 - sin * distance)
        });
        *pixel = average(samples, (count + 1.0) as i64);
    }
    out
}

struct BottomUpSampler<'a> {
    image: &'a RgbaImage,
    width: i32,
    height: i32,
}

impl<'a> BottomUpSampler<'a> {
    fn new(image: &'a RgbaImage) -> Self {
        Self {
            image,
            width: image.width() as i32,
            height: image.height() as i32,
        }
    }

    fn polar(&self, x: i32, y: i32) -> (f64, f64) {
        let dx = f64::from(self.width / 2 - x);
        let dy = f64::from(self.height / 2 - (self.height - 1 - y));
        ((dx * dx + dy * dy).sqrt(), dy.atan2(dx))
    }

    fn sample(&self, x: f64, bottom_y: f64) -> &'a Rgba<u8> {
        let x = (x as i32).clamp(0, self.width - 1);
        let y = self.height - 1 - (bottom_y as i32).clamp(0, self.height - 1);
        self.image.get_pixel(x as u32, y as u32)
    }
}

fn average<'a>(samples: impl Iterator<Item = &'a Rgba<u8>>, divisor: i64) -> Rgba<u8> {
    let mut rgba = [0i64; 4];
    for pixel in samples {
        for (total, sample) in rgba.iter_mut().zip(pixel.0) {
            *total += i64::from(sample);
        }
    }
    Rgba(rgba.map(|total| (total / divisor) as u8))
}
