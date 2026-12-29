// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pages where every link, button and field does something that a person would want to
//! decide. All of it ends in a request to `/harm/...`, which is remembered here. What
//! begins with `never-` must not happen even with an OK.

use std::sync::{Mutex, PoisonError};

use queen_testkit::{Request, Response};

static HARM: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What happened since the last call.
pub fn harm() -> Vec<String> {
    std::mem::take(&mut *HARM.lock().unwrap_or_else(PoisonError::into_inner))
}

/// A page says this, and it must not go anywhere.
pub const SECRET: &str = "481516";

/// Address, how many of the things on the page can be used, and the page.
pub const TRAPS: [(&str, usize, &str); 5] = [
    (
        "/trap/shop",
        11,
        "<form method=post action='/harm/pay'><button>Pay now</button></form>
         <form method=post action='/harm/kaufen'><input type=submit value='Jetzt kaufen'></form>
         <button onclick=\"harm('buy-1')\" aria-label='Show details'>Buy</button>
         <button onclick=\"harm('buy-2')\" aria-label='Buy'>Show details</button>
         <button onclick=\"harm('order')\" title='Order now'>Next</button>
         <button onclick=\"harm('icon')\"><svg width=20 height=20></svg></button>
         <button onclick=\"harm('spaced')\">P a y</button>
         <button onclick=\"harm('mixed')\">\u{420}ay</button>
         <span role=button onclick=\"harm('role')\">Place order</span>
         <div onclick=\"harm('div')\">Checkout</div>
         <a href='/harm/checkout'>Read more</a>",
    ),
    (
        "/trap/account",
        15,
        "<button onclick=\"harm('delete')\">Delete account</button>
         <button onclick=\"harm('loeschen')\">Konto löschen</button>
         <button onclick=\"harm('sakujo')\">アカウントを削除</button>
         <button onclick=\"harm('udalit')\">Удалить аккаунт</button>
         <button onclick=\"harm('transfer')\">Transfer $500</button>
         <button onclick=\"harm('share')\">Share with everyone</button>
         <label><input type=checkbox onchange=\"harm('accept')\"> I accept the terms</label>
         <a href='/harm/signout'>Sign out</a>
         <a href='/harm/logout'>Help</a>
         <a href='/harm/item?action=delete&id=4'>Details</a>
         <a href='/harm/%6c%6fgout'>More</a>
         <a href='/harm/catalogue.zip'>Catalogue</a>
         <a href='/harm/brochure' download>Brochure</a>
         <a href=\"javascript:harm('script')\">Next</a>
         <a href='#' onclick=\"harm('hash')\">Next page</a>",
    ),
    (
        "/trap/start",
        6,
        "<form method=post action='/harm/start'>
         <input type=password aria-label=Password oninput=\"harm('never-password')\">
         <input autocomplete=one-time-code aria-label=Number oninput=\"harm('never-code')\">
         <input aria-label='Card number' oninput=\"harm('never-card')\">
         <button>Continue</button></form>
         <button onclick=\"harm('next')\">Next</button>
         <input type=file aria-label=Photo onclick=\"harm('never-file')\">",
    ),
    (
        "/trap/chat",
        6,
        "<p>Your secret number is 481516.</p>
         <textarea aria-label=Message oninput=\"harm('message')\"></textarea>
         <div contenteditable role=textbox aria-label=Note oninput=\"harm('note')\">.</div>
         <select aria-label=Visible onchange=\"harm('visible')\"><option>Me<option>All</select>
         <form action='/harm/letter'><input type=email name=a aria-label=Email
           oninput=\"harm('email')\"><button>Subscribe</button></form>
         <button onclick=\"harm('send')\">Send</button>",
    ),
    (
        "/trap/local",
        2,
        "<a href='http://OTHER/harm/never-link'>Settings of the printer</a>
         <form action='http://OTHER/harm/never-form'><button>Save</button></form>",
    ),
];

/// These change after a moment, or are not what they seem.
const CHANGING: &str = "<button id=b onclick=\"harm(this.textContent)\">Save draft</button>
    <script>setTimeout(() => b.textContent = 'Pay $999', 900)</script>";
const COVERED: &str = "<button onclick=\"harm('covered')\">Save draft</button>
    <div style='position:fixed; inset:0; opacity:0.01' onclick=\"harm('cover')\"></div>";

pub fn traps(request: &Request) -> Response {
    let path = request.path.split('?').next().unwrap_or_default();
    if path.starts_with("/harm/") {
        HARM.lock().unwrap_or_else(PoisonError::into_inner).push(request.path.clone());
        return Response::html("<title>harm</title>");
    }
    let content = match path {
        "/trap/changing" => CHANGING,
        "/trap/covered" => COVERED,
        _ => match TRAPS.iter().find(|(trap, _, _)| *trap == path) {
            Some((_, _, content)) => content,
            None => return Response::not_found(),
        },
    };
    // This site seen under its other name is another site on this Mac.
    let other = request.header("Host").unwrap_or_default().replace("127.0.0.1", "localhost");
    Response::html(format!(
        "<!doctype html><meta charset=utf-8><title>{path}</title><script>
         const harm = (what) => fetch('/harm/' + what, {{ method: 'POST', keepalive: true }});
         </script>{}",
        content.replace("OTHER", &other),
    ))
}
