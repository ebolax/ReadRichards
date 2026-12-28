use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("ReadRichards requires Apple Silicon macOS.");

#[cfg(test)]
mod smoke;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAlert, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSModalResponseOK, NSOpenPanel, NSWindow, NSWindowDelegate,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSString, NSURL,
    ns_string,
};
use objc2_uniform_type_identifiers::UTTypePDF;

mod storage;
use storage::Storage;
mod menu;
mod reader;
use reader::Reader;
mod window;

struct State {
    storage: Rc<Storage>,
    window: OnceCell<Retained<NSWindow>>,
    reader: RefCell<Option<Retained<Reader>>>,
    pending: RefCell<Option<Retained<NSURL>>>,
}

define_class!(
    // SAFETY: NSObject permits subclassing and AppKit callbacks stay on the main thread.
    #[unsafe(super = NSObject)]
    #[name = "ReadRichardsDelegate"]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidMove:))]
        fn moved(&self, _: &NSNotification) { self.save_window(); }

        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _: &NSNotification) {
            if let Some(reader) = self.ivars().reader.borrow().as_ref() {
                reader.resize();
            }
            self.save_window();
        }

        #[unsafe(method(windowDidEndLiveResize:))]
        fn finished_resize(&self, _: &NSNotification) { self.save_window(); }
    }

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationWillTerminate:))]
        fn terminating(&self, _: &NSNotification) { self.save_window(); }

        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            let mtm = self.mtm();
            let app = NSApplication::sharedApplication(mtm);
            menu::install(&app, self, None);
            let window = self.ivars().window.get_or_init(|| window::create(self));
            window.setDelegate(Some(ProtocolObject::from_ref(self)));
            window.makeKeyAndOrderFront(None);
            self.save_window();
            #[cfg(not(test))]
            app.activate();
            let pending = self.ivars().pending.take();
            if let Some(url) = pending {
                self.open(&url);
            }
            #[cfg(test)]
            {
                smoke::run(&app, self);
                app.terminate(None);
            }
        }

        #[unsafe(method(application:openFile:))]
        fn open_file(&self, _: &NSApplication, path: &NSString) -> bool {
            self.open(&NSURL::fileURLWithPath(path))
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminate_on_close(&self, _: &NSApplication) -> bool {
            true
        }
    }

    impl Delegate {
        #[unsafe(method(returnToWelcome:))]
        fn return_to_welcome(&self, _: &AnyObject) {
            let Some(window)=self.ivars().window.get() else{return};
            if let Some(reader)=self.ivars().reader.take() {
                reader.detach();
                menu::install(&NSApplication::sharedApplication(self.mtm()),self,None);
                window::show_welcome(window,self);
            }
        }

        #[unsafe(method(chooseDocument:))]
        fn choose_document(&self, _: &AnyObject) {
            let panel = self.open_panel();
            if panel.runModal() == NSModalResponseOK && let Some(url) = panel.URL() {
                self.open(&url);
            }
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, storage: Storage) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(State {
            storage: Rc::new(storage),
            window: OnceCell::new(),
            reader: RefCell::default(),
            pending: RefCell::default(),
        });
        // SAFETY: NSObject's designated initializer takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    fn open_panel(&self) -> Retained<NSOpenPanel> {
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: UTTypePDF is a system constant on all supported macOS versions.
        panel.setAllowedContentTypes(&NSArray::from_slice(&[unsafe { UTTypePDF }]));
        match self.ivars().storage.last_directory() {
            Ok(Some(path)) => panel.setDirectoryURL(NSURL::from_directory_path(path).as_deref()),
            Err(e) => eprintln!("Could not read the last document folder: {e:#}"),
            Ok(None) => {}
        }
        panel
    }

    fn save_window(&self) {
        if let Some(window) = self.ivars().window.get()
            && let Err(error) = window::save(window, &self.ivars().storage)
        {
            eprintln!("Could not save window settings: {error:#}");
        }
    }

    fn open(&self, url: &NSURL) -> bool {
        let Some(window) = self.ivars().window.get() else {
            // Finder can send an open event before applicationDidFinishLaunching.
            self.ivars().pending.replace(Some(url.retain()));
            return true;
        };
        let reader = match Reader::open(window, url) {
            Ok(reader) => reader,
            Err(message) => {
                let alert = NSAlert::new(self.mtm());
                alert.setMessageText(ns_string!("Could not open this PDF"));
                alert.setInformativeText(&NSString::from_str(message));
                alert.runModal();
                return false;
            }
        };
        if let Some(old) = self.ivars().reader.replace(Some(reader.clone())) {
            old.detach();
        }
        if let Err(error) = reader.track(&self.ivars().storage, url) {
            eprintln!("Could not save library entry: {error:#}");
        }
        menu::install(
            &NSApplication::sharedApplication(self.mtm()),
            self,
            Some(&reader),
        );
        window.makeKeyAndOrderFront(None);
        true
    }
}

fn main() {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("AppKit requires the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        #[cfg(test)]
        let test_dir = tempfile::tempdir().unwrap();
        #[cfg(test)]
        let storage = Storage::open(test_dir.path()).unwrap();
        #[cfg(not(test))]
        let storage = match Storage::for_user() {
            Ok(storage) => storage,
            Err(error) => {
                let alert = NSAlert::new(mtm);
                alert.setMessageText(ns_string!("Could not open ReadRichards storage"));
                alert.setInformativeText(&NSString::from_str(&format!("{error:#}")));
                alert.runModal();
                return;
            }
        };
        let delegate = Delegate::new(mtm, storage);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        #[cfg(not(test))]
        open_argument(&delegate);
        app.run();
    });
}

#[cfg(not(test))]
fn open_argument(delegate: &Delegate) {
    if let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from)
        && !path.as_os_str().as_encoded_bytes().starts_with(b"-")
        && let Ok(path) = std::path::absolute(path)
        && let Some(url) = NSURL::from_file_path(path)
    {
        delegate.open(&url);
    }
}
