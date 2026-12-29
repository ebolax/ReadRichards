use crate::{Delegate, Reader};
use objc2::{MainThreadOnly, runtime::Sel, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

fn submenu(bar: &NSMenu, title: &str) -> objc2::rc::Retained<NSMenu> {
    let item = NSMenuItem::new(bar.mtm());
    let menu = NSMenu::initWithTitle(NSMenu::alloc(bar.mtm()), &NSString::from_str(title));
    bar.addItem(&item);
    item.setSubmenu(Some(&menu));
    menu
}

fn action(
    menu: &NSMenu,
    title: &str,
    key: &str,
    selector: Sel,
    target: Option<&objc2::runtime::AnyObject>,
) {
    // SAFETY: All selectors below are single-sender AppKit actions. The delegate
    // outlives the event loop. A nil target uses the standard responder chain.
    unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(menu.mtm()),
            &NSString::from_str(title),
            Some(selector),
            &NSString::from_str(key),
        );
        if key == "\u{1b}" {
            item.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::empty());
        }
        if let Some(delegate) = target {
            item.setTarget(Some(delegate));
        }
        menu.addItem(&item);
    }
}

pub(super) fn install(app: &NSApplication, delegate: &Delegate, reader: Option<&Reader>) {
    let bar = NSMenu::new(app.mtm());
    let main = submenu(&bar, "ReadRichards");
    action(
        &main,
        "About ReadRichards",
        "",
        sel!(orderFrontStandardAboutPanel:),
        None,
    );
    main.addItem(&NSMenuItem::separatorItem(app.mtm()));
    action(&main, "Settings…", ",", sel!(showSettings:), Some(delegate));
    main.addItem(&NSMenuItem::separatorItem(app.mtm()));
    action(&main, "Hide ReadRichards", "h", sel!(hide:), None);
    action(&main, "Quit ReadRichards", "q", sel!(terminate:), None);

    let file = submenu(&bar, "File");
    action(
        &file,
        "Open Document…",
        "o",
        sel!(chooseDocument:),
        Some(delegate),
    );
    if reader.is_none() {
        action(
            &file,
            "Add to Library…",
            "O",
            sel!(addToLibrary:),
            Some(delegate),
        );
    } else {
        action(
            &file,
            "Back to Library",
            "\u{1b}",
            sel!(returnToLibrary:),
            Some(delegate),
        );
    }
    action(&file, "Close Window", "w", sel!(performClose:), None);

    let edit = submenu(&bar, "Edit");
    action(&edit, "Cut", "x", sel!(cut:), None);
    action(&edit, "Copy", "c", sel!(copy:), None);
    action(&edit, "Paste", "v", sel!(paste:), None);
    action(&edit, "Select All", "a", sel!(selectAll:), None);

    let target = reader.map(|r| r.as_ref() as &objc2::runtime::AnyObject);
    let caps = reader.map(Reader::capabilities).unwrap_or_default();
    if caps.selection {
        action(
            &edit,
            "Select Page Text",
            "A",
            sel!(selectPageText:),
            target,
        );
    }
    if caps.search {
        edit.addItem(&NSMenuItem::separatorItem(app.mtm()));
        action(&edit, "Find…", "f", sel!(focusSearch:), target);
        action(&edit, "Find Next", "g", sel!(nextMatch:), target);
        action(&edit, "Find Previous", "G", sel!(previousMatch:), target);
        if caps.selection {
            action(
                &edit,
                "Use Selection for Find",
                "e",
                sel!(findSelection:),
                target,
            );
        }
        action(&edit, "Clear Search", "", sel!(clearSearch:), target);
    }

    let go = submenu(&bar, "Go");
    action(&go, "Previous Page", "[", sel!(previousPage:), target);
    action(&go, "Next Page", "]", sel!(nextPage:), target);
    action(&go, "First Page", "", sel!(firstPage:), target);
    action(&go, "Last Page", "", sel!(lastPage:), target);
    action(&go, "Go to Page…", "l", sel!(focusPage:), target);

    let view = submenu(&bar, "View");
    action(&view, "Zoom In", "=", sel!(zoomIn:), None);
    action(&view, "Zoom Out", "-", sel!(zoomOut:), None);
    action(
        &view,
        "Toggle Full Screen",
        "",
        sel!(toggleFullScreen:),
        None,
    );

    let window = submenu(&bar, "Window");
    action(&window, "Minimize", "m", sel!(performMiniaturize:), None);
    action(&window, "Zoom", "", sel!(performZoom:), None);
    app.setWindowsMenu(Some(&window));
    app.setMainMenu(Some(&bar));
}
