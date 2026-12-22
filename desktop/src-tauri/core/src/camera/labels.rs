//! Labels for the photos in a save folder ("beach", "dog", "laptop"), from an
//! ONNX image model the person picks, run on the computer with tract. Read
//! only: no photo is moved, renamed or changed, and nothing goes on the
//! network. Offload never downloads a model.
//!
//! The model must take one image as `[1, 3, height, width]` floats (an
//! ImageNet classifier such as MobileNet or ResNet) and give one score per
//! class. Class names come from a `.txt` file with the model's name, one per
//! line; without one, classes are numbered.
//!
//! Needs the `photo-labels` cargo feature, because tract is large.

use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde_json::{json, Value};
use tract_onnx::prelude::*;

/// Used when the model doesn't say its input size.
pub const DEFAULT_SIDE: usize = 224;
/// Labels kept per photo.
pub const TOP: usize = 3;
/// Scores below this are dropped, so a photo with nothing clear gets none.
pub const LOWEST_SCORE: f32 = 0.15;
/// ImageNet colour normalisation, which nearly every image classifier uses.
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

type Plan = TypedRunnableModel<TypedModel>;
/// A photo's labels, best first, with scores from 0 to 1.
pub type Labels = Vec<(String, f32)>;

/// A loaded image model and its class names.
pub struct Model {
    plan: Plan,
    width: usize,
    height: usize,
    names: Vec<String>,
}

impl Model {
    /// Load the ONNX model at `path`, and the class names beside it.
    pub fn load(path: &Path) -> Result<Model, String> {
        let bad = || "Couldn't open that model. Pick an ONNX image classifier (.onnx).".to_string();
        let model = tract_onnx::onnx().model_for_path(path).map_err(|_| bad())?;
        let shape = model.input_fact(0).ok().and_then(|f| f.shape.as_concrete_finite().ok().flatten());
        let (height, width) = match shape.as_deref() {
            Some([_, 3, h, w]) => (*h, *w),
            None => (DEFAULT_SIDE, DEFAULT_SIDE),
            Some(_) => return Err("That model doesn't take a colour image as [1, 3, height, width].".into()),
        };
        let plan = model
            .with_input_fact(0, f32::fact([1, 3, height, width]).into())
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(|_| bad())?;
        let names = std::fs::read_to_string(path.with_extension("txt"))
            .map(|t| t.lines().map(|l| l.trim().to_string()).collect())
            .unwrap_or_default();
        Ok(Model { plan, width, height, names })
    }

    fn name(&self, class: usize) -> String {
        self.names.get(class).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("class {class}"))
    }

    /// The top labels for one photo, or `None` when it can't be read.
    pub fn label(&self, photo: &Path) -> Option<Labels> {
        let img = image::open(photo).ok()?.to_rgb8();
        let img = image::imageops::resize(&img, self.width as u32, self.height as u32, image::imageops::FilterType::Triangle);
        let input: Tensor = tract_ndarray::Array4::from_shape_fn((1, 3, self.height, self.width), |(_, c, y, x)| {
            (f32::from(img.get_pixel(x as u32, y as u32)[c]) / 255.0 - MEAN[c]) / STD[c]
        })
        .into();
        let out = self.plan.run(tvec!(input.into())).ok()?;
        let scores: Vec<f32> = out.first()?.to_array_view::<f32>().ok()?.iter().copied().collect();
        Some(top(&softmax(&scores)).into_iter().map(|(class, s)| (self.name(class), s)).collect())
    }
}

/// Scores that add up to one.
pub fn softmax(logits: &[f32]) -> Vec<f32> {
    let most = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exp: Vec<f32> = logits.iter().map(|l| (l - most).exp()).collect();
    let sum: f32 = exp.iter().sum();
    exp.into_iter().map(|e| e / sum).collect()
}

/// The `TOP` best classes at or above `LOWEST_SCORE`, best first.
fn top(scores: &[f32]) -> Vec<(usize, f32)> {
    let mut ranked: Vec<(usize, f32)> = scores.iter().copied().enumerate().filter(|(_, s)| *s >= LOWEST_SCORE).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked.truncate(TOP);
    ranked
}

/// Label every JPG in `folder` with the model at `model`.
pub fn label_folder(folder: &Path, model: &Path) -> Result<Value, String> {
    let model = Model::load(model)?;
    let (found, total) = super::similar::photos(folder);
    let results: Vec<(PathBuf, Option<Labels>)> =
        found.par_iter().map(|p| (p.clone(), model.label(p))).collect();
    let unreadable = results.iter().filter(|(_, l)| l.is_none()).count();
    let photos: Vec<Value> = results
        .into_iter()
        .filter_map(|(p, l)| l.map(|l| (p, l)))
        .map(|(p, l)| {
            json!({
                "photo": p.to_string_lossy(),
                "labels": l.into_iter().map(|(name, score)| json!({ "label": name, "score": score })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "photos": total, "labelled": photos.len(), "unreadable": unreadable, "results": photos }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 282-byte test model: the average of each colour channel, as the
    /// scores for "red", "green" and "blue".
    fn colours() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/onnx/colours.onnx")
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("offload-labels-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn photo(path: &Path, rgb: [u8; 3]) {
        image::RgbImage::from_pixel(64, 48, image::Rgb(rgb)).save(path).unwrap();
    }

    #[test]
    fn each_photo_gets_its_colour_and_the_folder_is_unchanged() {
        let d = dir("folder");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        photo(&d.join("A.JPG"), [230, 10, 10]);
        photo(&d.join("sub/B.jpg"), [10, 10, 230]);
        std::fs::write(d.join("broken.jpg"), b"not a photo").unwrap();
        std::fs::write(d.join("clip.MP4"), b"footage").unwrap();
        let before: Vec<_> = walkdir::WalkDir::new(&d).into_iter().map(|e| e.unwrap().into_path()).collect();

        let out = label_folder(&d, &colours()).unwrap();
        assert_eq!(out["photos"], 3);
        assert_eq!(out["labelled"], 2);
        assert_eq!(out["unreadable"], 1);
        let first = |name: &str| {
            let r = out["results"].as_array().unwrap().iter().find(|r| r["photo"].as_str().unwrap().ends_with(name)).unwrap();
            r["labels"][0]["label"].as_str().unwrap().to_string()
        };
        assert_eq!(first("A.JPG"), "red");
        assert_eq!(first("B.jpg"), "blue");

        let after: Vec<_> = walkdir::WalkDir::new(&d).into_iter().map(|e| e.unwrap().into_path()).collect();
        assert_eq!(before, after);
        assert_eq!(std::fs::read(d.join("clip.MP4")).unwrap(), b"footage");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn classes_without_names_are_numbered() {
        let d = dir("names");
        std::fs::copy(colours(), d.join("m.onnx")).unwrap();
        photo(&d.join("g.jpg"), [10, 230, 10]);
        let m = Model::load(&d.join("m.onnx")).unwrap();
        assert_eq!(m.label(&d.join("g.jpg")).unwrap()[0].0, "class 1");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_isnt_a_model_is_refused() {
        let d = dir("bad");
        std::fs::write(d.join("x.onnx"), b"nope").unwrap();
        assert!(Model::load(&d.join("x.onnx")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scores_add_up_to_one_and_weak_ones_are_dropped() {
        let s = softmax(&[2.0, 1.0, 0.1, -3.0]);
        assert!((s.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        let t = top(&s);
        assert_eq!(t.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![0, 1]);
    }
}
