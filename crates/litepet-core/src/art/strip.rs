//! Built-in animations are validated and registered by the application at
//! build time. Keep the compressed resource until a consumer needs its pixels.
//! Imported images always go through the normal eager validation path.
use super::{W, decode};
use image::RgbaImage;
use std::{
    ops::Deref,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug)]
pub struct Strip(Source);

#[derive(Clone, Debug)]
enum Source {
    Pixels(Arc<RgbaImage>),
    Bundled {
        webp: &'static [u8],
        frames: u32,
        pixels: Arc<OnceLock<Arc<RgbaImage>>>,
    },
}

impl Strip {
    /// Only for trusted, prevalidated resources included in the executable.
    /// The declared frame count must match the registered strip.
    pub fn bundled(webp: &'static [u8], frames: u32) -> Self {
        Self(Source::Bundled {
            webp,
            frames,
            pixels: Arc::default(),
        })
    }

    pub fn encoded(&self) -> Option<&'static [u8]> {
        match self.0 {
            Source::Bundled { webp, .. } => Some(webp),
            Source::Pixels(_) => None,
        }
    }

    pub fn is_decoded(&self) -> bool {
        match &self.0 {
            Source::Bundled { pixels, .. } => pixels.get().is_some(),
            Source::Pixels(_) => true,
        }
    }

    pub(super) fn frames(&self) -> u32 {
        match &self.0 {
            Source::Pixels(image) => image.width() / W,
            Source::Bundled { frames, .. } => *frames,
        }
    }

    fn shared(&self) -> &Arc<RgbaImage> {
        match &self.0 {
            Source::Pixels(image) => image,
            Source::Bundled { webp, pixels, .. } => {
                pixels.get_or_init(|| Arc::new(decode(webp).expect("invalid built-in animation strip")))
            }
        }
    }

    pub fn into_pixels(self) -> Arc<RgbaImage> {
        match self.0 {
            Source::Pixels(pixels) => pixels,
            Source::Bundled { .. } => self.shared().clone(),
        }
    }

    pub fn make_mut(&mut self) -> &mut RgbaImage {
        if let Source::Bundled { .. } = self.0 {
            self.0 = Source::Pixels(self.shared().clone());
        }
        let Source::Pixels(image) = &mut self.0 else {
            unreachable!()
        };
        Arc::make_mut(image)
    }
}

impl From<RgbaImage> for Strip {
    fn from(image: RgbaImage) -> Self {
        Self(Source::Pixels(Arc::new(image)))
    }
}

impl From<Arc<RgbaImage>> for Strip {
    fn from(image: Arc<RgbaImage>) -> Self {
        Self(Source::Pixels(image))
    }
}

impl AsRef<RgbaImage> for Strip {
    fn as_ref(&self) -> &RgbaImage {
        self.shared()
    }
}

impl Deref for Strip {
    type Target = RgbaImage;

    fn deref(&self) -> &Self::Target {
        self.as_ref()
    }
}

impl PartialEq for Strip {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(self.shared(), other.shared()) || self.as_ref() == other.as_ref()
    }
}
