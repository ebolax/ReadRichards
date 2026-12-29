//! Interface fonts only. Embedded faces are never registered with the system or PDFKit.
use objc2::rc::Retained;
use objc2_app_kit::{
    NSFont, NSFontDescriptorSystemDesignRounded, NSFontWeightBold, NSFontWeightHeavy,
    NSFontWeightMedium, NSFontWeightRegular, NSFontWeightSemibold,
};
use objc2_core_foundation::{CFData, CFNumber, CFRetained};
use objc2_core_text::{CTFontDescriptor, CTFontManagerCreateFontDescriptorFromData};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Typeface {
    System,
    #[default]
    Manrope,
    Inter,
    #[serde(rename = "plus-jakarta-sans")]
    PlusJakartaSans,
    #[serde(rename = "dm-sans")]
    DmSans,
    Outfit,
    #[serde(rename = "sf-pro-rounded")]
    Rounded,
}

impl Typeface {
    pub const OPTIONS: [(Self, &'static str); 7] = [
        (Self::System, "System"),
        (Self::Rounded, "SF Pro Rounded"),
        (Self::Manrope, "Manrope"),
        (Self::Inter, "Inter"),
        (Self::PlusJakartaSans, "Plus Jakarta Sans"),
        (Self::DmSans, "DM Sans"),
        (Self::Outfit, "Outfit"),
    ];

    pub fn index(self) -> isize {
        Self::OPTIONS
            .iter()
            .position(|(face, _)| *face == self)
            .unwrap() as isize
    }

    fn descriptor(self) -> Option<CFRetained<CTFontDescriptor>> {
        let bytes: &'static [u8] = match self {
            Self::System | Self::Rounded => return None,
            Self::Manrope => include_bytes!("../assets/Manrope/Manrope.ttf"),
            Self::Inter => include_bytes!("../assets/Inter/Inter.ttf"),
            Self::PlusJakartaSans => {
                include_bytes!("../assets/PlusJakartaSans/PlusJakartaSans.ttf")
            }
            Self::DmSans => include_bytes!("../assets/DMSans/DMSans.ttf"),
            Self::Outfit => include_bytes!("../assets/Outfit/Outfit.ttf"),
        };
        let data = CFData::from_static_bytes(bytes);
        // SAFETY: The embedded TTF bytes are immutable and live for the entire process.
        unsafe { CTFontManagerCreateFontDescriptorFromData(&data) }
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(crate) enum Weight {
    Regular = 400,
    Medium = 500,
    SemiBold = 600,
    Bold = 700,
    ExtraBold = 800,
}

pub(crate) struct Fonts {
    face: Cell<Typeface>,
    descriptor: RefCell<Option<CFRetained<CTFontDescriptor>>>,
    cache: RefCell<HashMap<(Weight, u8), Retained<NSFont>>>,
}

impl Fonts {
    pub fn new(face: Typeface) -> Self {
        Self {
            face: Cell::new(face),
            descriptor: RefCell::new(face.descriptor()),
            cache: RefCell::default(),
        }
    }

    pub fn face(&self) -> Typeface {
        self.face.get()
    }

    pub fn select(&self, face: Typeface) {
        if self.face.replace(face) != face {
            self.cache.borrow_mut().clear();
            self.descriptor.replace(face.descriptor());
        }
    }

    pub fn get(&self, weight: Weight, size: u8) -> Retained<NSFont> {
        let system = || {
            // SAFETY: AppKit exports all five weight constants on macOS 14.
            let value = unsafe {
                match weight {
                    Weight::Regular => NSFontWeightRegular,
                    Weight::Medium => NSFontWeightMedium,
                    Weight::SemiBold => NSFontWeightSemibold,
                    Weight::Bold => NSFontWeightBold,
                    Weight::ExtraBold => NSFontWeightHeavy,
                }
            };
            NSFont::systemFontOfSize_weight(size.into(), value)
        };
        if self.face.get() == Typeface::System {
            return system();
        }
        self.cache
            .borrow_mut()
            .entry((weight, size))
            .or_insert_with(|| {
                if self.face() == Typeface::Rounded {
                    let native = system();
                    // SAFETY: AppKit provides the rounded design constant on macOS 14.
                    return native
                        .fontDescriptor()
                        .fontDescriptorWithDesign(unsafe { NSFontDescriptorSystemDesignRounded })
                        .and_then(|desc| NSFont::fontWithDescriptor_size(&desc, size.into()))
                        .unwrap_or(native);
                }
                let descriptor = self.descriptor.borrow();
                let Some(base) = descriptor.as_ref() else {
                    return system();
                };
                let axis = CFNumber::new_i32(i32::from_be_bytes(*b"wght"));
                // SAFETY: All bundled fonts support OpenType weights 400 through 800.
                let desc = unsafe { base.copy_with_variation(&axis, weight as u32 as f64) };
                NSFont::fontWithDescriptor_size((*desc).as_ref(), size.into())
                    .unwrap_or_else(system)
            })
            .clone()
    }
}
