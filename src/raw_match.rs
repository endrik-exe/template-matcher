use image::{ImageBuffer, Luma};
use rustautogui::imgtools;

use crate::{MatchMode, MatchResult, RawImageMatchOptions};

pub fn match_image_buffers(
  source_image: &[u8],
  template_image: &[u8],
  precision: f32,
  options: RawImageMatchOptions,
) -> std::result::Result<Vec<MatchResult>, String> {
  let source_image = image::load_from_memory(source_image)
    .map_err(|error| error.to_string())?
    .to_luma8();
  let template_image = image::load_from_memory(template_image)
    .map_err(|error| error.to_string())?
    .to_luma8();

  match_images(source_image, template_image, precision, options)
}

pub fn match_image_files(
  source_path: &str,
  template_path: &str,
  precision: f32,
  options: RawImageMatchOptions,
) -> std::result::Result<Vec<MatchResult>, String> {
  let source_image = imgtools::load_image_bw(source_path).map_err(|error| error.to_string())?;
  let template_image = imgtools::load_image_bw(template_path).map_err(|error| error.to_string())?;

  match_images(source_image, template_image, precision, options)
}

fn match_images(
  source_image: ImageBuffer<Luma<u8>, Vec<u8>>,
  template_image: ImageBuffer<Luma<u8>, Vec<u8>>,
  precision: f32,
  options: RawImageMatchOptions,
) -> std::result::Result<Vec<MatchResult>, String> {
  let (source_width, source_height) = source_image.dimensions();
  let (template_width, template_height) = template_image.dimensions();
  if template_width == 0 || template_height == 0 {
    return Err("template image must not be empty".to_string());
  }

  if source_width < template_width || source_height < template_height {
    return Ok(Vec::new());
  }

  let _match_mode = options.match_mode.unwrap_or(MatchMode::Segmented);
  let _threshold = options.threshold;

  let template_pixels = template_image.as_raw();
  let template_mean = mean(template_pixels);
  let template_variance = variance(template_pixels, template_mean);
  if template_variance == 0.0 {
    return Err("template image must contain at least two different pixel values".to_string());
  }

  let mut matches = Vec::new();
  for y in 0..=(source_height - template_height) {
    for x in 0..=(source_width - template_width) {
      let score = normalized_cross_correlation(
        &source_image,
        &template_image,
        x,
        y,
        template_mean,
        template_variance,
      );
      if score >= f64::from(precision) {
        matches.push(MatchResult { x, y, score });
      }
    }
  }

  matches.sort_by(|left, right| right.score.partial_cmp(&left.score).unwrap());
  Ok(matches)
}

fn normalized_cross_correlation(
  source_image: &ImageBuffer<Luma<u8>, Vec<u8>>,
  template_image: &ImageBuffer<Luma<u8>, Vec<u8>>,
  offset_x: u32,
  offset_y: u32,
  template_mean: f64,
  template_variance: f64,
) -> f64 {
  let (template_width, template_height) = template_image.dimensions();
  let mut window_values = Vec::with_capacity((template_width * template_height) as usize);
  for y in 0..template_height {
    for x in 0..template_width {
      window_values.push(f64::from(
        source_image.get_pixel(offset_x + x, offset_y + y)[0],
      ));
    }
  }

  let window_mean = mean_f64(&window_values);
  let window_variance = variance_f64(&window_values, window_mean);
  if window_variance == 0.0 {
    return -1.0;
  }

  let mut numerator = 0.0;
  for (index, template_pixel) in template_image.as_raw().iter().enumerate() {
    let template_value = f64::from(*template_pixel);
    let window_value = window_values[index];
    numerator += (template_value - template_mean) * (window_value - window_mean);
  }

  numerator / (template_variance.sqrt() * window_variance.sqrt())
}

fn mean(values: &[u8]) -> f64 {
  let sum: f64 = values.iter().map(|value| f64::from(*value)).sum();
  sum / values.len() as f64
}

fn variance(values: &[u8], mean: f64) -> f64 {
  values
    .iter()
    .map(|value| {
      let centered = f64::from(*value) - mean;
      centered * centered
    })
    .sum()
}

fn mean_f64(values: &[f64]) -> f64 {
  let sum: f64 = values.iter().sum();
  sum / values.len() as f64
}

fn variance_f64(values: &[f64], mean: f64) -> f64 {
  values
    .iter()
    .map(|value| {
      let centered = *value - mean;
      centered * centered
    })
    .sum()
}
