// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The native window. It only draws a `ViewModel` and sends `Command`s.
//!
//! The toolbar is made of AppKit views next to the page, not of web content.
//! Pages are drawn in their own area, which cuts off anything outside it, so a
//! page cannot draw over the toolbar or call it.

mod assistant;
mod dialog;
mod find_bar;
mod full_screen;
mod layout;
mod menu;
mod message;
mod palette;
pub mod receipt;
mod shield;
mod start;
mod suggestions;
mod tab_strip;
mod toolbar;

use std::cell::{OnceCell, RefCell};
use std::path::Path;
use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSAutoresizingMaskOptions, NSBox, NSEvent,
    NSEventModifierFlags, NSEventType, NSModalResponseCancel, NSModalResponseOK, NSOpenPanel,
    NSPasteboard, NSScreen, NSStackView, NSTitlebarSeparatorStyle, NSToolbar, NSView, NSWindow,
    NSWindowButton, NSWindowOrderingMode, NSWindowStyleMask, NSWindowTitleVisibility,
    NSWindowToolbarStyle, NSWorkspace,
};
use objc2_foundation::{NSArray, NSRect, NSSize, NSString, NSURL};
use queen_engine::{FileChooserId, Image, PageId};
use queen_engine_webkit::WebKitEngine;
use queen_engine_webkit::native::{ShellWindow, copy_picture, image_of_dots, window_to_png};

use crate::brand;
use crate::shell::{Command, Shell, ViewModel, Window};
use crate::shortcuts::{command_for, command_for_control};
use dialog::DialogPanel;
use find_bar::FindBar;
use full_screen::FullScreenSign;
use message::MessageBar;
use shield::ShieldPanel;
use start::StartView;
use suggestions::SuggestionList;
use tab_strip::TabStrip;

pub use assistant::AssistantPanel;
pub use menu::install as install_menu;
pub use toolbar::{Toolbar, ToolbarButton};

const ASSISTANT_WIDTH: f64 = 340.0;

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
    message: MessageBar,
    /// Between our own controls and the page.
    line: Retained<NSBox>,
    /// Holds the page views and what lies over them. Nothing outside it is drawn.
    content: Retained<NSView>,
    start: StartView,
    find: FindBar,
    shield: ShieldPanel,
    dialog: DialogPanel,
    suggestions: SuggestionList,
    sign: FullScreenSign,
    /// The place for the assistant, with the line at its left.
    side: Stack,
    assistant: Retained<NSView>,
    panel: RefCell<Option<Rc<AssistantPanel>>>,
    shown: RefCell<ViewModel>,
    file_sheet: RefCell<Option<Retained<NSOpenPanel>>>,
    /// The one of the user. A test puts its own here, and so it changes nothing.
    pub clipboard: OnceCell<Retained<NSPasteboard>>,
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
        let on_key = move |event: &NSEvent| handle_key(event, &shortcuts);
        let style = NSWindowStyleMask::FullSizeContentView;
        let window = ShellWindow::with_style(style, size, on_key, on_close, mtm);
        window.setTitle(&NSString::from_str(brand::DISPLAY_NAME));
        window.setMinSize(NSSize::new(480.0, 320.0));
        // macOS would otherwise save the window, with page titles, to disk.
        window.setRestorable(false);
        let (left, title_bar, empty) = hide_title_bar(&window, mtm);
        // The size is that of the whole window, title bar included.
        window.setFrame_display(NSRect::new(window.frame().origin, size), false);
        window.center();

        let tab_strip = TabStrip::new(commands.clone(), left, title_bar, mtm);
        // On a full screen, macOS would show the empty toolbar over the tabs, and there are no
        // buttons at the left.
        let tabs = tab_strip.view.clone();
        window.on_full_screen(move |full| {
            empty.setVisible(!full);
            tab_strip::set_left(&tabs, if full { 10.0 } else { left });
        });
        let toolbar = Toolbar::new(&commands, mtm);
        let message = MessageBar::new(&commands, mtm);
        let line = layout::line(mtm);
        layout::height(&line, 1.0);

        let content = NSView::new(mtm);
        content.setClipsToBounds(true);
        layout::hug(&content, 1.0);
        let start = StartView::new(&commands, mtm);
        content.addSubview(&start.view);
        layout::fill(&start.view, &content, 0.0, 0.0);
        let find = FindBar::new(&content, &commands, mtm);
        let shield = ShieldPanel::new(&content, &commands, mtm);
        let dialog = DialogPanel::new(&commands, mtm);
        dialog.attach(&content);

        let assistant = NSView::new(mtm);
        layout::width(&assistant, ASSISTANT_WIDTH);
        let edge = layout::line(mtm);
        layout::width(&edge, 1.0);
        let side = layout::columns(&[&edge, &assistant], mtm);
        side.setHidden(true);
        let body = layout::columns(&[&content, &side], mtm);

        let rows: [&NSView; 5] = [&tab_strip.view, &toolbar.view, &message.view, &line, &body];
        let rows = layout::rows(&rows, mtm);
        let root = NSView::new(mtm);
        root.addSubview(&rows);
        layout::fill(&rows, &root, 0.0, 0.0);
        let suggestions = SuggestionList::new(&root, toolbar.pill(), &commands, mtm);
        window.setContentView(Some(&root));
        let this = Rc::new(Self {
            window,
            engine,
            tab_strip,
            toolbar,
            message,
            line,
            content,
            start,
            find,
            shield,
            dialog,
            suggestions,
            sign: FullScreenSign::new(mtm),
            side,
            assistant,
            panel: RefCell::default(),
            shown: RefCell::default(),
            file_sheet: RefCell::default(),
            clipboard: OnceCell::new(),
            commands,
            mtm,
        });
        let weak = Rc::downgrade(&this);
        this.engine.allow_full_screen(move |page| {
            if let Some(window) = weak.upgrade() {
                window.full_screen_changed(page);
            }
        });
        this
    }

    /// Puts the window where it was the last time. From now on, macOS keeps its size and its
    /// place in the preferences of the app.
    pub fn remember_place(&self) {
        let name = NSString::from_str("window");
        self.window.setFrameUsingName(&name);
        self.window.setFrameAutosaveName(&name);
        self.put_on_a_screen();
    }

    /// The screen where the window was can be gone.
    pub fn put_on_a_screen(&self) {
        let screens = NSScreen::screens(self.mtm);
        let screens: Vec<_> = screens.iter().map(|screen| screen.visibleFrame()).collect();
        self.window.setFrame_display(layout::on_a_screen(self.window.frame(), &screens), false);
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

    /// The place for the assistant. `Command::ToggleAssistant` opens and closes it.
    pub fn assistant_area(&self) -> &NSView {
        &self.assistant
    }

    pub fn set_assistant(&self, panel: &Rc<AssistantPanel>) {
        panel.attach(&self.assistant);
        *self.panel.borrow_mut() = Some(panel.clone());
    }
}

/// Makes room for the tabs where the title bar was. Returns the space that the three
/// buttons of the window need at the left, the height of the title bar, and the toolbar.
fn hide_title_bar(window: &NSWindow, mtm: MainThreadMarker) -> (f64, f64, Retained<NSToolbar>) {
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
    window.setBackgroundColor(Some(&palette::ground()));
    // An empty toolbar makes the title bar as high as a row of tabs, and puts the buttons of
    // the window in its middle.
    let empty = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &NSString::from_str("tabs"));
    window.setToolbar(Some(&empty));
    window.setToolbarStyle(NSWindowToolbarStyle::UnifiedCompact);

    let below = window.contentLayoutRect();
    let height = window.frame().size.height - below.origin.y - below.size.height;
    let last = window.standardWindowButton(NSWindowButton::ZoomButton);
    let right = last.map_or(68.0, |button| {
        let place = button.convertRect_toView(button.bounds(), None);
        place.origin.x + place.size.width
    });
    (right + 14.0, height.max(38.0), empty)
}

impl Window for BrowserWindow {
    fn show(&self, view: &ViewModel) {
        // The borrow ends at once, because AppKit can call us back during the rest.
        let before = self.shown.replace(view.clone());
        // A question needs the user, and so does what the user has just opened.
        let opened = |what: fn(&ViewModel) -> bool| what(view) && !what(&before);
        let asks = view.dialog.is_some()
            || opened(|view| view.shield)
            || opened(|view| view.assistant)
            || opened(|view| view.find.is_some());
        self.leave_full_screen(|tab| asks || !tab.active);
        self.tab_strip.show(&view.tabs);
        self.toolbar.show(view, &before);
        self.message.show(view.message.as_ref());
        self.line.setHidden(view.start);
        for tab in &view.tabs {
            if let Ok(page) = self.engine.view(tab.page) {
                page.setHidden(!tab.active);
            }
        }
        self.start.show(view, &before);
        self.suggestions.show(view.suggestions.as_ref().filter(|_| !view.start));
        self.find.show(view.find.as_ref());
        self.shield.show(view);
        self.dialog.show(view.dialog.as_ref());
        if let Some(page) = view.tabs.iter().find(|tab| tab.active).map(|tab| tab.page) {
            self.share_keyboard(page, before.dialog.is_some());
        }
        self.side.setHidden(!view.assistant);
        if let Some(panel) = &*self.panel.borrow() {
            let has_private = |view: &ViewModel| view.tabs.iter().any(|tab| tab.private);
            panel.show_tab(view.private, has_private(&before) && !has_private(view));
        }
        if view.assistant && !before.assistant {
            self.focus_assistant();
        }
        if view.bookmarks != before.bookmarks {
            menu::show_bookmarks(&view.bookmarks, &self.commands, self.mtm);
        }
        if view.recent != before.recent {
            menu::show_history(&view.recent, &self.commands, self.mtm);
        }
    }

    fn show_icon(&self, host: &str, dots: &[u8]) {
        let Some(icon) = image_of_dots(dots) else { return };
        palette::keep_icon(host, icon);
        self.tab_strip.draw_icons();
        let bookmarks = self.shown.borrow().bookmarks.clone();
        if bookmarks.iter().any(|entry| entry.address.host().as_deref() == Some(host)) {
            self.start.show_bookmarks(&bookmarks);
        }
    }

    fn page_opened(&self, page: PageId) {
        let Ok(view) = self.engine.view(page) else { return };
        view.setFrame(self.content.bounds());
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // Below everything else in the page area, so that our own panels stay on top.
        self.content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
    }

    fn page_closing(&self, page: PageId) {
        self.engine.leave_full_screen(page);
        if let Ok(view) = self.engine.view(page) {
            view.removeFromSuperview();
        }
    }

    fn focus_address(&self) {
        self.leave_full_screen(|_| true);
        if self.start.is_open() {
            self.start.field.select_all();
        } else {
            self.toolbar.address().select_all();
        }
    }

    fn focus_find(&self) {
        self.find.field.select_all();
    }

    fn focus_page(&self, page: PageId) {
        if self.dialog.is_open() {
            self.dialog.take_keyboard();
        } else if let Ok(view) = self.engine.view(page) {
            self.window.makeFirstResponder(Some(&view));
        }
    }

    fn show_file(&self, file: &Path) {
        if let Some(file) = NSURL::from_file_path(file) {
            let files = NSArray::from_retained_slice(&[file]);
            NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&files);
        }
    }

    fn copy_blocked(&self, site: &str, trackers: &[String]) -> bool {
        let clipboard = self.clipboard.get_or_init(NSPasteboard::generalPasteboard);
        let picture = receipt::picture(site, trackers, self.mtm);
        picture.is_some_and(|picture| copy_picture(&picture, clipboard))
    }

    fn ask_to_clear_history(&self) {
        self.leave_full_screen(|_| true);
        let alert = NSAlert::new(self.mtm);
        alert.setMessageText(&NSString::from_str("Clear the whole history?"));
        let details = "The list of pages that you have visited is deleted from this Mac. \
            Bookmarks and logins stay.";
        alert.setInformativeText(&NSString::from_str(details));
        alert.addButtonWithTitle(&NSString::from_str("Clear History"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        let commands = self.commands.clone();
        let done = block2::RcBlock::new(move |response| {
            if response == NSAlertFirstButtonReturn {
                commands.send(Command::ClearHistory);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(&self.window, Some(&done));
    }

    fn choose_files(&self, chooser: FileChooserId, site: &str, multiple: bool, directories: bool) {
        self.leave_full_screen(|_| true);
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
    if event.r#type() != NSEventType::KeyDown {
        return false;
    }
    let flags = event.modifierFlags();
    let with = |flag| flags.contains(flag);
    // With Command held, these are Latin letters on every keyboard layout.
    let key = event.characters().map(|c| c.to_string()).unwrap_or_default();
    let (command, control) = (NSEventModifierFlags::Command, NSEventModifierFlags::Control);
    let command = match (with(command), with(control), with(NSEventModifierFlags::Option)) {
        (true, false, false) => command_for(&key, with(NSEventModifierFlags::Shift)),
        (false, true, false) => command_for_control(&key),
        _ => None,
    };
    let ours = command.is_some();
    if let Some(command) = command {
        commands.send(command);
    }
    ours
}

impl BrowserWindow {
    /// A question of the page takes the keyboard from the page, and gives it back at the end.
    /// It never takes it from another place, because the user could be typing a secret there.
    fn share_keyboard(&self, page: PageId, was_asking: bool) {
        let (Some(first), Ok(view)) = (self.window.firstResponder(), self.engine.view(page)) else {
            return;
        };
        let is_in = |area: &NSView| {
            first.downcast_ref::<NSView>().is_some_and(|first| first.isDescendantOf(area))
        };
        let is_nowhere = first.downcast_ref::<NSWindow>().is_some();
        let is_asking = self.dialog.is_open();
        if (is_asking && is_in(&view))
            || (was_asking && !is_asking && (is_nowhere || is_in(self.dialog.panel())))
        {
            self.focus_page(page);
        }
    }
}

/// What tests need to use the window like a person and to read what it shows.
impl BrowserWindow {
    /// The last thing that the shell gave it to show.
    pub fn shown(&self) -> ViewModel {
        self.shown.borrow().clone()
    }

    /// The text in the address bar, or in the large field of the start view.
    pub fn address_text(&self) -> String {
        let start = self.start.is_open();
        let field = if start { &self.start.field } else { self.toolbar.address() };
        field.stringValue().to_string()
    }

    pub fn site_text(&self) -> String {
        self.toolbar.site_text()
    }

    pub fn message_text(&self) -> Option<String> {
        self.message.text()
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

    pub fn tab_strip(&self) -> &TabStrip {
        &self.tab_strip
    }

    pub fn message_bar(&self) -> &MessageBar {
        &self.message
    }

    pub fn start_view(&self) -> &StartView {
        &self.start
    }

    pub fn find_bar(&self) -> &FindBar {
        &self.find
    }

    /// The list under the field in which the user types.
    pub fn suggestions(&self) -> &SuggestionList {
        if self.start.is_open() { &self.start.suggestions } else { &self.suggestions }
    }

    pub fn shield(&self) -> &ShieldPanel {
        &self.shield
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
        let fields = [self.toolbar.address(), &*self.start.field];
        fields.iter().any(|field| field.currentEditor().is_some())
    }

    /// The page area and the toolbar area, in window coordinates.
    pub fn areas(&self) -> (NSRect, NSRect) {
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
