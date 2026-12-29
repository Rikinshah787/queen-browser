// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The assistant next to the page: what the user asked, each step, the answers, and the
//! questions that need an OK.
//!
//! The page cannot draw here or press anything here. Its words are shown only as a quote, in
//! a box of their own.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSButton, NSColor, NSFont, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSScrollView, NSStackView, NSTextField, NSTextFieldBezelStyle,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSSize, NSString};
use queen_agent::rules::Question;
use queen_agent::task::{Decision, Line, User};
use queen_engine::PageId;
use queen_engine_webkit::native::{AddressField, after, click, color, on_action};

use super::{BrowserWindow, Stack, layout, palette};

/// A new question waits this long before it takes an answer, so that a click or an Enter that
/// was meant for something else does not count.
const BUTTON_DELAY: Duration = Duration::from_millis(500);

const HINT: &str = "Ask about this page, or give a small task. For example:\n\
    “What does this cost?”\n“Find the cheapest direct flight.”";
/// The hint, the line of what happens now, and the free space below them.
const EMPTY: usize = 3;
const PROMISE: &str = "Runs on this Mac. Nothing is sent to an AI company.";

enum Reply {
    Decision(Box<dyn FnOnce(Decision)>),
    Text(Box<dyn FnOnce(Option<String>)>),
}

/// An open question.
struct Card {
    frame: Retained<NSBox>,
    /// "Don't allow", "Allow", and perhaps "Allow on this site for this task". If the answer
    /// is a text, "Stop" and perhaps "Leave empty".
    buttons: Vec<Retained<NSButton>>,
    question: Question,
    reply: Reply,
}

pub struct AssistantPanel {
    pub view: Stack,
    /// Everything from top to bottom. The last two are always the line of `now` and an empty
    /// view that takes the space that is left.
    list: Stack,
    hint: Retained<NSTextField>,
    now: Retained<NSTextField>,
    now_line: Stack,
    field: Retained<AddressField>,
    button: Retained<NSButton>,
    card: RefCell<Option<Card>>,
    is_busy: Cell<bool>,
    /// The tab on screen is private.
    on_private_tab: Cell<bool>,
    /// The last task began on a private tab.
    is_private: Cell<bool>,
    /// What the list says about private tabs.
    private: RefCell<Vec<Retained<NSView>>>,
    on_ask: Box<dyn Fn(String)>,
    on_stop: Box<dyn Fn()>,
    me: Weak<Self>,
    mtm: MainThreadMarker,
}

impl AssistantPanel {
    pub fn new(
        on_ask: impl Fn(String) + 'static,
        on_stop: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> Rc<Self> {
        let hint = label(HINT, 13.0, &palette::quiet(), mtm);
        let now = label("", 12.0, &palette::quiet(), mtm);
        let now_line = with_sign(&label("…", 12.0, &palette::quiet(), mtm), &now, mtm);
        let list = layout::rows(&[&hint, &now_line, &NSView::new(mtm)], mtm);
        list.setSpacing(8.0);
        let scroll = scroll_view(&list, mtm);

        let field = AddressField::new(mtm);
        field.setBezelStyle(NSTextFieldBezelStyle::RoundedBezel);
        field.setUsesSingleLineMode(true);
        field.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        // Enter asks. Clicking elsewhere does not.
        if let Some(cell) = field.cell() {
            cell.setSendsActionOnEndEditing(false);
        }
        let button = NSButton::new(mtm);
        layout::width(&button, 64.0);
        let line = layout::row(&[&field, &button], 8.0, mtm);
        let promise = label(PROMISE, 11.0, &palette::quiet(), mtm);
        let bottom = layout::rows(&[&line, &promise], mtm);
        bottom.setSpacing(6.0);
        // All other space is for the list.
        bottom.setHuggingPriority_forOrientation(750.0, NSLayoutConstraintOrientation::Vertical);
        let view = layout::rows(&[&scroll, &bottom], mtm);
        view.setSpacing(8.0);

        let this = Rc::new_cyclic(|me: &Weak<Self>| Self {
            view,
            list,
            hint,
            now,
            now_line,
            field,
            button,
            card: RefCell::default(),
            is_busy: Cell::new(false),
            on_private_tab: Cell::default(),
            is_private: Cell::default(),
            private: RefCell::default(),
            on_ask: Box::new(on_ask),
            on_stop: Box::new(on_stop),
            me: me.clone(),
            mtm,
        });
        this.set_busy(false);
        let on = |f: fn(&Self)| {
            let me = this.me.clone();
            move || {
                if let Some(me) = me.upgrade() {
                    f(&me);
                }
            }
        };
        on_action(&this.field, on(Self::submit));
        this.field.on_cancel(on(|me| (me.on_stop)()));
        on_action(
            &this.button,
            on(|me| match me.is_busy.get() && !me.wants_text() {
                true => (me.on_stop)(),
                false => me.submit(),
            }),
        );
        this
    }

    /// Fills `area` with the panel.
    pub fn attach(&self, area: &NSView) {
        area.addSubview(&self.view);
        layout::fill(&self.view, area, 14.0, 12.0);
    }

    /// The window says which kind of tab is on screen, and when the last private one has gone.
    pub(super) fn show_tab(&self, is_private: bool, private_ended: bool) {
        let was_private = self.on_private_tab.replace(is_private);
        if private_ended {
            // The answer of a private task could still come.
            if self.is_private.get() && self.is_busy.get() {
                (self.on_stop)();
            }
            self.private.take().iter().for_each(|view| view.removeFromSuperview());
            // A text that was not sent yet goes too.
            if was_private {
                self.clear_field();
            }
            self.hint.setHidden(self.list.arrangedSubviews().len() > EMPTY);
        }
    }

    /// Puts the cursor in the field.
    pub fn focus(&self) {
        self.field.select_all();
    }

    fn submit(&self) {
        let text = self.field.stringValue().to_string().trim().to_owned();
        let is_answer = self.wants_text() && self.question().is_some();
        if text.is_empty() || (self.is_busy.get() && !is_answer) {
            // Return means no, also while the cursor is here.
            if text.is_empty() && !self.wants_text() && self.question().is_some() {
                self.decide(Decision::No);
            }
            return;
        }
        self.clear_field();
        if is_answer {
            return self.answer_with(text);
        }
        self.hint.setHidden(true);
        self.is_private.set(self.on_private_tab.get());
        let request = label(&text, 13.0, &NSColor::labelColor(), self.mtm);
        self.add(&boxed(&request, &palette::light(), None, self.mtm));
        self.set_busy(true);
        (self.on_ask)(text);
        self.focus();
    }

    fn clear_field(&self) {
        self.field.abortEditing();
        self.field.setStringValue(&NSString::new());
    }

    fn set_busy(&self, busy: bool) {
        self.is_busy.set(busy);
        self.now_line.setHidden(!busy);
        self.name_button();
    }

    /// The button says what it does now.
    fn name_button(&self) {
        let (title, hint) = match (self.wants_text(), self.is_busy.get()) {
            (true, _) => ("Answer", "Your answer"),
            (_, true) => ("Stop", "Question or task"),
            _ => ("Ask", "Question or task"),
        };
        self.button.setTitle(&NSString::from_str(title));
        self.field.set_hint(hint, &palette::quiet());
        self.field.setAccessibilityLabel(Some(&NSString::from_str(hint)));
        // White letters are easy to read on this red, day and night.
        let red = color(0xB8_1D27, 0xB8_1D27);
        self.button.setBezelColor((title != "Stop").then_some(&red));
    }

    /// Adds a view above the line of `now`.
    fn add(&self, view: &NSView) {
        self.insert(view, 2);
    }

    fn insert(&self, view: &NSView, places_from_end: usize) {
        let index = self.list.arrangedSubviews().len().saturating_sub(places_from_end);
        self.list.insertArrangedSubview_atIndex(view, index.cast_signed());
        if self.is_private.get() {
            self.private.borrow_mut().push(view.retain());
        }
        view.widthAnchor().constraintEqualToAnchor(&self.list.widthAnchor()).setActive(true);
        self.view.layoutSubtreeIfNeeded();
        view.scrollRectToVisible(view.bounds());
    }

    fn add_text(&self, text: &str, size: f64, color: &NSColor) {
        self.add(&label(text, size, color, self.mtm));
    }

    fn add_step(&self, sign: &str, text: &str) {
        let label = |text| label(text, 12.0, &palette::quiet(), self.mtm);
        self.add(&with_sign(&label(sign), &label(text), self.mtm));
    }

    /// Takes the open question away.
    fn take_card(&self) -> Option<Card> {
        let card = self.card.take()?;
        card.frame.removeFromSuperview();
        self.name_button();
        Some(card)
    }

    fn decide(&self, decision: Decision) {
        let Some(card) = self.take_card() else { return };
        let what = card.question.quote.lines().next().unwrap_or_default();
        let what = what.replacen(": ", " ", 1);
        let text = match (decision, &card.question.site) {
            (Decision::No, _) => format!("You did not allow: {what}"),
            (Decision::YesForSite, Some(site)) => format!("You allowed ordinary steps on {site}"),
            _ => format!("You allowed: {what}"),
        };
        self.add_step("", &text);
        if let Reply::Decision(reply) = card.reply {
            reply(decision);
        }
    }

    /// True if the open question wants a text and not a decision.
    fn wants_text(&self) -> bool {
        self.card.borrow().as_ref().is_some_and(|card| matches!(card.reply, Reply::Text(_)))
    }

    fn answer_with(&self, text: String) {
        let Some(card) = self.take_card() else { return };
        let line = match text.is_empty() {
            true => "You left this empty".to_owned(),
            false => format!("You answered: “{text}”"),
        };
        self.add_step("", &line);
        if let Reply::Text(reply) = card.reply {
            reply(Some(text));
        }
    }

    fn button(&self, title: &str, f: impl Fn(&Self) + 'static) -> Retained<NSButton> {
        let button = NSButton::new(self.mtm);
        button.setTitle(&NSString::from_str(title));
        button.setEnabled(false);
        let me = self.me.clone();
        on_action(&button, move || {
            if let Some(me) = me.upgrade() {
                f(&me);
            }
        });
        button
    }

    /// Shows a question. It takes an answer after a moment.
    fn show(&self, question: Question, buttons: Vec<Retained<NSButton>>, reply: Reply) {
        let mtm = self.mtm;
        let what = label(&question.what, 13.0, &NSColor::labelColor(), mtm);
        what.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        let quote = label(&question.quote, 13.0, &NSColor::labelColor(), mtm);
        // Only what is in this box is by the page. It comes with its own quote marks.
        let quote = boxed(&quote, &palette::light(), None, mtm);
        let why = label(question.why, 12.0, &palette::quiet(), mtm);
        let rows = layout::rows(&[&what, &quote, &why], mtm);
        rows.setSpacing(8.0);
        for buttons in buttons.chunks(2) {
            let row = layout::row(&[&NSView::new(mtm)], 8.0, mtm);
            for (i, button) in buttons.iter().enumerate() {
                row.insertArrangedSubview_atIndex(button, i.cast_signed());
            }
            rows.addArrangedSubview(&row);
        }
        let orange = palette::warning();
        let frame = boxed(&rows, &palette::raised(), Some(&orange), mtm);
        self.insert(&frame, 1);
        let later = buttons.clone();
        after(BUTTON_DELAY, move || later.iter().for_each(|button| button.setEnabled(true)));
        *self.card.borrow_mut() = Some(Card { frame, buttons, question, reply });
        self.name_button();
    }
}

impl User for AssistantPanel {
    fn tell(&self, line: Line) {
        // Whatever comes now, an open question is over.
        self.take_card();
        match line {
            Line::Now(text) => return self.now.setStringValue(&NSString::from_str(&text)),
            Line::Done(text) => return self.add_step("✓", &text),
            Line::Failed(text) => return self.add_step("✗", &text),
            Line::Answer { text, page } => {
                self.add_text(&text, 13.0, &NSColor::labelColor());
                self.add_text(&format!("From {page}"), 11.0, &palette::quiet());
            }
            Line::Stopped(text) => self.add_text(&text, 13.0, &NSColor::labelColor()),
        }
        self.set_busy(false);
    }

    fn ask(&self, question: Question, reply: Box<dyn FnOnce(Decision)>) {
        let button = |title, decision| self.button(title, move |me| me.decide(decision));
        let mut buttons = vec![button("Don't allow", Decision::No), button("Allow", Decision::Yes)];
        // Enter means no.
        buttons[0].setKeyEquivalent(&NSString::from_str("\r"));
        if question.site.is_some() {
            buttons.push(button("Allow on this site for this task", Decision::YesForSite));
        }
        self.show(question, buttons, Reply::Decision(reply));
    }

    fn ask_text(&self, field: String, required: bool, reply: Box<dyn FnOnce(Option<String>)>) {
        let question = Question {
            what: "What should I write here?".into(),
            quote: field,
            why: "Your request does not say it. Type it below.",
            site: None,
        };
        // What is in the field now was meant for something else.
        self.clear_field();
        let mut buttons = vec![self.button("Stop", |me| (me.on_stop)())];
        if !required {
            buttons.push(self.button("Leave empty", |me| me.answer_with(String::new())));
        }
        // The keyboard stays where the user is typing, unless that is here.
        let is_here =
            self.view.window().and_then(|window| window.firstResponder()).is_some_and(|first| {
                first.downcast_ref::<NSView>().is_some_and(|v| v.isDescendantOf(&self.view))
            });
        self.show(question, buttons, Reply::Text(reply));
        if is_here {
            self.focus();
        }
    }
}

fn label(text: &str, size: f64, color: &NSColor, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(size)));
    label.setTextColor(Some(color));
    label
}

/// A text with a small sign in front of it. A long text goes on below itself, and not below
/// the sign.
fn with_sign(sign: &NSView, text: &NSView, mtm: MainThreadMarker) -> Stack {
    layout::width(sign, 13.0);
    let line = layout::row(&[sign, text], 3.0, mtm);
    line.setAlignment(NSLayoutAttribute::Top);
    line
}

fn boxed(
    inner: &NSView,
    fill: &NSColor,
    border: Option<&NSColor>,
    mtm: MainThreadMarker,
) -> Retained<NSBox> {
    let frame = NSBox::new(mtm);
    frame.setBoxType(NSBoxType::Custom);
    frame.setFillColor(fill);
    frame.setBorderColor(border.unwrap_or(&NSColor::clearColor()));
    frame.setCornerRadius(8.0);
    frame.setContentViewMargins(NSSize::ZERO);
    frame.setContentView(Some(inner));
    layout::fill(inner, &frame, 10.0, 9.0);
    frame
}

/// Shows `list` from the top, and scrolls when it gets too long.
fn scroll_view(list: &NSView, mtm: MainThreadMarker) -> Retained<NSScrollView> {
    let scroll = NSScrollView::new(mtm);
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDocumentView(Some(list));
    let outer = scroll.contentView();
    list.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        list.leadingAnchor().constraintEqualToAnchor(&outer.leadingAnchor()),
        list.trailingAnchor().constraintEqualToAnchor(&outer.trailingAnchor()),
        list.topAnchor().constraintEqualToAnchor(&outer.topAnchor()),
        list.heightAnchor().constraintGreaterThanOrEqualToAnchor(&outer.heightAnchor()),
    ] {
        constraint.setActive(true);
    }
    scroll
}

fn field_in(view: &NSView) -> Option<Retained<NSView>> {
    let is_field =
        |view: &NSView| view.downcast_ref::<NSTextField>().is_some_and(|f| f.isEditable());
    view.subviews().iter().find_map(|view| match is_field(&view) {
        true => Some(view),
        false => field_in(&view),
    })
}

/// The texts of all labels that are not hidden. A sign and its text are one line.
fn read(view: &NSView, texts: &mut Vec<String>) {
    if view.isHidden() {
        return;
    }
    if let Some(label) = view.downcast_ref::<NSTextField>() {
        texts.push(label.stringValue().to_string());
    }
    // A stack has its own order.
    let stack = view.downcast_ref::<NSStackView>();
    let start = texts.len();
    for view in stack.map_or_else(|| view.subviews(), |stack| stack.arrangedSubviews()) {
        read(&view, texts);
    }
    let across = NSUserInterfaceLayoutOrientation::Horizontal;
    if texts.len() > start && stack.is_some_and(|stack| stack.orientation() == across) {
        let line = texts.split_off(start).join(" ");
        texts.push(line.trim().to_owned());
    }
}

impl BrowserWindow {
    /// Puts the cursor into the field of the panel, when its place has just been opened.
    pub(super) fn focus_assistant(&self) {
        if let Some(field) = field_in(&self.assistant) {
            self.window.makeFirstResponder(Some(&field));
        }
    }

    /// All open pages. The one on screen comes first.
    pub fn pages(&self) -> Vec<PageId> {
        let shown = self.shown.borrow();
        let (front, rest): (Vec<_>, Vec<_>) = shown.tabs.iter().partition(|tab| tab.active);
        front.iter().chain(&rest).map(|tab| tab.page).collect()
    }

    /// This page and the tabs that it has opened, also through others. The one on screen
    /// comes first. A tab that the user opens is not among them.
    pub fn pages_of(&self, root: PageId) -> Vec<PageId> {
        let mut family = vec![root];
        let shown = self.shown.borrow();
        // A tab can stand before its opener, so one round is not enough.
        for _ in 0..shown.tabs.len() {
            for tab in &shown.tabs {
                if tab.opener.is_some_and(|opener| family.contains(&opener))
                    && !family.contains(&tab.page)
                {
                    family.push(tab.page);
                }
            }
        }
        drop(shown);
        let mut pages = self.pages();
        pages.retain(|page| family.contains(page));
        pages
    }
}

/// What tests need to use the panel like a person and to read what it shows.
impl AssistantPanel {
    /// Types a text into the field and presses the button.
    pub fn type_and_ask(&self, text: &str) {
        self.field.setStringValue(&NSString::from_str(text));
        click(&self.button);
    }

    /// What stands in the field.
    pub fn typed(&self) -> String {
        self.field.stringValue().to_string()
    }

    pub fn click_stop(&self) {
        if self.is_busy.get() {
            click(&self.button);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.is_busy.get()
    }

    /// Everything that the list says, from top to bottom.
    pub fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        read(&self.list, &mut texts);
        texts
    }

    /// The question on screen, once its buttons work.
    pub fn question(&self) -> Option<Question> {
        let card = self.card.borrow();
        card.as_ref().filter(|card| card.buttons[0].isEnabled()).map(|card| card.question.clone())
    }

    /// Presses a button of the question.
    pub fn answer(&self, decision: Decision) {
        let place = match decision {
            Decision::No => 0,
            Decision::Yes => 1,
            Decision::YesForSite => 2,
        };
        // The borrow ends first, because the button leads back here.
        let button = self.card.borrow().as_ref().and_then(|c| c.buttons.get(place).cloned());
        if let Some(button) = button {
            click(&button);
        }
    }
}
