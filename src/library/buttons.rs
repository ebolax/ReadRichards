//! Flat Library actions. AppKit still handles titles, symbols, input and accessibility.
use super::{ADD, CLEAR, OPEN, OPEN_FEATURE, READ, REMOVE, accent, rect};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSBezierPath, NSButton, NSColor, NSEvent, NSTrackingArea, NSTrackingAreaOptions as Tracking,
    NSView,
};
use objc2_foundation::{MainThreadMarker, NSRect};
use std::cell::Cell;

define_class!(
    // SAFETY: NSButton supports subclassing. Tracking and drawing run on the AppKit thread.
    #[unsafe(super = NSButton)]
    #[name = "ReadRichardsLibraryButton"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<bool>]
    struct LibraryButton;

    impl LibraryButton {
        #[unsafe(method(mouseEntered:))]
        fn enter(&self, _: &NSEvent) {
            self.ivars().set(true);
            NSView::setNeedsDisplay(self, true);
        }

        #[unsafe(method(mouseExited:))]
        fn exit(&self, _: &NSEvent) {
            self.ivars().set(false);
            NSView::setNeedsDisplay(self, true);
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            self.draw_background();
            // SAFETY: Draw the standard borderless NSButton content in the current context.
            unsafe { let _: () = msg_send![super(self), drawRect: dirty]; }
        }
    }
);

impl LibraryButton {
    fn draw_background(&self) {
        let tag = self.tag();
        let enabled = self.isEnabled();
        let hover = enabled && self.ivars().get();
        let pressed = enabled && self.isHighlighted();
        let large = matches!(tag, ADD | READ | OPEN_FEATURE | OPEN);
        if !large && !hover && !pressed {
            return;
        }
        let size = self.bounds().size;
        let inset = if large { 0.5 } else { 2.5 };
        let radius = if large { 8. } else { 6. };
        let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect(inset, 1.5, size.width - inset * 2., size.height - 3.),
            radius,
            radius,
        );
        let ink = NSColor::labelColor();
        if tag == ADD || (matches!(tag, READ | OPEN_FEATURE) && enabled) {
            accent()
                .colorWithAlphaComponent(if tag == ADD { 1. } else { 0.16 })
                .setFill();
            path.fill();
        }
        if pressed || hover {
            let tint = match tag {
                ADD => NSColor::blackColor(),
                REMOVE | CLEAR => NSColor::systemRedColor(),
                _ => ink.clone(),
            };
            tint.colorWithAlphaComponent(if pressed { 0.15 } else { 0.06 })
                .setFill();
            path.fill();
        }
        if large && tag != ADD {
            let border = if tag != OPEN && enabled {
                accent().colorWithAlphaComponent(0.32)
            } else {
                ink.colorWithAlphaComponent(if enabled { 0.17 } else { 0.08 })
            };
            border.setStroke();
            path.setLineWidth(1.);
            path.stroke();
        }
    }
}

pub(super) fn flat(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSButton> {
    // SAFETY: Initialize the subclass with NSButton's designated initializer. The
    // button owns its visible tracking area and handles both mouse notifications.
    unsafe {
        let button: Retained<LibraryButton> = msg_send![super(LibraryButton::alloc(mtm).set_ivars(Cell::new(false))), initWithFrame: frame];
        let area = NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            button.bounds(),
            Tracking::MouseEnteredAndExited | Tracking::InVisibleRect | Tracking::ActiveInKeyWindow,
            Some(&button),
            None,
        );
        button.addTrackingArea(&area);
        Retained::into_super(button)
    }
}
