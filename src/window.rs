use objc2::{MainThreadOnly, rc::Retained, sel};
use objc2_app_kit::{
    NSAutoresizingMaskOptions as Mask, NSBackingStoreType, NSButton, NSColor, NSFont, NSImage,
    NSImageScaling, NSImageView, NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

use crate::{
    Delegate,
    storage::{Frame, Storage},
};
use objc2::DefinedClass;

pub(super) fn save(window: &NSWindow, storage: &Storage) -> anyhow::Result<()> {
    if window.inLiveResize() || window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return Ok(());
    }
    let frame = window.frame();
    storage.save_frame(Frame {
        x: frame.origin.x,
        y: frame.origin.y,
        width: frame.size.width,
        height: frame.size.height,
    })
}

pub(super) fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub(super) fn create(delegate: &Delegate) -> Retained<NSWindow> {
    let mtm = delegate.mtm();
    // SAFETY: The delegate owns the window for the entire app lifetime.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect(0., 0., 960., 660.),
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(ns_string!("ReadRichards"));
    window.setContentMinSize(NSSize::new(560., 360.));
    window.center();
    match delegate.ivars().storage.frame() {
        Ok(Some(f)) if f.width >= 560. && f.height >= 360. => {
            window.setFrame_display(rect(f.x, f.y, f.width, f.height), false);
            if window.screen().is_none() {
                window.center();
            }
            let frame =
                window.constrainFrameRect_toScreen(window.frame(), window.screen().as_deref());
            window.setFrame_display(frame, false);
        }
        Err(error) => eprintln!("Could not load window settings: {error:#}"),
        _ => {}
    }

    show_welcome(&window, delegate);
    window
}

pub(super) fn show_welcome(window: &NSWindow, delegate: &Delegate) {
    let mtm = window.mtm();
    window.setRepresentedURL(None);
    window.setTitle(ns_string!("ReadRichards"));
    window.setSubtitle(ns_string!(""));
    let frame = window.contentView().unwrap().bounds();
    let content = NSView::initWithFrame(NSView::alloc(mtm), frame);
    let size = frame.size;
    let welcome = NSView::initWithFrame(
        NSView::alloc(mtm),
        rect(
            (size.width - 440.) / 2.,
            (size.height - 240.) / 2.,
            440.,
            240.,
        ),
    );
    welcome.setAutoresizingMask(
        Mask::ViewMinXMargin | Mask::ViewMaxXMargin | Mask::ViewMinYMargin | Mask::ViewMaxYMargin,
    );

    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        ns_string!("book.closed.fill"),
        None,
    );
    let icon = NSImageView::initWithFrame(NSImageView::alloc(mtm), rect(188., 164., 64., 64.));
    icon.setImage(symbol.as_deref());
    icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    icon.setContentTintColor(Some(&NSColor::controlAccentColor()));
    welcome.addSubview(&icon);

    let title = NSTextField::labelWithString(ns_string!("ReadRichards"), mtm);
    title.setFont(Some(&NSFont::boldSystemFontOfSize(28.)));
    title.setAlignment(NSTextAlignment::Center);
    title.setFrame(rect(0., 114., 440., 38.));
    welcome.addSubview(&title);

    let hint = NSTextField::labelWithString(ns_string!("Choose a PDF to start reading."), mtm);
    hint.setTextColor(Some(&NSColor::secondaryLabelColor()));
    hint.setAlignment(NSTextAlignment::Center);
    hint.setFrame(rect(0., 87., 440., 22.));
    welcome.addSubview(&hint);

    // SAFETY: The delegate implements chooseDocument: and outlives this button.
    let open = unsafe {
        NSButton::buttonWithTitle_target_action(
            ns_string!("Open PDF…"),
            Some(delegate),
            Some(sel!(chooseDocument:)),
            mtm,
        )
    };
    open.setFrame(rect(146., 30., 148., 36.));
    open.setKeyEquivalent(ns_string!("\r"));
    welcome.addSubview(&open);
    content.addSubview(&welcome);
    window.setContentView(Some(&content));
}
