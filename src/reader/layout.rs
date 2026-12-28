//! Shared reading preferences and one-based page navigation.
use objc2_foundation::NSSize;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Single,
    Spreads,
    Focus,
    #[default]
    Continuous,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Fit {
    #[default]
    Smart,
    Page,
    Width,
    Height,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Auto,
    Ltr,
    Rtl,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Wide {
    #[default]
    Keep,
    Split,
    Rotate,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub mode: Mode,
    pub fit: Fit,
    pub direction: Direction,
    pub wide: Wide,
    pub zoom: u16,
    pub gap: u8,
    pub spacing: bool,
    pub trim: bool,
    pub numbers: bool,
    pub awake: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            mode: Mode::Continuous,
            fit: Fit::Smart,
            direction: Direction::Auto,
            wide: Wide::Keep,
            zoom: 100,
            gap: 12,
            spacing: true,
            trim: false,
            numbers: true,
            awake: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub prefs: Preferences,
    pub rtl: bool,
    pub page: usize,
    pub pair: bool,
    pub step: usize,
    pub steps: usize,
    pub rotate: bool,
}
impl Layout {
    pub fn continuous(self) -> bool {
        self.prefs.mode == Mode::Continuous
    }
    pub fn gap(self) -> f64 {
        if self.prefs.spacing {
            self.prefs.gap.into()
        } else {
            0.
        }
    }
    fn magnification(self) -> f64 {
        let focus = match self.steps {
            4 => 1.95,
            2 => 2.,
            _ => 1.,
        };
        focus * if self.prefs.trim { 1.035 } else { 1. }
    }
    pub fn page_fit(self) -> Preferences {
        Preferences {
            fit: Fit::Page,
            zoom: (100. / self.magnification()).floor() as u16,
            ..self.prefs
        }
    }
    pub fn scale(self, viewport: NSSize, mut page: NSSize) -> f64 {
        if self.rotate {
            std::mem::swap(&mut page.width, &mut page.height);
        }
        let width = (viewport.width - self.gap()) / page.width.max(1.);
        let height = (viewport.height - self.gap()) / page.height.max(1.);
        let base = match self.prefs.fit {
            Fit::Width => width,
            Fit::Height => height,
            Fit::Smart if self.steps == 4 => width.max(height),
            Fit::Smart if self.steps == 2 || self.continuous() => width,
            Fit::Smart | Fit::Page => width.min(height),
        };
        (base * self.magnification() * f64::from(self.prefs.zoom) / 100.).max(0.001)
    }
    // Fractions measured from the top left, in display order.
    pub fn center(self) -> (f64, f64) {
        let left = (self.step.is_multiple_of(2)) != self.rtl;
        match self.steps {
            4 => (
                if left { 0.28 } else { 0.72 },
                if self.step < 2 { 0.27 } else { 0.73 },
            ),
            2 => (if left { 0.25 } else { 0.75 }, 0.5),
            _ => (0.5, 0.5),
        }
    }
}
