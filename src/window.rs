use objc2::{MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSBackingStoreType, NSEventType, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

use crate::{
    Delegate,
    storage::{Frame, Storage},
};
use objc2::DefinedClass;

define_class!(
    // SAFETY: This NSWindow subclass handles events on the AppKit thread.
    #[unsafe(super = NSWindow)]
    #[name = "ReadRichardsWindow"]
    #[thread_kind = MainThreadOnly]
    struct ReaderWindow;

    impl ReaderWindow {
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &objc2_app_kit::NSEvent) {
            if matches!(event.r#type(), NSEventType::KeyDown | NSEventType::LeftMouseDown
                | NSEventType::LeftMouseDragged | NSEventType::LeftMouseUp | NSEventType::ScrollWheel
                | NSEventType::OtherMouseDown | NSEventType::OtherMouseUp)
                && let Some(delegate) = self.delegate()
                && let Some(app) = AsRef::<AnyObject>::as_ref(&*delegate).downcast_ref::<Delegate>()
                && let Some(reader) = app.ivars().reader.borrow().as_ref()
            {
                let handled = match event.r#type() {
                    NSEventType::KeyDown => reader.handle_navigation_key(self, event),
                    _ => reader.handle_mouse(event),
                };
                if handled { return; }
            }
            // SAFETY: Forward every unhandled event to NSWindow unchanged.
            unsafe { let _: () = msg_send![super(self), sendEvent: event]; }
        }
    }
);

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
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let window: Retained<ReaderWindow> = msg_send![ReaderWindow::alloc(mtm),
            initWithContentRect: rect(0., 0., 960., 660.),
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ];
        window.setReleasedWhenClosed(false);
        Retained::into_super(window)
    };
    crate::file_drop::register(&window);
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

    window
}
