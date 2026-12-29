//! Wheel navigation and Command-modified gestures inside the document viewport.
use super::{Mode, Reader};
use objc2::{DefinedClass, sel};
use objc2_app_kit::{NSCursor, NSEvent, NSEventModifierFlags as Flags, NSEventType as Event};
use objc2_foundation::{NSObject, NSObjectNSDelayedPerforming, NSPoint};
use std::cell::Cell;

#[derive(Default)]
pub(super) struct MouseState {
    drag: Cell<Option<NSPoint>>,
    middle: Cell<bool>,
    fractional_zoom: Cell<f64>,
    pending_save: Cell<bool>,
}

impl Reader {
    pub(crate) fn handle_mouse(&self, event: &NSEvent) -> bool {
        let s = self.ivars();
        let mouse = &s.mouse;
        let location = event.locationInWindow();
        // Finish a captured gesture even outside the page or after Command is released.
        match event.r#type() {
            Event::LeftMouseDragged => {
                let Some(last) = mouse.drag.get() else {
                    return false;
                };
                s.document.pan(last, location);
                mouse.drag.set(Some(location));
                return true;
            }
            Event::LeftMouseUp => return self.end_pan(),
            Event::OtherMouseUp => return event.buttonNumber() == 2 && mouse.middle.replace(false),
            Event::LeftMouseDown => {
                self.end_pan();
            }
            Event::OtherMouseDown if event.buttonNumber() == 2 => {}
            Event::ScrollWheel => {}
            _ => return false,
        }
        let view = s.document.view();
        let point = view.convertPoint_fromView(location, None);
        if !view.mouse_inRect(point, view.bounds()) {
            return false;
        }

        if !event.modifierFlags().contains(Flags::Command) {
            if event.r#type() != Event::ScrollWheel
                || event
                    .modifierFlags()
                    .intersects(Flags::Shift | Flags::Control | Flags::Option)
            {
                return false;
            }
            if s.prefs.get().mode == Mode::Horizontal {
                let dy = event.scrollingDeltaY();
                if dy.abs() <= event.scrollingDeltaX().abs() {
                    return false;
                }
                // Keep horizontal trackpad swipes native. Map the wheel to
                // window coordinates so zoom does not change the scroll speed.
                let distance = if event.hasPreciseScrollingDeltas() {
                    dy
                } else {
                    dy * 48.
                };
                let dx = if self.rtl() { -distance } else { distance };
                s.document
                    .pan(location, NSPoint::new(location.x + dx, location.y));
                return true;
            }
            return s.document.scroll_wheel(event);
        }

        match event.r#type() {
            Event::LeftMouseDown => {
                self.focus_document();
                mouse.drag.set(Some(location));
                NSCursor::closedHandCursor().push();
            }
            Event::OtherMouseDown => {
                mouse.middle.set(true);
                self.focus_document();
                self.configure(self.layout(self.page()).page_fit());
                self.save_preferences();
            }
            Event::ScrollWheel => {
                let delta = event.scrollingDeltaY();
                let steps = if event.hasPreciseScrollingDeltas() {
                    delta / 32.
                } else {
                    delta
                };
                self.zoom_at(point, steps);
            }
            _ => return false,
        }
        true
    }

    fn end_pan(&self) -> bool {
        if self.ivars().mouse.drag.take().is_some() {
            NSCursor::pop_class();
            return true;
        }
        false
    }

    pub(crate) fn end_mouse_input(&self) {
        self.end_pan();
        self.ivars().mouse.middle.set(false);
        self.flush_zoom();
    }

    fn zoom_at(&self, point: NSPoint, steps: f64) {
        if steps == 0. || !steps.is_finite() {
            return;
        }
        let s = self.ivars();
        let mut prefs = s.prefs.get();
        let old = f64::from(prefs.zoom);
        // Retain sub-percent changes from high-resolution trackpads.
        let target = ((old + s.mouse.fractional_zoom.get()) * 1.15_f64.powf(steps.clamp(-4., 4.)))
            .clamp(25., 500.);
        let rounded = target.round();
        s.mouse.fractional_zoom.set(target - rounded);
        if rounded == old {
            return;
        }
        s.rendering.set(true);
        let changed = s.document.zoom_at(point, rounded / old);
        s.rendering.set(false);
        if !changed {
            return;
        }
        prefs.zoom = rounded as u16;
        s.prefs.set(prefs);
        s.controls.sidebar.sync_zoom(prefs.zoom);
        self.update_page();

        // Coalesce wheel ticks into a single atomic settings write.
        self.cancel_zoom_save();
        s.mouse.pending_save.set(true);
        // SAFETY: saveWheelZoom: accepts nil and detach flushes it.
        unsafe {
            self.performSelector_withObject_afterDelay(sel!(saveWheelZoom:), None, 0.25);
        }
    }

    fn cancel_zoom_save(&self) {
        if !self.ivars().mouse.pending_save.replace(false) {
            return;
        }
        // SAFETY: This cancels only this reader's deferred wheel save.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(saveWheelZoom:),
                None,
            );
        }
    }

    pub(super) fn flush_zoom(&self) {
        if self.ivars().mouse.pending_save.get() {
            self.save_preferences();
        }
    }

    pub(super) fn save_preferences(&self) {
        self.cancel_zoom_save();
        let s = self.ivars();
        s.mouse.fractional_zoom.set(0.);
        if let Some(storage) = s.storage.get()
            && let Err(e) = storage.save_reader(s.prefs.get())
        {
            eprintln!("Could not save reader settings: {e:#}");
        }
    }
}
