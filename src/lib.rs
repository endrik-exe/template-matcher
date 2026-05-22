#![deny(clippy::all)]

mod raw_match;

use std::{
  collections::HashMap,
  sync::{Mutex, MutexGuard},
};

use napi::{bindgen_prelude::Buffer, Error, Result, Status};
use napi_derive::napi;
use rustautogui::{MatchMode as GuiMatchMode, RustAutoGui};
use tokio::task;

#[napi]
#[derive(Clone, Copy, Debug)]
pub enum MatchMode {
  Segmented,
  Fft,
}

#[napi(object)]
#[derive(Clone, Copy, Debug)]
pub struct Region {
  pub x: u32,
  pub y: u32,
  pub width: u32,
  pub height: u32,
}

#[napi(object)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PrepareTemplateOptions {
  pub region: Option<Region>,
  pub match_mode: Option<MatchMode>,
  pub threshold: Option<f64>,
}

#[napi(object)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StoreTemplateOptions {
  pub region: Option<Region>,
  pub match_mode: Option<MatchMode>,
}

#[napi(object)]
#[derive(Clone, Copy, Debug)]
pub struct MatchResult {
  pub x: u32,
  pub y: u32,
  pub score: f64,
}

#[napi(object)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawImageMatchOptions {
  pub match_mode: Option<MatchMode>,
  pub threshold: Option<f64>,
}

#[derive(Clone, Debug)]
enum TemplateSource {
  File(String),
  Encoded(Vec<u8>),
}

#[derive(Clone, Debug)]
struct PreparedTemplateSpec {
  source: TemplateSource,
  options: PrepareTemplateOptions,
}

#[derive(Clone, Debug)]
struct StoredTemplateSpec {
  path: String,
  options: StoreTemplateOptions,
}

#[derive(Clone, Debug)]
struct TemplateMatcherState {
  debug: bool,
  prepared_template: Option<PreparedTemplateSpec>,
  stored_templates: HashMap<String, StoredTemplateSpec>,
}

#[napi]
pub struct TemplateMatcher {
  inner: Mutex<TemplateMatcherState>,
}

#[napi]
impl TemplateMatcher {
  #[napi(constructor)]
  pub fn new(debug: Option<bool>) -> Result<Self> {
    Ok(Self {
      inner: Mutex::new(TemplateMatcherState {
        debug: debug.unwrap_or(false),
        prepared_template: None,
        stored_templates: HashMap::new(),
      }),
    })
  }

  #[napi]
  pub fn prepare_template_from_file(
    &self,
    path: String,
    options: Option<PrepareTemplateOptions>,
  ) -> Result<()> {
    let options = options.unwrap_or_default();
    validate_threshold(options.threshold)?;
    self.lock_state()?.prepared_template = Some(PreparedTemplateSpec {
      source: TemplateSource::File(path),
      options,
    });
    Ok(())
  }

  #[napi]
  pub fn prepare_template_from_buffer(
    &self,
    encoded_template: Buffer,
    options: Option<PrepareTemplateOptions>,
  ) -> Result<()> {
    let options = options.unwrap_or_default();
    validate_threshold(options.threshold)?;
    self.lock_state()?.prepared_template = Some(PreparedTemplateSpec {
      source: TemplateSource::Encoded(encoded_template.to_vec()),
      options,
    });
    Ok(())
  }

  #[napi]
  pub fn store_template_from_file(
    &self,
    alias: String,
    path: String,
    options: Option<StoreTemplateOptions>,
  ) -> Result<()> {
    let options = options.unwrap_or_default();
    self
      .lock_state()?
      .stored_templates
      .insert(alias, StoredTemplateSpec { path, options });
    Ok(())
  }

  #[napi]
  pub async fn find_on_screen(&self, precision: f64) -> Result<Option<Vec<MatchResult>>> {
    validate_precision(precision)?;
    let state = self.snapshot()?;

    run_blocking(move || find_on_screen_with_state(state, precision as f32)).await
  }

  #[napi]
  pub async fn find_stored_on_screen(
    &self,
    alias: String,
    precision: f64,
  ) -> Result<Option<Vec<MatchResult>>> {
    validate_precision(precision)?;
    let state = self.snapshot()?;

    run_blocking(move || find_stored_on_screen_with_state(state, alias, precision as f32)).await
  }
}

#[napi]
pub async fn match_image_buffers(
  source_image: Buffer,
  template_image: Buffer,
  precision: f64,
  options: Option<RawImageMatchOptions>,
) -> Result<Vec<MatchResult>> {
  validate_precision(precision)?;
  let options = options.unwrap_or_default();
  validate_threshold(options.threshold)?;

  let source_image = source_image.to_vec();
  let template_image = template_image.to_vec();

  run_blocking(move || {
    raw_match::match_image_buffers(&source_image, &template_image, precision as f32, options)
      .map_err(map_autogui_error)
  })
  .await
}

#[napi]
pub async fn match_image_files(
  source_path: String,
  template_path: String,
  precision: f64,
  options: Option<RawImageMatchOptions>,
) -> Result<Vec<MatchResult>> {
  validate_precision(precision)?;
  let options = options.unwrap_or_default();
  validate_threshold(options.threshold)?;

  run_blocking(move || {
    raw_match::match_image_files(
      source_path.as_str(),
      template_path.as_str(),
      precision as f32,
      options,
    )
    .map_err(map_autogui_error)
  })
  .await
}

fn map_autogui_error(error: impl ToString) -> Error {
  Error::new(Status::GenericFailure, error.to_string())
}

fn region_to_tuple(region: Option<Region>) -> Option<(u32, u32, u32, u32)> {
  region.map(|region| (region.x, region.y, region.width, region.height))
}

fn to_gui_match_mode(match_mode: Option<MatchMode>) -> GuiMatchMode {
  match match_mode.unwrap_or(MatchMode::Segmented) {
    MatchMode::Segmented => GuiMatchMode::Segmented,
    MatchMode::Fft => GuiMatchMode::FFT,
  }
}

fn convert_matches(matches: Vec<(u32, u32, f32)>) -> Vec<MatchResult> {
  matches
    .into_iter()
    .map(|(x, y, score)| MatchResult {
      x,
      y,
      score: f64::from(score),
    })
    .collect()
}

fn validate_precision(precision: f64) -> Result<()> {
  validate_unit_interval(precision, "precision")
}

fn validate_threshold(threshold: Option<f64>) -> Result<()> {
  if let Some(threshold) = threshold {
    validate_unit_interval(threshold, "threshold")?;
  }

  Ok(())
}

fn validate_unit_interval(value: f64, label: &str) -> Result<()> {
  if (0.0..=1.0).contains(&value) {
    Ok(())
  } else {
    Err(Error::new(
      Status::InvalidArg,
      format!("{label} must be between 0.0 and 1.0"),
    ))
  }
}

impl TemplateMatcher {
  fn lock_state(&self) -> Result<MutexGuard<'_, TemplateMatcherState>> {
    self
      .inner
      .lock()
      .map_err(|_| Error::new(Status::GenericFailure, "template matcher state is poisoned"))
  }

  fn snapshot(&self) -> Result<TemplateMatcherState> {
    Ok(self.lock_state()?.clone())
  }
}

async fn run_blocking<T, F>(work: F) -> Result<T>
where
  T: Send + 'static,
  F: FnOnce() -> Result<T> + Send + 'static,
{
  task::spawn_blocking(work).await.map_err(|error| {
    Error::new(
      Status::GenericFailure,
      format!("background task failed: {error}"),
    )
  })?
}

fn find_on_screen_with_state(
  state: TemplateMatcherState,
  precision: f32,
) -> Result<Option<Vec<MatchResult>>> {
  let prepared_template = state
    .prepared_template
    .ok_or_else(|| Error::new(Status::InvalidArg, "no prepared template available"))?;
  let mut matcher = create_matcher(state.debug)?;
  apply_prepared_template(&mut matcher, &prepared_template)?;

  matcher
    .find_image_on_screen(precision)
    .map(|matches| matches.map(convert_matches))
    .map_err(map_autogui_error)
}

fn find_stored_on_screen_with_state(
  state: TemplateMatcherState,
  alias: String,
  precision: f32,
) -> Result<Option<Vec<MatchResult>>> {
  let stored_template = state
    .stored_templates
    .get(alias.as_str())
    .cloned()
    .ok_or_else(|| {
      Error::new(
        Status::InvalidArg,
        format!("unknown stored template alias: {alias}"),
      )
    })?;
  let mut matcher = create_matcher(state.debug)?;
  apply_stored_template(&mut matcher, alias.as_str(), &stored_template)?;

  matcher
    .find_stored_image_on_screen(precision, alias.as_str())
    .map(|matches| matches.map(convert_matches))
    .map_err(map_autogui_error)
}

fn create_matcher(debug: bool) -> Result<RustAutoGui> {
  RustAutoGui::new(debug).map_err(map_autogui_error)
}

fn apply_prepared_template(matcher: &mut RustAutoGui, spec: &PreparedTemplateSpec) -> Result<()> {
  let region = region_to_tuple(spec.options.region);
  let match_mode = to_gui_match_mode(spec.options.match_mode);

  match (&spec.source, spec.options.threshold) {
    (TemplateSource::File(path), Some(threshold)) => matcher
      .prepare_template_from_file_custom(path.as_str(), region, match_mode, threshold as f32)
      .map_err(map_autogui_error),
    (TemplateSource::File(path), None) => matcher
      .prepare_template_from_file(path.as_str(), region, match_mode)
      .map_err(map_autogui_error),
    (TemplateSource::Encoded(bytes), Some(threshold)) => matcher
      .prepare_template_from_raw_encoded_custom(
        bytes.as_slice(),
        region,
        match_mode,
        threshold as f32,
      )
      .map_err(map_autogui_error),
    (TemplateSource::Encoded(bytes), None) => matcher
      .prepare_template_from_raw_encoded(bytes.as_slice(), region, match_mode)
      .map_err(map_autogui_error),
  }
}

fn apply_stored_template(
  matcher: &mut RustAutoGui,
  alias: &str,
  spec: &StoredTemplateSpec,
) -> Result<()> {
  matcher
    .store_template_from_file(
      spec.path.as_str(),
      region_to_tuple(spec.options.region),
      to_gui_match_mode(spec.options.match_mode),
      alias,
    )
    .map_err(map_autogui_error)
}
