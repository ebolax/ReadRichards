use crate::i18n::ns;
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
    NSAlert, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSDragOperation,
    NSDraggingInfo, NSModalResponseOK, NSOpenPanel, NSWindow, NSWindowDelegate,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSString, NSURL,
};
use objc2_uniform_type_identifiers::{UTType, UTTypePDF};

mod file_drop;
mod fonts;
mod i18n;
mod library;
mod settings;
mod storage;
use storage::Storage;
mod menu;
mod reader;
use reader::Reader;
mod window;

#[derive(Clone, Copy, PartialEq)]
enum LibraryPolicy {
    Register,
    ExistingOnly,
}

struct State {
    storage: Rc<Storage>,
    fonts: fonts::Fonts,
    window: OnceCell<Retained<NSWindow>>,
    settings: OnceCell<settings::SettingsWindow>,
    reader: RefCell<Option<Retained<Reader>>>,
    library: RefCell<Option<library::Library>>,
    covers: RefCell<library::Covers>,
    pending: RefCell<Option<(Retained<NSURL>, LibraryPolicy)>>,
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
        #[unsafe(method(windowWillClose:))]
        fn closing_main_window(&self, _: &NSNotification) {
            if let Some(settings) = self.ivars().settings.get() {
                settings.panel.orderOut(None);
            }
        }

        #[unsafe(method(windowDidResignKey:))]
        fn resigned(&self, _: &NSNotification) {
            if let Some(reader) = self.ivars().reader.borrow().as_ref() {
                reader.end_mouse_input();
            }
        }

        #[unsafe(method(windowDidMove:))]
        fn moved(&self, _: &NSNotification) { self.save_window(); }

        #[unsafe(method(windowDidUpdate:))]
        fn updated(&self, _: &NSNotification) {
            self.sync_library_width();
        }

        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _: &NSNotification) {
            if let Some(reader) = self.ivars().reader.borrow().as_ref() {
                reader.resize();
            } else {
                self.refresh_library();
            }
            self.save_window();
        }

        #[unsafe(method(windowDidEndLiveResize:))]
        fn finished_resize(&self, _: &NSNotification) { self.save_window(); }
    }

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationWillTerminate:))]
        fn terminating(&self, _: &NSNotification) {
            if let Some(reader) = self.ivars().reader.borrow().as_ref() {
                reader.end_mouse_input();
            }
            self.save_window();
        }

        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            let mtm = self.mtm();
            let app = NSApplication::sharedApplication(mtm);
            self.ivars().storage.theme().unwrap_or_default().apply(&app);
            menu::install(&app, self, None);
            let window = self.ivars().window.get_or_init(|| window::create(self));
            self.show_library();
            window.setDelegate(Some(ProtocolObject::from_ref(self)));
            window.makeKeyAndOrderFront(None);
            self.save_window();
            #[cfg(not(test))]
            app.activate();
            let pending = self.ivars().pending.take();
            if let Some((url, policy)) = pending {
                self.open_with_policy(&url, policy);
            }
            #[cfg(test)]
            {
                smoke::run(&app, self);
                app.terminate(None);
            }
        }

        #[unsafe(method(application:openFile:))]
        fn open_file(&self, _: &NSApplication, path: &NSString) -> bool {
            self.open_with_policy(&NSURL::fileURLWithPath(path), LibraryPolicy::ExistingOnly)
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminate_on_close(&self, _: &NSApplication) -> bool {
            true
        }
    }

    impl Delegate {
        #[unsafe(method(showSettings:))]
        fn show_settings(&self, _: &AnyObject) {
            self.ivars().settings.get_or_init(|| settings::create(self))
                .panel.makeKeyAndOrderFront(None);
        }

        #[unsafe(method(changeLanguage:))]
        fn change_language(&self, sender: &objc2_app_kit::NSPopUpButton) {
            settings::change_language(self, sender);
        }

        #[unsafe(method(changeInterfaceFont:))]
        fn change_interface_font(&self, sender: &objc2_app_kit::NSPopUpButton) {
            settings::change_font(self, sender);
        }

        #[unsafe(method(changeTheme:))]
        fn change_theme(&self, sender: &objc2_app_kit::NSSegmentedControl) {
            settings::change_theme(self, sender);
        }

        #[unsafe(method(returnToLibrary:))]
        fn return_to_library(&self, _: &AnyObject) {
            if let Some(settings) = self.ivars().settings.get()
                && settings.panel.isKeyWindow()
            {
                settings.panel.performClose(None);
                return;
            }
            if let Some(reader)=self.ivars().reader.take() {
                reader.detach();
                menu::install(&NSApplication::sharedApplication(self.mtm()),self,None);
                self.show_library();
            }
        }

        #[unsafe(method(libraryAction:))]
        fn library_action(&self, sender: &objc2_app_kit::NSControl) {
            self.handle_library_action(sender.tag(), None);
        }

        #[unsafe(method(libraryMenuAction:))]
        fn library_menu_action(&self, sender: &objc2_app_kit::NSMenuItem) {
            if let Some(id) = sender.representedObject().and_then(|value| value.downcast::<objc2_foundation::NSNumber>().ok()) {
                self.handle_library_action(sender.tag(), Some(id.as_i64()));
            }
        }

        #[cfg(test)]
        #[unsafe(method(answerRemoval:))]
        fn answer_removal(&self, code: &objc2_foundation::NSNumber) {
            NSApplication::sharedApplication(self.mtm()).stopModalWithCode(code.as_i64() as isize);
        }

        #[unsafe(method(loadCover:))]
        fn load_cover(&self, _: Option<&AnyObject>) {
            if let Some(library) = self.ivars().library.borrow_mut().as_mut() {
                library.load_cover(self);
            }
        }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drop_operation(sender)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.drop_operation(sender)
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            self.drop_documents(sender)
        }

        #[unsafe(method(addToLibrary:))]
        fn add_to_library(&self, _: &AnyObject) {
            let panel = self.add_panel();
            if panel.runModal() == NSModalResponseOK {
                self.import_selection(&panel.URLs());
            }
        }

        #[unsafe(method(chooseDocument:))]
        fn choose_document(&self, _: &AnyObject) {
            let panel = self.open_panel();
            if panel.runModal() == NSModalResponseOK && let Some(url) = panel.URL() {
                self.open_with_policy(&url, LibraryPolicy::ExistingOnly);
            }
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, storage: Storage) -> Retained<Self> {
        storage.language().unwrap_or_default().apply();
        let this = Self::alloc(mtm).set_ivars(State {
            fonts: fonts::Fonts::new(storage.typeface().unwrap_or_default()),
            covers: RefCell::new(library::Covers::new(storage.cover_dir())),
            storage: Rc::new(storage),
            window: OnceCell::new(),
            settings: OnceCell::new(),
            reader: RefCell::default(),
            library: RefCell::default(),
            pending: RefCell::default(),
        });
        // SAFETY: NSObject's designated initializer takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    fn add_panel(&self) -> Retained<NSOpenPanel> {
        let panel = self.open_panel();
        panel.setAllowsMultipleSelection(true);
        panel.setPrompt(Some(&ns("library.add")));
        panel.setMessage(Some(&ns("library.picker")));
        panel
    }

    fn open_panel(&self) -> Retained<NSOpenPanel> {
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: UTTypePDF is a system constant on all supported macOS versions.
        let mut types = vec![unsafe { UTTypePDF }.retain()];
        types.extend(
            [
                "djvu", "cbz", "cbr", "cb7", "doc", "docx", "odt", "epub", "mobi", "azw3", "fb2",
                "rtf", "txt",
            ]
            .into_iter()
            .filter_map(|ext| UTType::typeWithFilenameExtension(&NSString::from_str(ext))),
        );
        panel.setAllowedContentTypes(&NSArray::from_retained_slice(&types));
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
        self.open_with_policy(url, LibraryPolicy::Register)
    }

    fn open_with_policy(&self, url: &NSURL, policy: LibraryPolicy) -> bool {
        let Some(window) = self.ivars().window.get() else {
            // Finder can send an open event before applicationDidFinishLaunching.
            self.ivars().pending.replace(Some((url.retain(), policy)));
            return true;
        };
        let reader = match Reader::open(window, url) {
            Ok(reader) => reader,
            Err(message) => {
                let alert = NSAlert::new(self.mtm());
                alert.setMessageText(&ns("error.open"));
                alert.setInformativeText(&NSString::from_str(message));
                alert.runModal();
                return false;
            }
        };
        reader.apply_fonts(&self.ivars().fonts);
        self.ivars().library.take();
        if let Some(old) = self.ivars().reader.replace(Some(reader.clone())) {
            old.detach();
        }
        if let Err(error) = reader.track(&self.ivars().storage, policy) {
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
                alert.setMessageText(&ns("error.storage"));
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
