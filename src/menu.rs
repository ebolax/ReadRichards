use crate::i18n::t;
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
        t("menu.about"),
        "",
        sel!(orderFrontStandardAboutPanel:),
        None,
    );
    main.addItem(&NSMenuItem::separatorItem(app.mtm()));
    action(
        &main,
        t("menu.settings"),
        ",",
        sel!(showSettings:),
        Some(delegate),
    );
    main.addItem(&NSMenuItem::separatorItem(app.mtm()));
    action(&main, t("menu.hide"), "h", sel!(hide:), None);
    action(&main, t("menu.quit"), "q", sel!(terminate:), None);

    let file = submenu(&bar, t("menu.file"));
    action(
        &file,
        t("menu.open"),
        "o",
        sel!(chooseDocument:),
        Some(delegate),
    );
    if reader.is_none() {
        action(
            &file,
            t("menu.add"),
            "O",
            sel!(addToLibrary:),
            Some(delegate),
        );
    } else {
        action(
            &file,
            t("menu.back"),
            "\u{1b}",
            sel!(returnToLibrary:),
            Some(delegate),
        );
    }
    action(&file, t("menu.close"), "w", sel!(performClose:), None);

    let edit = submenu(&bar, t("menu.edit"));
    action(&edit, t("menu.cut"), "x", sel!(cut:), None);
    action(&edit, t("menu.copy"), "c", sel!(copy:), None);
    action(&edit, t("menu.paste"), "v", sel!(paste:), None);
    action(&edit, t("menu.select"), "a", sel!(selectAll:), None);

    let target = reader.map(|r| r.as_ref() as &objc2::runtime::AnyObject);
    let caps = reader.map(Reader::capabilities).unwrap_or_default();
    if caps.selection {
        action(
            &edit,
            t("menu.pageText"),
            "A",
            sel!(selectPageText:),
            target,
        );
    }
    if caps.search {
        edit.addItem(&NSMenuItem::separatorItem(app.mtm()));
        action(&edit, t("menu.find"), "f", sel!(focusSearch:), target);
        action(&edit, t("menu.next"), "g", sel!(nextMatch:), target);
        action(&edit, t("menu.previous"), "G", sel!(previousMatch:), target);
        if caps.selection {
            action(
                &edit,
                t("menu.selection"),
                "e",
                sel!(findSelection:),
                target,
            );
        }
        action(&edit, t("menu.clear"), "", sel!(clearSearch:), target);
    }

    let go = submenu(&bar, t("menu.go"));
    action(
        &go,
        t("menu.previousPage"),
        "[",
        sel!(previousPage:),
        target,
    );
    action(&go, t("menu.nextPage"), "]", sel!(nextPage:), target);
    action(&go, t("menu.first"), "", sel!(firstPage:), target);
    action(&go, t("menu.last"), "", sel!(lastPage:), target);
    action(&go, t("menu.jump"), "l", sel!(focusPage:), target);

    let view = submenu(&bar, t("menu.view"));
    action(&view, t("menu.zoomIn"), "=", sel!(zoomIn:), None);
    action(&view, t("menu.zoomOut"), "-", sel!(zoomOut:), None);
    action(
        &view,
        t("menu.fullscreen"),
        "",
        sel!(toggleFullScreen:),
        None,
    );

    let window = submenu(&bar, t("menu.window"));
    action(
        &window,
        t("menu.minimize"),
        "m",
        sel!(performMiniaturize:),
        None,
    );
    action(&window, t("menu.zoom"), "", sel!(performZoom:), None);
    app.setWindowsMenu(Some(&window));
    app.setMainMenu(Some(&bar));
}
