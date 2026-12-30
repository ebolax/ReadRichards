//! Receive local file drags on the main window, independent of the active view.
use crate::{Delegate, LibraryPolicy, reader};
use objc2::{DefinedClass, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSDragOperation, NSDraggingInfo, NSPasteboardItem, NSPasteboardTypeFileURL, NSWindow,
};
use objc2_foundation::{NSArray, NSURL};

pub(super) fn register(window: &NSWindow) {
    // SAFETY: The file URL pasteboard type is an AppKit constant.
    window.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
}

fn file_url(item: &NSPasteboardItem) -> Option<Retained<NSURL>> {
    // SAFETY: Request only the native file URL representation, never text or links.
    let value = item.stringForType(unsafe { NSPasteboardTypeFileURL })?;
    let url = NSURL::URLWithString(&value)?;
    if !url.isFileURL()
        || url
            .host()
            .is_some_and(|h| !h.is_empty() && h.to_string() != "localhost")
    {
        return None;
    }
    let url = if url.isFileReferenceURL() {
        url.filePathURL()?
    } else {
        url
    };
    // Preserve the original spelling of Unicode paths used as SQLite keys.
    // URLs parsed from strings can decompose characters in to_file_path().
    let path = url.path()?.to_string();
    if !std::path::Path::new(&path).is_absolute() {
        return None;
    }
    NSURL::from_file_path(path)
}

impl Delegate {
    fn drag_items(
        &self,
        sender: &ProtocolObject<dyn NSDraggingInfo>,
    ) -> Option<Retained<NSArray<NSPasteboardItem>>> {
        if sender.draggingSource().is_some()
            || !sender
                .draggingSourceOperationMask()
                .contains(NSDragOperation::Copy)
        {
            return None;
        }
        let items = sender.draggingPasteboard().pasteboardItems()?;
        if self.ivars().reader.borrow().is_some() && items.count() != 1 {
            return None;
        }
        // During pointer motion, stop at the first supported extension.
        // Full validation and duplicate handling belong to the normal open/import paths.
        (0..items.count())
            .any(|i| {
                file_url(&items.objectAtIndex(i)).is_some_and(|url| reader::source(&url).is_ok())
            })
            .then_some(items)
    }

    pub(super) fn drop_operation(
        &self,
        sender: &ProtocolObject<dyn NSDraggingInfo>,
    ) -> NSDragOperation {
        if self.drag_items(sender).is_some() {
            NSDragOperation::Copy
        } else {
            NSDragOperation::None
        }
    }

    pub(super) fn drop_documents(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
        let Some(items) = self.drag_items(sender) else {
            return false;
        };
        let Some(urls) = items
            .to_vec()
            .iter()
            .map(|item| file_url(item))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        if self.ivars().reader.borrow().is_some() {
            self.open_with_policy(&urls[0], LibraryPolicy::ExistingOnly)
        } else {
            self.import_selection(&NSArray::from_retained_slice(&urls))
        }
    }
}

#[cfg(test)]
pub(super) fn check(d: &Delegate, sample: &NSURL) {
    use objc2::{MainThreadOnly, define_class, msg_send, runtime::AnyObject};
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting, NSView};
    use objc2_foundation::{NSObject, NSObjectProtocol};
    define_class!(
        // SAFETY: This test double supplies the three drag selectors used by the delegate.
        #[unsafe(super = NSObject)]
        #[name = "ReadRichardsTestDrag"]
        #[thread_kind = MainThreadOnly]
        #[ivars = Retained<NSPasteboard>]
        struct Drag;
        unsafe impl NSObjectProtocol for Drag {}
        impl Drag {
            #[unsafe(method(draggingSourceOperationMask))]
            fn mask(&self) -> NSDragOperation { NSDragOperation::Copy }
            #[unsafe(method(draggingSource))]
            fn source(&self) -> *mut AnyObject { std::ptr::null_mut() }
            #[unsafe(method_id(draggingPasteboard))]
            fn board(&self) -> Retained<NSPasteboard> { self.ivars().clone() }
        }
    );
    let window = d.ivars().window.get().unwrap();
    let board = NSPasteboard::pasteboardWithUniqueName();
    let allocated = Drag::alloc(d.mtm()).set_ivars(board.clone());
    // SAFETY: NSObject's initializer returns this allocated drag object.
    let drag: Retained<Drag> = unsafe { msg_send![super(allocated), init] };
    let drop_files = |urls: &[&NSURL]| {
        board.clearContents();
        let items: Vec<_> = urls
            .iter()
            .map(|url| {
                let item = NSPasteboardItem::new();
                // SAFETY: Use the standard file URL type on a private test pasteboard.
                assert!(
                    item.setString_forType(&url.absoluteString().unwrap(), unsafe {
                        NSPasteboardTypeFileURL
                    })
                );
                item
            })
            .collect();
        let objects: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = items
            .iter()
            .map(|item| ProtocolObject::from_ref(&**item))
            .collect();
        assert!(board.writeObjects(&NSArray::from_slice(&objects)));
        // SAFETY: Exercise the registered drag selectors with a private pasteboard.
        unsafe {
            let op: NSDragOperation = msg_send![window, draggingEntered: &*drag];

            if op != NSDragOperation::Copy {
                return false;
            }
            let update: NSDragOperation = msg_send![window, draggingUpdated: &*drag];
            assert_eq!(op, update);
            let ready: bool = msg_send![window, prepareForDragOperation: &*drag];
            assert!(ready);
            msg_send![window, performDragOperation: &*drag]
        }
    };
    fn check_targets(view: &NSView) {
        for ty in view.registeredDraggedTypes().to_vec() {
            assert!(
                !matches!(
                    ty.to_string().as_str(),
                    "NSFilenamesPboardType" | "public.file-url"
                ),
                "Unexpected file drop target: {view:?}"
            );
        }
        for v in view.subviews().to_vec() {
            check_targets(&v);
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let copy = |name: &str| {
        let path = dir.path().join(name);
        std::fs::copy(sample.to_file_path().unwrap(), &path).unwrap();
        NSURL::from_file_path(path).unwrap()
    };
    let first = copy("İlk belge #1.PDF");
    let second = copy("Second.pdf");
    let storage = &d.ivars().storage;
    let before = storage.entries().unwrap().len();
    check_targets(&window.contentView().unwrap());
    assert!(drop_files(&[&first, &second]));
    assert_eq!(storage.entries().unwrap().len(), before + 2);
    assert!(d.ivars().library.borrow().is_some());
    assert!(
        storage
            .contains_document(&first.to_file_path().unwrap())
            .unwrap()
    );
    storage
        .open_document(&second.to_file_path().unwrap(), 3)
        .unwrap()
        .save(2)
        .unwrap();
    assert!(d.open(&first));
    check_targets(&window.contentView().unwrap());
    assert!(!drop_files(&[&first, &second]));
    assert!(!drop_files(&[&copy("unsupported.xyz")]));
    let remote =
        NSURL::URLWithString(objc2_foundation::ns_string!("https://example.org/book.pdf")).unwrap();
    assert!(!drop_files(&[&remote]));
    assert!(window.title().to_string().contains("#1.PDF"));
    let unlisted = copy("Outside.pdf");
    assert!(drop_files(&[&unlisted]));
    d.ivars().reader.borrow().as_ref().unwrap().check_unlisted();
    assert!(
        !storage
            .contains_document(&unlisted.to_file_path().unwrap())
            .unwrap()
    );
    assert!(drop_files(&[&second]));
    assert_eq!(window.title().to_string(), "Second.pdf");
    d.ivars().reader.borrow().as_ref().unwrap().check_reset(2);
    assert_eq!(storage.entries().unwrap().len(), before + 2);
    let text = dir.path().join("Sample.txt");
    std::fs::write(&text, "test").unwrap();
    assert!(drop_files(&[&NSURL::from_file_path(text).unwrap()]));
    check_targets(&window.contentView().unwrap());
    assert!(drop_files(&[&first]));
    assert_eq!(storage.entries().unwrap().len(), before + 2);
    board.clearContents();
}
