// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The native window. It only draws a `ViewModel` and sends `Command`s.
//!
//! The toolbar is made of AppKit views next to the page, not of web content.
//! Pages are drawn in their own area, which cuts off anything outside it, so a
//! page cannot draw over the toolbar or call it.

mod dialog;
mod layout;
mod menu;
mod tab_strip;
mod toolbar;

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSEvent, NSEventModifierFlags, NSEventType,
    NSModalResponseCancel, NSModalResponseOK, NSOpenPanel, NSStackView, NSTextField, NSView,
    NSWindow, NSWindowOrderingMode,
};
use objc2_foundation::{NSSize, NSString};
use queen_engine::{FileChooserId, Image, PageId};
use queen_engine_webkit::WebKitEngine;
use queen_engine_webkit::native::{ShellWindow, window_to_png};

use crate::brand;
use crate::shell::{Command, Shell, ViewModel, Window};
use crate::shortcuts::command_for;
use dialog::DialogPanel;
use tab_strip::TabStrip;

pub use menu::install as install_menu;
pub use toolbar::{Toolbar, ToolbarButton};

type Stack = Retained<NSStackView>;

/// Sends commands to the shell without keeping it alive.
#[derive(Clone, Default)]
pub struct Commands(Rc<RefCell<Weak<Shell>>>);

impl Commands {
    /// The window exists before the shell, so the shell is connected later.
    pub fn connect(&self, shell: &Rc<Shell>) {
        *self.0.borrow_mut() = Rc::downgrade(shell);
    }

    pub fn send(&self, command: Command) {
        let shell = self.0.borrow().upgrade();
        if let Some(shell) = shell {
            shell.run(command);
        }
    }
}

pub struct BrowserWindow {
    window: Retained<ShellWindow>,
    engine: Rc<WebKitEngine>,
    tab_strip: TabStrip,
    toolbar: Toolbar,
    message: Retained<NSTextField>,
    /// Holds the page views and the dialog panel, and nothing outside it is drawn.
    content: Retained<NSView>,
    dialog: DialogPanel,
    shown: RefCell<ViewModel>,
    file_sheet: RefCell<Option<Retained<NSOpenPanel>>>,
    commands: Commands,
    mtm: MainThreadMarker,
}

impl BrowserWindow {
    pub fn new(
        engine: Rc<WebKitEngine>,
        commands: Commands,
        size: Option<(f64, f64)>,
        on_close: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> Rc<Self> {
        let (width, height) = size.unwrap_or((1200.0, 800.0));
        let size = NSSize::new(width, height);
        let shortcuts = commands.clone();
        let window =
            ShellWindow::new(size, move |event| handle_key(event, &shortcuts), on_close, mtm);
        window.setTitle(&NSString::from_str(brand::DISPLAY_NAME));
        window.setMinSize(NSSize::new(480.0, 320.0));
        // macOS would otherwise save the window, with page titles, to disk.
        window.setRestorable(false);
        // The size is that of the whole window, title bar included.
        window.setFrame_display(objc2_foundation::NSRect::new(window.frame().origin, size), false);
        window.center();

        let tab_strip = TabStrip::new(commands.clone(), mtm);
        let toolbar = Toolbar::new(&commands, mtm);
        let message = layout::message_bar(mtm);
        let content = NSView::new(mtm);
        content.setClipsToBounds(true);
        let dialog = DialogPanel::new(&commands, mtm);
        dialog.attach(&content);

        let rows: [&NSView; 4] = [&tab_strip.view, &toolbar.view, &message, &content];
        let stack = layout::rows(&rows, mtm);
        window.setContentView(Some(&stack));
        Rc::new(Self {
            window,
            engine,
            tab_strip,
            toolbar,
            message,
            content,
            dialog,
            shown: RefCell::default(),
            file_sheet: RefCell::default(),
            commands,
            mtm,
        })
    }

    /// Puts the window on screen and gives it the keyboard.
    pub fn open(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    /// Puts the window on screen without taking the keyboard from another app.
    pub fn open_behind(&self) {
        self.window.orderFrontRegardless();
    }

    /// True when the window has been drawn and is on screen.
    pub fn is_ready(&self) -> bool {
        self.window.displayIfNeeded();
        self.window.isVisible()
    }
}

impl Window for BrowserWindow {
    fn show(&self, view: &ViewModel) {
        self.tab_strip.show(&view.tabs);
        self.toolbar.show(view, &self.shown.borrow());
        self.message.setStringValue(&NSString::from_str(view.message.as_deref().unwrap_or("")));
        self.message.setHidden(view.message.is_none());
        for tab in &view.tabs {
            if let Ok(page) = self.engine.view(tab.page) {
                page.setHidden(!tab.active);
            }
        }
        self.dialog.show(view.dialog.as_ref());
        *self.shown.borrow_mut() = view.clone();
    }

    fn page_opened(&self, page: PageId) {
        let Ok(view) = self.engine.view(page) else { return };
        view.setFrame(self.content.bounds());
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // Below everything else in the page area, so that the dialog panel stays on top.
        self.content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
    }

    fn page_closing(&self, page: PageId) {
        if let Ok(view) = self.engine.view(page) {
            view.removeFromSuperview();
        }
    }

    fn focus_address(&self) {
        self.toolbar.address.select_all();
    }

    fn focus_page(&self, page: PageId) {
        if let Ok(view) = self.engine.view(page) {
            self.window.makeFirstResponder(Some(&view));
        }
    }

    fn choose_files(&self, chooser: FileChooserId, site: &str, multiple: bool, directories: bool) {
        let panel = NSOpenPanel::openPanel(self.mtm);
        panel.setMessage(Some(&NSString::from_str(&format!("Choose what to send to {site}"))));
        panel.setAllowsMultipleSelection(multiple);
        panel.setCanChooseDirectories(directories);
        let (chosen, commands) = (panel.clone(), self.commands.clone());
        let done = block2::RcBlock::new(move |response| {
            let files = if response == NSModalResponseOK {
                chosen.URLs().iter().filter_map(|url| url.to_file_path()).collect()
            } else {
                Vec::new()
            };
            commands.send(Command::ChooseFiles(chooser, files));
        });
        panel.beginSheetModalForWindow_completionHandler(&self.window, &done);
        *self.file_sheet.borrow_mut() = Some(panel);
    }

    fn close_file_chooser(&self) {
        // The borrow ends first, because this calls the block above.
        let panel = self.file_sheet.borrow_mut().take();
        if let Some(panel) = panel.filter(|panel| panel.sheetParent().is_some()) {
            self.window.endSheet_returnCode(&panel, NSModalResponseCancel);
        }
    }

    fn close(&self) {
        self.window.close();
    }
}

/// True if the key is one of our shortcuts.
fn handle_key(event: &NSEvent, commands: &Commands) -> bool {
    let flags = event.modifierFlags();
    let other = NSEventModifierFlags::Control | NSEventModifierFlags::Option;
    if event.r#type() != NSEventType::KeyDown
        || !flags.contains(NSEventModifierFlags::Command)
        || flags.intersects(other)
    {
        return false;
    }
    // With Command held, these are Latin letters on every keyboard layout.
    let key = event.characters().map(|c| c.to_string()).unwrap_or_default();
    match command_for(&key, flags.contains(NSEventModifierFlags::Shift)) {
        Some(command) => {
            commands.send(command);
            true
        }
        None => false,
    }
}

/// What tests need to use the window like a person and to read what it shows.
impl BrowserWindow {
    pub fn address_text(&self) -> String {
        self.toolbar.address.stringValue().to_string()
    }

    pub fn site_text(&self) -> String {
        self.toolbar.site_text()
    }

    pub fn message_text(&self) -> Option<String> {
        (!self.message.isHidden()).then(|| self.message.stringValue().to_string())
    }

    pub fn tab_titles(&self) -> Vec<String> {
        self.tab_strip.titles()
    }

    pub fn active_tab(&self) -> Option<usize> {
        self.shown.borrow().tabs.iter().position(|tab| tab.active)
    }

    pub fn active_page(&self) -> Option<PageId> {
        self.shown.borrow().tabs.iter().find(|tab| tab.active).map(|tab| tab.page)
    }

    pub fn click(&self, button: ToolbarButton) {
        self.toolbar.click(button);
    }

    pub fn click_tab(&self, index: usize) {
        self.tab_strip.click(index);
    }

    pub fn click_tab_close(&self, index: usize) {
        self.tab_strip.click_close(index);
    }

    pub fn toolbar(&self) -> &Toolbar {
        &self.toolbar
    }

    /// The area in which pages and their dialogs are drawn.
    pub fn page_area(&self) -> &NSView {
        &self.content
    }

    pub fn dialog(&self) -> &DialogPanel {
        &self.dialog
    }

    /// The window itself, to send key presses to.
    pub fn native(&self) -> &NSWindow {
        &self.window
    }

    pub fn is_typing_address(&self) -> bool {
        self.toolbar.address.currentEditor().is_some()
    }

    /// The page area and the toolbar area, in window coordinates.
    pub fn areas(&self) -> (objc2_foundation::NSRect, objc2_foundation::NSRect) {
        let area = |view: &NSView| view.convertRect_toView(view.bounds(), None);
        (area(&self.content), area(&self.toolbar.view))
    }

    /// A picture of the whole window. It can show a page, so keep it private.
    pub fn picture(&self) -> Option<Image> {
        window_to_png(&self.window)
    }

    /// What the open file sheet says.
    pub fn file_sheet(&self) -> Option<String> {
        let sheet = self.window.attachedSheet()?;
        let panel = sheet.downcast_ref::<NSOpenPanel>()?;
        Some(panel.message().to_string())
    }

    pub fn tab_contents_fit(&self) -> bool {
        self.tab_strip.contents_fit()
    }
}

/// Ends the program in the normal way, so that WebKit can finish its work.
pub fn quit(mtm: MainThreadMarker) {
    NSApplication::sharedApplication(mtm).terminate(None);
}
