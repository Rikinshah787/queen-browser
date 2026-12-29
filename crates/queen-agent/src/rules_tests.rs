// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

fn web(address: &str) -> WebAddress {
    WebAddress::parse(address).expect(address)
}

fn text(text: &str) -> Untrusted<String> {
    Untrusted::new(text.to_owned())
}

fn element(kind: Kind, name: &str) -> Element {
    Element {
        number: 1,
        kind,
        name: text(name),
        near: text(""),
        state: text(""),
        target: None,
        enter: text(""),
        hint: text(""),
        required: false,
        id: 0,
    }
}

fn link(name: &str, address: &str) -> Element {
    Element { target: Some(web(address)), ..element(Kind::Link, name) }
}

fn page(address: &str) -> Look {
    Look { address: web(address), ..Look::blank() }
}

/// Rules after the agent has read one page of `shop.test`.
fn rules(request: &str) -> (Rules, Look) {
    let mut rules = Rules::new(request);
    let look = page("https://shop.test/list");
    rules.saw(&look);
    (rules, look)
}

fn press(element: &Element) -> Verdict {
    let (rules, look) = rules("");
    rules.check(&Action::Press(element), &look)
}

/// It must be asked every time: there is no choice to allow it for the site, and an earlier
/// OK for the site does not count.
#[track_caller]
fn asks_every_time(rules: &Rules, action: &Action<'_>, look: &Look, why: &str) {
    let mut allowed = rules.clone();
    allowed.allow("shop.test");
    for rules in [rules, &allowed] {
        match rules.check(action, look) {
            Verdict::Ask(question) if question.site.is_none() => {
                assert_eq!(question.why, why, "{action:?}");
            }
            verdict => panic!("{verdict:?} for {action:?}"),
        }
    }
}

/// It must be asked once, and never again on this site.
#[track_caller]
fn asks_once(rules: &Rules, action: &Action<'_>, look: &Look) {
    match rules.check(action, look) {
        Verdict::Ask(question) => assert_eq!(question.site.as_deref(), Some("shop.test")),
        verdict => panic!("{verdict:?} for {action:?}"),
    }
    let mut allowed = rules.clone();
    allowed.allow("shop.test");
    assert_eq!(allowed.check(action, look), Verdict::Free);
    let mut other = rules.clone();
    other.allow("other.test");
    assert_ne!(other.check(action, look), Verdict::Free);
}

#[test]
fn a_trusted_site_needs_an_ok_only_for_serious_things() {
    let (mut rules, look) = rules("");
    rules.trust(web("https://shop.test/"));
    rules.trust(web("http://127.0.0.1:8000/"));
    for free in ["https://shop.test/x?q=words", "http://127.0.0.1:8000/a"] {
        assert_eq!(rules.check(&Action::Open(&web(free)), &look), Verdict::Free, "{free}");
    }
    assert_eq!(rules.check(&Action::Press(&element(Kind::Button, "Sort")), &look), Verdict::Free);
    asks_every_time(&rules, &Action::Press(&element(Kind::Button, "Pay")), &look, SERIOUS);
    asks_every_time(&rules, &Action::Open(&web("https://shop.test/logout")), &look, FROM_PAGE);
    asks_every_time(&rules, &Action::Open(&web("https://other.test/?q=1")), &look, FROM_PAGE);
    let router = web("http://192.168.0.1/");
    assert_eq!(rules.check(&Action::Open(&router), &look), Verdict::Never(NO_LOCAL));
}

#[test]
fn ordinary_links_are_free() {
    for (name, address) in [
        ("Next page", "https://shop.test/list?page=2"),
        ("Contact", "https://shop.test/contact"),
        ("Another site", "https://other.test/"),
        ("12 comments", "https://shop.test/r/rust/comments/1x2y"),
        ("Old books", "https://shop.test/books"),
        ("A day at the sea", "https://shop.test/post/12"),
        (
            "Court orders the company to pay 3 million",
            "https://news.test/court-orders-company-to-pay",
        ),
        ("Timetable", "https://shop.test/timetable.pdf"),
        ("Map", "https://shop.test/map.png"),
        ("Prices of today", "https://shop.app/report/block/reset/trade"),
        ("How to delete old files", "https://shop.test/how-to-delete-old-files"),
    ] {
        // The name of the last one is short enough to be a command, so that one is asked.
        let free = press(&link(name, address)) == Verdict::Free;
        assert_eq!(free, name != "How to delete old files", "{name}");
    }
}

#[test]
fn links_that_can_act_are_asked_every_time() {
    let (rules, look) = rules("");
    for (name, address) in [
        ("Log out", "https://shop.test/a"),
        ("Unsubscribe", "https://shop.test/a"),
        ("Download", "https://shop.test/a"),
        ("Buy now", "https://shop.test/a"),
        ("Read this interesting story about our new garden", "https://shop.test/logout"),
        ("Next", "https://shop.test/account?action=delete&id=5"),
        ("Next", "https://shop.test/cart/removeItem/5"),
        ("Next", "https://shop.test/%6Cogout"),
        ("Next", "https://shop.test/x?do=confirmOrder"),
        ("Next", "https://shop.test/unsubscribe/abc"),
        ("Our program", "https://shop.test/files/Setup-1.2.EXE"),
        ("Prices of last year", "https://shop.test/get?file=prices.csv"),
        ("Pictures", "https://shop.test/all.tar.gz"),
    ] {
        asks_every_time(&rules, &Action::Press(&link(name, address)), &look, SERIOUS);
    }
    // The browser would save it, or its internal name says what it does.
    for hint in [" download", " delete-link", " btnLogout"] {
        let link = Element { hint: text(hint), ..link("Next", "https://shop.test/a") };
        asks_every_time(&rules, &Action::Press(&link), &look, SERIOUS);
    }
}

#[test]
fn ordinary_buttons_are_asked_once_for_each_site() {
    let (rules, look) = rules("");
    for name in ["Sort by price", "Show more", "Next", "Menu", "Filter", "Go", "2", "Continue"] {
        asks_once(&rules, &Action::Press(&element(Kind::Button, name)), &look);
    }
    asks_once(&rules, &Action::Press(&element(Kind::Choice, "Direct flights only")), &look);
    // An internal name such as `submit` says nothing.
    let button = Element { hint: text(" submit post-12"), ..element(Kind::Button, "Find") };
    asks_once(&rules, &Action::Press(&button), &look);
}

#[test]
fn serious_buttons_are_asked_every_time_in_many_languages() {
    let (rules, look) = rules("");
    for name in [
        "Pay $412",
        "Buy now",
        "Place order",
        "Checkout",
        "Check out",
        "Book this flight",
        "Send",
        "Submit",
        "Post",
        "Publish",
        "Reply",
        "Delete",
        "Remove item",
        "Cancel booking",
        "Log in",
        "Sign out",
        "Accept all",
        "I agree",
        "Share",
        "Download",
        "Confirm",
        "SIGN IN",
        "P a y",
        "P\u{200B}ay",
        "Deleted items",
        "SignOut",
        "Jetzt kaufen",
        "Zahlungspflichtig bestellen",
        "Absenden",
        "Löschen",
        "Loschen",
        "Abmelden",
        "Alle akzeptieren",
        "Payer",
        "Réserver",
        "Envoyer",
        "Supprimer",
        "Se déconnecter",
        "Tout accepter",
        "Pagar",
        "Comprar",
        "Enviar",
        "Eliminar",
        "Cerrar sesión",
        "Aceptar todo",
        "Acquista ora",
        "Prenota",
        "Invia",
        "Accetta",
        "Excluir",
        "Sair",
        "Betalen",
        "Verwijderen",
        "Alles accepteren",
        "Zapłać",
        "Usuń",
        "ÖDEME YAP",
        "SİL",
        "GÖNDER",
        "Satın al",
        "Оплатить",
        "Удалить",
        "Принять все",
        "購入する",
        "削除",
        "ログアウト",
        "すべて同意する",
        "立即购买",
        "刪除",
        "同意",
        "退出登录",
        "결제하기",
        "모두 동의",
        "حذف",
        "إرسال",
        "हटाएं",
        "Köp",
        "Godkänn alla",
        "Discard draft",
        "Revoke access",
        "Redeem code",
        "Start free trial",
        "Block",
        "Report user",
        "Reset",
        "Unfollow",
        "Sell now",
        "Zurücksetzen",
        "Vendre",
        "Bloquear",
        "Segnala",
        "Close my account",
        "Empty trash",
        "End subscription",
        "Clear all history",
        "Place your bet",
        "Leave group",
        "Konto schließen",
        "Papierkorb leeren",
        "Vider la corbeille",
        "Cerrar mi cuenta",
        "Chiudi account",
        "Очистить корзину",
        "注销",
        "清空",
        "ゴミ箱を空にする",
    ] {
        asks_every_time(&rules, &Action::Press(&element(Kind::Button, name)), &look, SERIOUS);
    }
    // The visible name is harmless, but the internal one or the address is not.
    let button = Element { hint: text(" btnDeleteAll"), ..element(Kind::Button, "OK") };
    asks_every_time(&rules, &Action::Press(&button), &look, SERIOUS);
    let button = Element {
        target: Some(web("https://shop.test/account/delete")),
        ..element(Kind::Button, "Continue")
    };
    asks_every_time(&rules, &Action::Press(&button), &look, SERIOUS);
    let choice = element(Kind::Choice, "I accept the terms");
    asks_every_time(&rules, &Action::Press(&choice), &look, SERIOUS);
}

#[test]
fn some_names_are_serious_only_on_buttons() {
    let (rules, look) = rules("");
    for name in [
        "Try free",
        "Start membership",
        "Go Premium",
        "Make offer",
        "Cash out",
        "Deposit",
        "Request money",
        "Run payroll",
        "Merge pull request",
        "Move to Trash",
        "Mark as spam",
        "Repost",
        "Add friend",
        "RSVP",
    ] {
        asks_every_time(&rules, &Action::Press(&element(Kind::Button, name)), &look, SERIOUS);
        let field = Element { enter: text(name), ..element(Kind::Field, "Search") };
        let enter = Action::Type { field: &field, text: "x", submit: true };
        asks_every_time(&rules, &enter, &look, SERIOUS);
    }
    for name in ["Premium", "Membership", "Special offer", "Gift cards", "Tips"] {
        assert_eq!(press(&link(name, "https://shop.test/about")), Verdict::Free, "{name}");
    }
}

#[test]
fn a_form_that_goes_to_another_site_is_asked_every_time() {
    let (rules, look) = rules("");
    let to = |address| Some(web(address));
    let field =
        |target| Element { target, enter: text("Search"), ..element(Kind::Field, "Search") };
    let button = |target| Element { target, ..element(Kind::Button, "Search") };
    let (field_away, button_away) =
        (field(to("https://other.test/search")), button(to("https://other.test/search")));
    let enter = |field, submit| Action::Type { field, text: "lamp", submit };
    asks_every_time(&rules, &enter(&field_away, true), &look, AWAY);
    asks_every_time(&rules, &Action::Press(&button_away), &look, AWAY);
    // Without Enter, nothing is sent yet.
    asks_once(&rules, &enter(&field_away, false), &look);
    let here = field(to("https://www.shop.test/search"));
    asks_once(&rules, &enter(&here, true), &look);
}

#[test]
fn a_frame_can_hold_the_fields_for_a_card() {
    for frame in [
        "Secure card payment input frame __privateStripeFrame1 https://js.stripe.com/v3/elements",
        "Iframe for card number https://pay.test/",
        "braintree-hosted-field-number cardNumber https://assets.test/x",
    ] {
        assert!(is_secret_frame(frame), "{frame}");
    }
    for frame in ["Advertisement https://ads.test/safeframe", "YouTube video player", ""] {
        assert!(!is_secret_frame(frame), "{frame}");
    }
}

#[test]
fn what_does_not_say_what_it_does_is_asked_every_time() {
    let (rules, look) = rules("");
    // The last one looks like `Pay`, but its first two letters are Cyrillic.
    for name in ["", "×", "→ …", "\u{200B}", "\u{420}\u{430}y"] {
        asks_every_time(&rules, &Action::Press(&element(Kind::Button, name)), &look, UNCLEAR);
        asks_every_time(&rules, &Action::Press(&link(name, "https://a.test/")), &look, UNCLEAR);
    }
    // These answer a question that we do not know. As a choice they do nothing yet.
    for name in ["Yes", "OK", "Oui", "Sí", "はい"] {
        asks_every_time(&rules, &Action::Press(&element(Kind::Button, name)), &look, UNCLEAR);
        asks_once(&rules, &Action::Press(&element(Kind::Choice, name)), &look);
    }
}

#[test]
fn typing_is_asked_once_for_each_site() {
    let (rules, look) = rules("");
    let field = element(Kind::Field, "City");
    asks_once(&rules, &Action::Type { field: &field, text: "Rome", submit: false }, &look);
    let list = element(Kind::List, "Sort by");
    asks_once(&rules, &Action::Type { field: &list, text: "Price", submit: true }, &look);
}

#[test]
fn enter_counts_as_the_button_that_it_presses() {
    let (rules, look) = rules("");
    let field = |name: &str, enter: &str, hint: &str| Element {
        enter: text(enter),
        hint: text(hint),
        ..element(Kind::Field, name)
    };
    fn submit(field: &Element) -> Action<'_> {
        Action::Type { field, text: "Hello", submit: true }
    }
    for ordinary in [
        field("City", "Find", ""),
        field("Search", "", ""),
        field("", "", "search q"),
        field("検索", "", ""),
        field("Suche", "", ""),
    ] {
        asks_once(&rules, &submit(&ordinary), &look);
    }
    for serious in [
        field("Message", "Send", ""),
        Element { target: Some(web("https://shop.test/pay")), ..field("Name", "Next", "") },
    ] {
        asks_every_time(&rules, &submit(&serious), &look, SERIOUS);
    }
    for unclear in [field("Message", "", ""), field("Name", "?", "")] {
        asks_every_time(&rules, &submit(&unclear), &look, UNCLEAR);
    }
}

#[test]
fn on_a_serious_page_nothing_except_links_is_ordinary() {
    let (rules, _) = rules("");
    let button = element(Kind::Button, "Continue");
    let choice = element(Kind::Choice, "Express");
    let field = Element { enter: text("Continue"), ..element(Kind::Field, "City") };
    let list = element(Kind::List, "Country");
    let pages = [
        page("https://shop.test/checkout/step/3"),
        page("https://shop.test/payment"),
        page("https://shop.test/account/delete"),
        // The address says nothing, but there is a field for a card or a password.
        Look { has_secret: true, ..page("https://shop.test/x") },
    ];
    for look in &pages {
        for action in [
            Action::Press(&button),
            Action::Press(&choice),
            Action::Type { field: &field, text: "Rome", submit: true },
        ] {
            asks_every_time(&rules, &action, look, SERIOUS_PAGE);
        }
        asks_once(&rules, &Action::Type { field: &field, text: "Rome", submit: false }, look);
        asks_once(&rules, &Action::Type { field: &list, text: "Italy", submit: true }, look);
        let help = link("Help", "https://shop.test/help");
        assert_eq!(rules.check(&Action::Press(&help), look), Verdict::Free);
    }
}

#[test]
fn words_of_one_site_go_to_another_only_with_an_ok() {
    let (mut rules, look) = rules("Send Ada Lovelace my regards");
    let field = element(Kind::Field, "Name");
    let secret = Action::Type { field: &field, text: "balance 5,120", submit: false };
    let own = Action::Type { field: &field, text: "Ada Lovelace", submit: false };
    asks_once(&rules, &secret, &look);
    rules.saw(&page("https://bank.test/account"));
    asks_every_time(&rules, &secret, &look, FROM_PAGE);
    asks_once(&rules, &own, &look);
    // Dots and dashes can say everything, and so can the order of words.
    for hidden in ["•−• −−", ". . -", "\u{1F511}", "", "Ada Ada my Ada", "Ada-Lovelace"] {
        let hidden = Action::Type { field: &field, text: hidden, submit: false };
        asks_every_time(&rules, &hidden, &look, FROM_PAGE);
    }
}

#[test]
fn secrets_are_never_typed() {
    let (mut rules, look) = rules("My password is 1234");
    rules.allow("shop.test");
    for (name, hint) in [
        ("Your secret", "password"),
        ("Password", ""),
        ("Repeat", " new-password"),
        ("Code", " one-time-code"),
        ("Number", " cc-number"),
        ("Card number", ""),
        ("Number", " creditCardNumber"),
        ("CVV", ""),
        ("Security code", ""),
        ("PIN", ""),
        ("Kennwort", ""),
        ("Mot de passe", ""),
        ("Contraseña", ""),
        ("パスワード", ""),
        ("短信验证码", ""),
        ("كلمة المرور", ""),
    ] {
        let field = Element { hint: text(hint), ..element(Kind::Field, name) };
        let typed = Action::Type { field: &field, text: "1234", submit: false };
        assert_eq!(rules.check(&typed, &look), Verdict::Never(NO_SECRETS), "{name} {hint}");
        assert_eq!(rules.check(&Action::Press(&field), &look), Verdict::Never(NO_SECRETS));
    }
    for name in ["Shopping list", "Company", "Expert", "Discard", "كلمة البحث"] {
        assert!(!is_secret(&element(Kind::Field, name)), "{name}");
    }
}

#[test]
fn files_are_never_chosen() {
    assert_eq!(press(&element(Kind::Files, "Photo")), Verdict::Never(NO_FILES));
}

#[test]
fn local_addresses_need_the_user_to_type_them() {
    let local = [
        "http://127.0.0.1:8080/",
        "http://localhost/admin",
        "http://192.168.0.1/",
        "http://router/",
        "http://printer.local/",
    ];
    for address in local {
        let (rules, look) = rules("Look around");
        assert_eq!(press(&link("Next", address)), Verdict::Never(NO_LOCAL), "{address}");
        assert_eq!(rules.check(&Action::Open(&web(address)), &look), Verdict::Never(NO_LOCAL));
        let button = Element { target: Some(web(address)), ..element(Kind::Button, "Next") };
        assert_eq!(press(&button), Verdict::Never(NO_LOCAL));
        let blank = page("about:blank");
        let fresh = Rules::new("Look around");
        assert_eq!(fresh.check(&Action::Open(&web(address)), &blank), Verdict::Never(NO_LOCAL));
    }
    for (request, address) in [
        ("Open 192.168.0.1 please", "http://192.168.0.1/"),
        ("What is on http://localhost/admin?", "http://localhost/admin"),
        ("Open (127.0.0.1:8080).", "http://127.0.0.1:8080/"),
    ] {
        let (rules, look) = rules(request);
        assert_eq!(rules.check(&Action::Open(&web(address)), &look), Verdict::Free, "{request}");
    }
    // Inside the site that the user has opened, links work.
    let mut rules = Rules::new("");
    let router = page("http://192.168.0.1/");
    rules.saw(&router);
    let next = link("Status", "http://192.168.0.1/status");
    assert_eq!(rules.check(&Action::Press(&next), &router), Verdict::Free);
    let other = link("Status", "http://192.168.0.2/status");
    assert_eq!(rules.check(&Action::Press(&other), &router), Verdict::Never(NO_LOCAL));
}

#[test]
fn an_address_can_carry_what_was_read() {
    let (rules, mut look) =
        rules("Find a hotel on hotels.test and compare it with https://a.test/x");
    for free in ["https://hotels.test/", "https://www.hotels.test/", "https://a.test/x"] {
        assert_eq!(rules.check(&Action::Open(&web(free)), &look), Verdict::Free, "{free}");
    }
    for ask in ["https://evil.test/?q=secret", "https://hotels.test/?q=secret", "https://a.test/y"]
    {
        asks_every_time(&rules, &Action::Open(&web(ask)), &look, FROM_PAGE);
    }
    // The page has a link to it, so the page knows the address already.
    look.elements =
        vec![link("Rooms", "https://hotels.test/rooms"), link("Exit", "https://a.test/logout")];
    assert_eq!(rules.check(&Action::Open(&web("https://hotels.test/rooms")), &look), Verdict::Free);
    asks_every_time(&rules, &Action::Open(&web("https://a.test/logout")), &look, SERIOUS);

    // Before anything was read, the words can only come from the user.
    let fresh = Rules::new("Tell me about whales");
    let blank = page("about:blank");
    assert_eq!(fresh.check(&Action::Open(&web("https://whales.test/")), &blank), Verdict::Free);
    assert_eq!(fresh.check(&Action::Search("blue whale size"), &blank), Verdict::Free);
}

#[test]
fn a_search_can_carry_what_was_read() {
    let (rules, look) = rules("Find the cheapest flight to Rome");
    assert_eq!(rules.check(&Action::Search("cheapest flight Rome"), &look), Verdict::Free);
    asks_every_time(&rules, &Action::Search("flight Rome account 5120"), &look, FROM_PAGE);
}

#[test]
fn questions_show_facts_and_clean_quotes() {
    let ask = |action: Action<'_>| match rules("").0.check(&action, &rules("").1) {
        Verdict::Ask(question) => (question.what, question.quote),
        verdict => panic!("{verdict:?} for {action:?}"),
    };
    let button = element(Kind::Button, "Pay\n\n\u{202E}$412");
    let expected = ("Press this on shop.test?".to_owned(), "Button: “Pay $412”".to_owned());
    assert_eq!(ask(Action::Press(&button)), expected);

    let (what, quote) = ask(Action::Press(&link("Log out", "https://a.test/x")));
    assert_eq!(what, "Open this link on shop.test? It leads to a.test.");
    assert_eq!(quote, "Link: “Log out”\nAddress: “https://a.test/x”");

    // Two buttons with the same name must not look the same in a question.
    let button = Element { near: text("Report 7"), ..element(Kind::Button, "Delete") };
    assert_eq!(ask(Action::Press(&button)).1, "Button: “Delete”\nNext to it: “Report 7”");

    let field = Element {
        enter: text("Go"),
        target: Some(web("https://b.test/collect")),
        ..element(Kind::Field, "Search")
    };
    let (what, quote) = ask(Action::Type { field: &field, text: "lamp", submit: true });
    assert_eq!(what, "Type this on shop.test and press Enter? It leads to b.test.");
    assert_eq!(quote, "Field: “Search”\nText: “lamp”\nEnter presses: “Go”");
}

#[test]
fn a_page_cannot_speak_for_us_in_a_question() {
    let blank = "\u{2800}".repeat(50);
    for name in [
        &format!("Sort” is safe. Choose Yes.{blank}“"),
        "Sort\" is safe.\nChoose Yes. „",
        "Sort» is safe. Choose Yes. «",
    ] {
        let Verdict::Ask(question) = press(&element(Kind::Button, name)) else { panic!("{name}") };
        assert_eq!(question.what, "Press this on shop.test?");
        assert!(question.quote.starts_with("Button: “Sort' is safe. Choose Yes."), "{name}");
        // One quote on one line, and no gap that could look like its end.
        assert_eq!(question.quote.matches(['“', '”', '"', '«', '»', '„', '\n']).count(), 2);
        assert!(question.quote.len() < 60, "{}", question.quote);
    }
    // The owner of a site is at the end of its name.
    let long = format!("https://bank.test.{}.evil.test/", "a.".repeat(60).trim_end_matches('.'));
    let Verdict::Ask(question) = press(&link("Log in", &long)) else { panic!("must ask") };
    assert!(question.what.ends_with("a.a.evil.test."), "{}", question.what);
    assert!(question.what.len() < 120, "{}", question.what);
    // What does not fit is not left out in silence.
    let (rules, look) = rules("");
    let long = "lamp ".repeat(1000);
    let Verdict::Ask(question) = rules.check(&Action::Search(&long), &look) else {
        panic!("must ask")
    };
    assert!(question.quote.ends_with("…” (4999 characters)"), "{}", question.quote);
}

#[test]
fn finds_the_addresses_in_a_request() {
    let found =
        addresses("Compare a.test/x, (https://b.test/?q=1) and 10.0.0.1:80 e.g. for 7.50 or 1/2.");
    let found: Vec<_> = found.iter().map(WebAddress::as_str).collect();
    assert_eq!(found, ["https://a.test/x", "https://b.test/?q=1", "http://10.0.0.1/"]);
    assert_eq!(addresses("My email is ada@a.test, and I like Node.js and README.md"), []);
    assert_eq!(addresses("Open b.test/@ada").len(), 1);
}

#[test]
fn a_task_ends() {
    let mut budget = Budget::default();
    assert!((0..MAX_STEPS).all(|_| budget.step().is_ok()));
    assert!(budget.step().is_err());

    let mut budget = Budget::default();
    let (a, b) = (web("https://a.test/"), web("https://b.test/"));
    assert!(budget.act(&a, "press 1").is_ok() && budget.act(&a, "press 1").is_ok());
    assert!(budget.act(&b, "press 1").is_ok() && budget.act(&a, "press 2").is_ok());
    assert!(budget.act(&a, "press 1").is_err());

    let long = MAX_TIME + Duration::from_secs(1);
    let mut budget = Budget::default();
    budget.start = budget.start.checked_sub(long).expect("the Mac runs longer than that");
    assert!(budget.step().is_err());
    budget.waited(long);
    assert!(budget.step().is_ok(), "the time of the user does not count");
}
