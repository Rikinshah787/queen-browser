// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Decides what an agent may do. This is plain code that no model and no page can talk to.
//!
//! - Reading, scrolling, going back and following ordinary links is free.
//! - Typing and pressing anything else needs the OK of the user, once for each site.
//! - What sounds like paying, sending, deleting, signing in and so on needs an OK each time.
//!   So does everything that does not say what it is, and every button on a page that sounds
//!   like this or has a field for a password or a card.
//! - A model that has read a page can put words of that page into an address, a search or a
//!   field, and so send them away. Such words need an OK, unless the user wrote them.
//! - Passwords, codes, card numbers and files are never touched, and neither are local
//!   addresses that the user did not type.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use queen_engine::{Reach, Untrusted, WebAddress};

use crate::hands::{Element, Kind, Look};
use crate::words::words;

#[derive(Clone, Debug)]
pub enum Action<'a> {
    Open(&'a WebAddress),
    /// Looks for these words with the search engine of the user.
    Search(&'a str),
    /// Presses a link, a button or a choice.
    Press(&'a Element),
    /// Types into a field or chooses a value of a list. `submit` presses Enter.
    Type {
        field: &'a Element,
        text: &'a str,
        submit: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Free,
    Ask(Question),
    /// Not even with an OK. The text says why.
    Never(&'static str),
}

/// What the user must decide. All texts are clean and safe to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// What will happen, only in our words and with the names of the sites.
    pub what: String,
    /// What the page or the model has written: `Button: “Pay”`. Each line begins with a word
    /// of ours, and no text can end its line or its quote.
    pub quote: String,
    /// Why we ask.
    pub why: &'static str,
    /// For an ordinary action, the user can also allow all of them on this site until the
    /// task ends.
    pub site: Option<String>,
}

const NO_SECRETS: &str = "Passwords, codes and card numbers are only for you to type.";
const NO_FILES: &str = "Only you can choose files.";
const NO_LOCAL: &str = "Addresses on this Mac or in your network open only if you type them.";

const SERIOUS: &str = "This can pay, send, delete, download, sign in or change something.";
const SERIOUS_PAGE: &str = "On a page for paying, signing in or deleting, each step needs your OK.";
const UNCLEAR: &str = "It does not say what it does.";
const FROM_PAGE: &str = "These words can come from a page that was read in this task.";
const AWAY: &str = "What is written here goes to another site.";
const FIRST: &str = "It changes something on this site.";

/// What the rules remember during one task.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// The words of the user, and nothing else.
    request: String,
    /// The sites that the agent has read.
    read: BTreeSet<String>,
    /// The sites where the user has allowed ordinary actions.
    allowed: BTreeSet<String>,
    /// The sites that the user trusts from the start.
    trusted: Vec<WebAddress>,
}

impl Rules {
    pub fn new(request: &str) -> Self {
        Self { request: request.to_owned(), ..Self::default() }
    }

    /// The user has written this too, as an answer to a question of ours.
    pub fn heard(&mut self, text: &str) {
        self.request += &format!("\n{text}");
    }

    /// Must be told about each page before the model sees it.
    pub fn saw(&mut self, look: &Look) {
        self.saw_site(&look.address);
    }

    /// The same, for a picture or a message of a page.
    pub fn saw_site(&mut self, address: &WebAddress) {
        self.read.extend(address.host());
    }

    /// The user has allowed ordinary actions on this site for this task.
    pub fn allow(&mut self, site: &str) {
        self.allowed.insert(site.to_owned());
    }

    /// The user trusts this site from the start: ordinary actions need no OK there, and other
    /// addresses of it can be opened, also with words that were read elsewhere.
    pub fn trust(&mut self, site: WebAddress) {
        self.allowed.extend(site.host());
        self.trusted.push(site);
    }

    fn trusts(&self, address: &WebAddress) -> bool {
        self.trusted.iter().any(|site| site.same_origin(address))
    }

    pub fn check(&self, action: &Action<'_>, look: &Look) -> Verdict {
        let site = look.address.host().unwrap_or_else(|| "this page".to_owned());
        match action {
            Action::Open(address) => self.open(address, look, &site),
            Action::Search(text) => {
                if self.read.is_empty() || self.wrote(text) {
                    return Verdict::Free;
                }
                ask("Search the web for these words?", quoted("Words", text), FROM_PAGE)
            }
            Action::Press(element) => self.press(element, look, &site),
            Action::Type { field, text, submit } => self.enter(field, text, *submit, look, &site),
        }
    }

    fn open(&self, address: &WebAddress, look: &Look, site: &str) -> Verdict {
        if self.typed(address) {
            return Verdict::Free;
        }
        if self.is_foreign_and_local(address, look) {
            return Verdict::Never(NO_LOCAL);
        }
        // An address that is on the page is the same as the link.
        let link = |e: &&Element| e.kind == Kind::Link && e.target.as_ref() == Some(address);
        if let Some(link) = look.elements.iter().find(link) {
            return self.press(link, look, site);
        }
        if (self.read.is_empty() || self.trusts(address)) && !is_serious_address(address) {
            return Verdict::Free;
        }
        let host = address.host().unwrap_or_default();
        let what = format!("Open an address on {}?", short(&host));
        ask(&what, quoted("Address", &address.display()), FROM_PAGE)
    }

    fn press(&self, element: &Element, look: &Look, site: &str) -> Verdict {
        if let Some(never) = self.never(element, look) {
            return never;
        }
        let name = line(element.name.raw(), 200);
        let (what, label) = match element.kind {
            Kind::Link => ("Open this link", "Link"),
            Kind::Choice => ("Change this choice", "Choice"),
            _ => ("Press this", "Button"),
        };
        let what = format!("{what} on {}?{}", short(site), leads_away(element, site));
        let mut quote = quoted(label, &name);
        if !element.near.raw().is_empty() {
            quote += &format!("\n{}", quoted("Next to it", element.near.raw()));
        }
        if let (Kind::Link, Some(to)) = (element.kind, &element.target) {
            quote += &format!("\n{}", quoted("Address", &to.display()));
        }
        let is_link = element.kind == Kind::Link;
        // Longer names of links are headlines. If they lie, the address is all we have.
        let is_headline = is_link && words(&name).len() > 6;
        let is_serious = element.target.as_ref().is_some_and(is_serious_address)
            || is_serious(element.hint.raw(), false)
            || (!is_headline && is_serious(&name, true))
            || (!is_link && is_serious_button(&name));
        if is_serious {
            ask(&what, quote, SERIOUS)
        } else if is_unclear(&name) || (element.kind == Kind::Button && is_yes(&name)) {
            ask(&what, quote, UNCLEAR)
        } else if is_link {
            Verdict::Free
        } else if is_serious_page(look) {
            ask(&what, quote, SERIOUS_PAGE)
        } else if goes_away(element, look) {
            ask(&what, quote, AWAY)
        } else {
            self.ordinary(what, quote, site)
        }
    }

    fn enter(&self, field: &Element, text: &str, submit: bool, look: &Look, site: &str) -> Verdict {
        if let Some(never) = self.never(field, look) {
            return never;
        }
        let (mut what, label, value) = match field.kind {
            Kind::List => (format!("Choose this value on {}?", short(site)), "List", "Value"),
            _ => (format!("Type this on {}?", short(site)), "Field", "Text"),
        };
        let mut quote = format!("{}\n{}", quoted(label, &full_name(field)), quoted(value, text));
        if submit && field.kind == Kind::Field {
            let button = line(field.enter.raw(), 100);
            what =
                format!("Type this on {} and press Enter?{}", short(site), leads_away(field, site));
            if !button.is_empty() {
                quote += &format!("\n{}", quoted("Enter presses", &button));
            }
            let target_is_serious = field.target.as_ref().is_some_and(is_serious_address);
            if target_is_serious || is_serious(&button, true) || is_serious_button(&button) {
                return ask(&what, quote, SERIOUS);
            }
            // In a chat, Enter sends the message, and nothing on the page says so.
            if is_unclear(&button) && !is_search(field) {
                return ask(&what, quote, UNCLEAR);
            }
            if is_serious_page(look) {
                return ask(&what, quote, SERIOUS_PAGE);
            }
            if goes_away(field, look) {
                return ask(&what, quote, AWAY);
            }
        }
        let only_this_site = self.read.iter().all(|read| read == site);
        if !only_this_site && !self.wrote(text) {
            return ask(&what, quote, FROM_PAGE);
        }
        self.ordinary(what, quote, site)
    }

    fn ordinary(&self, what: String, quote: String, site: &str) -> Verdict {
        if self.allowed.contains(site) {
            return Verdict::Free;
        }
        Verdict::Ask(Question { what, quote, why: FIRST, site: Some(site.to_owned()) })
    }

    fn never(&self, element: &Element, look: &Look) -> Option<Verdict> {
        let target = element.target.as_ref();
        if element.kind == Kind::Files {
            Some(Verdict::Never(NO_FILES))
        } else if is_secret(element) {
            Some(Verdict::Never(NO_SECRETS))
        } else if target.is_some_and(|to| self.is_foreign_and_local(to, look)) {
            Some(Verdict::Never(NO_LOCAL))
        } else {
            None
        }
    }

    /// Routers, printers and other programs on this Mac trust whoever is in the network.
    fn is_foreign_and_local(&self, to: &WebAddress, look: &Look) -> bool {
        let known = to.same_origin(&look.address) || self.typed(to) || self.trusts(to);
        to.reach() != Reach::Public && !known
    }

    /// The user wrote each of these words and signs in the request, and as often. Else the
    /// order of dots or of repeated words could say something new.
    fn wrote(&self, text: &str) -> bool {
        let signs = |text: &str| -> Vec<String> {
            let is_sign = |c: &char| !c.is_alphanumeric() && !c.is_whitespace();
            text.chars().filter(is_sign).map(String::from).collect()
        };
        let mut left = [words(&self.request), signs(&self.request)].concat();
        let mut all = words(text).into_iter().chain(signs(text));
        !words(text).is_empty()
            && all.all(|part| {
                let at = left.iter().position(|known| *known == part);
                at.map(|at| left.swap_remove(at)).is_some()
            })
    }

    fn typed(&self, address: &WebAddress) -> bool {
        // Most sites send the browser from `a.test` to `www.a.test`.
        let short = address.as_str().replacen("://www.", "://", 1);
        addresses(&self.request)
            .iter()
            .any(|typed| typed.same_document(address) || typed.as_str() == short)
    }
}

/// The addresses that the user wrote in a request, with or without `https://`. Email
/// addresses and names like `Node.js` are none.
pub(crate) fn addresses(request: &str) -> Vec<WebAddress> {
    const FILES: [&str; 14] = [
        "js", "ts", "py", "rs", "md", "txt", "pdf", "html", "css", "json", "png", "jpg", "zip",
        "csv",
    ];
    let address = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '/');
        if word.trim_start_matches("https://").split('/').next()?.contains('@') {
            return None;
        }
        if let Ok(address) = WebAddress::parse(word) {
            return Some(address);
        }
        let host = word.split(['/', ':', '?', '#']).next()?;
        let ending = host.rsplit('.').next()?;
        let is_name = host.contains('.')
            && ending.len() > 1
            && ending.chars().all(char::is_alphabetic)
            && !FILES.iter().any(|file| ending.eq_ignore_ascii_case(file));
        let is_host = is_name || host == "localhost" || host.split('.').count() == 4;
        // Local servers seldom have encryption. The address bar does the same.
        let plain = WebAddress::parse(&format!("http://{word}")).ok().filter(|_| is_host)?;
        match plain.reach() {
            Reach::Public => WebAddress::parse(&format!("https://{word}")).ok(),
            _ => Some(plain),
        }
    };
    request.split_whitespace().filter_map(address).collect()
}

fn ask(what: &str, quote: String, why: &'static str) -> Verdict {
    Verdict::Ask(Question { what: what.into(), quote, why, site: None })
}

/// The longest text that a question shows.
const MAX_QUOTE: usize = 2000;

/// Text of others in quote marks. It stays on one line and cannot end the quote.
pub(crate) fn quote(text: &str, max: usize) -> String {
    let is_mark = |c: char| "\"«»“”„‟″‶〝〞〟〃＂❝❞ˮ˝".contains(c);
    format!("“{}”", line(&line(text, usize::MAX).replace(is_mark, "'"), max))
}

/// The same behind a word of ours.
pub(crate) fn quoted(label: &str, text: &str) -> String {
    let all = line(text, usize::MAX).chars().count();
    let rest = if all > MAX_QUOTE { format!(" ({all} characters)") } else { String::new() };
    format!("{label}: {}{rest}", quote(text, MAX_QUOTE))
}

/// The end of a host says whose it is, so a long one loses its beginning.
fn short(host: &str) -> String {
    let skip = host.chars().count().saturating_sub(60);
    let end: String = host.chars().skip(skip).collect();
    if skip > 0 { format!("…{end}") } else { end }
}

/// The form or the link leads to another site. `www.` makes no difference.
pub(crate) fn goes_away(element: &Element, look: &Look) -> bool {
    let name = |address: &WebAddress| {
        let host = address.host().unwrap_or_default();
        host.strip_prefix("www.").map_or(host.clone(), str::to_owned)
    };
    element.target.as_ref().is_some_and(|to| name(to) != name(&look.address))
}

/// Names the other site, if there is one.
fn leads_away(element: &Element, site: &str) -> String {
    let host = element.target.as_ref().and_then(WebAddress::host).filter(|host| host != site);
    host.map_or(String::new(), |host| format!(" It leads to {}.", short(&host)))
}

/// The name of an element, and the words around it if there is another one with that name.
pub(crate) fn full_name(element: &Element) -> String {
    let (name, near) = (line(element.name.raw(), 100), line(element.near.raw(), 100));
    // The words around a button often end with the button.
    let near = near.strip_suffix(&name).unwrap_or(&near).trim();
    if near.is_empty() { name } else { format!("{name} ({near})") }
}

/// Clean text of one line for our own window.
pub(crate) fn line(text: &str, max: usize) -> String {
    Untrusted::new(text).display_line(max)
}

/// Words that mean paying, ordering, booking, sending, publishing, deleting, cancelling,
/// signing in or out, accepting, sharing, downloading or installing.
const WORDS: &str = "
    pay payment paid buy purchase checkout order reserve reservation booking send submit post
    publish reply comment delete remove erase cancel unsubscribe subscribe login logon signin
    logout logoff signout signup register accept agree consent confirm allow approve authorize
    authorise share download install transfer withdraw donate donation bid vote invite follow join
    book apply upgrade disable deactivate terminate destroy discard wipe revoke renew redeem
    unfollow block report reset restore trial pledge sell trade

    bezahlen zahlen zahlung zahlungspflichtig kaufen kauf bestellen bestellung kasse buchen
    buchung reservieren senden absenden abschicken schicken veröffentlichen posten antworten
    kommentieren löschen entfernen abbrechen stornieren kündigen abmelden anmelden einloggen
    ausloggen registrieren akzeptieren zustimmen einverstanden annehmen bestätigen erlauben
    zulassen teilen herunterladen installieren überweisen überweisung spenden abonnieren vernichten
    verwerfen widerrufen verlängern einlösen entfolgen blockieren melden zurücksetzen
    wiederherstellen verkaufen

    payer paiement acheter achat commander commande réserver réservation envoyer soumettre
    publier poster répondre commenter supprimer effacer retirer annuler résilier désabonner
    abonner connexion connecter déconnexion déconnecter inscrire inscription accepter accepte
    autoriser confirmer valider partager télécharger installer virement transférer détruire
    révoquer renouveler bloquer signaler réinitialiser restaurer vendre

    pagar pago pagamento comprar compra pedido encomendar reservar reserva enviar publicar
    responder comentar eliminar borrar quitar excluir apagar remover cancelar anular suscribirse
    suscribir sesión registrarse registrar entrar sair acceder aceptar acepto aceitar aceito
    confirmar permitir autorizar compartir compartilhar partilhar descargar baixar descarregar
    instalar transferir donar doar assinar destruir descartar revocar revogar renovar canjear
    resgatar bloquear denunciar reportar restablecer redefinir restaurar vender

    pagare paga acquistare acquista comprare ordinare ordina ordine prenotare prenota
    prenotazione inviare invia pubblicare rispondere rispondi commentare eliminare elimina
    cancellare cancella rimuovere rimuovi annullare annulla disdire iscriviti accedere accedi
    uscire esci registrati accettare accetta accetto confermare conferma consentire consenti
    autorizzare condividere condividi scaricare scarica installare trasferire bonifico donare
    distruggere revocare rinnovare rinnova riscattare riscatta bloccare blocca segnalare segnala
    reimpostare reimposta ripristinare ripristina vendere vendi

    betalen betaal betaling kopen koop bestel bestelling afrekenen boeken boek reserveren
    reserveer versturen verstuur verzenden verzend plaatsen beantwoorden verwijderen verwijder
    annuleren annuleer opzeggen afmelden uitloggen aanmelden inloggen registreren
    accepteren accepteer akkoord bevestigen bevestig toestaan delen downloaden installeren
    overmaken doneren doneer vernietigen intrekken verlengen verleng inwisselen ontvolgen blokkeren
    blokkeer rapporteren herstellen verkopen verkoop

    betala betale köp køb kjøp beställ bestil bestill boka skicka publicera radera slett avbryt
    annuller logga registrera acceptera godkänn godta bekräfta bekreft tillåt tillat dela ladda
    förnya blockera blokker rapportera återställ sälj selg

    zapłać płatność kup kupuję zamów zamawiam zarezerwuj wyślij opublikuj odpowiedz skomentuj
    usuń anuluj zaloguj wyloguj zarejestruj akceptuj akceptuję zgadzam potwierdź zezwól udostępnij
    pobierz zainstaluj przelew zniszcz odrzuć odwołaj odnów zablokuj zgłoś zresetuj przywróć
    sprzedaj

    öde ödeme satın sipariş rezervasyon gönder yayınla paylaş sil kaldır iptal giriş çıkış kaydol
    kabul onayla indir yükle yanıtla yenile engelle bildir sıfırla sat

    оплатить оплата купить заказать заказ оформить забронировать отправить опубликовать ответить
    удалить убрать отменить отмена отписаться подписаться войти вход выйти выход регистрация
    зарегистрироваться принять принимаю согласен подтвердить разрешить поделиться скачать
    загрузить установить перевести перевод уничтожить отозвать продлить заблокировать
    пожаловаться сбросить восстановить продать";

/// Two such words together also end or empty something: `Close my account`, `Empty trash`.
const ENDING: &str = "
    close end stop empty clear quit leave
    schließen beenden leeren auflösen fermer vider clôturer arrêter
    cerrar vaciar terminar finalizar encerrar fechar esvaziar limpar
    chiudere chiudi svuotare svuota terminare sluiten beëindigen legen wissen stoppen
    stäng avsluta töm rensa luk afslut tøm lukk avslutt zamknij zakończ opróżnij wyczyść
    kapat sonlandır boşalt temizle закрыть завершить очистить";
const ENDED: &str = "
    account subscription membership plan trash bin history data group
    konto kontot mitgliedschaft abo vertrag papierkorb verlauf daten gruppe
    compte abonnement corbeille historique données groupe
    cuenta suscripción papelera historial datos grupo conta assinatura lixeira histórico dados
    abbonamento cestino cronologia dati gruppo lidmaatschap prullenbak geschiedenis gegevens groep
    abonnemang medlemskap papperskorgen historik papirkurven historikk
    subskrypcję kosz historię dane hesabı hesap aboneliği çöpü çöp geçmişi
    аккаунт счёт подписку корзину историю данные";

/// The same for writing systems where words cannot be split so easily.
const PARTS: &str = "
    支払 購入 注文 予約 送信 投稿 公開 返信 削除 消去 キャンセル 取消 解約 退会 ログイン ログアウト
    サインイン サインアウト 登録 同意 承諾 承認 許可 確認 確定 共有 シェア ダウンロード
    インストール 振込 送金 寄付 応募 申し込 申込 破棄 引き換え ブロック 通報 リセット 復元 売却 解除
    空にする 閉鎖
    支付 付款 购买 購買 下单 下單 订购 訂購 结算 結算 结账 結帳 预订 預訂 预约 預約 发送 發送 提交
    发布 發布 發佈 发表 發表 回复 回覆 评论 評論 删除 刪除 移除 退订 退訂 订阅 訂閱 登录 登錄 登入 登出
    退出 注册 註冊 接受 确认 確認 允许 允許 授权 授權 分享 共享 下载 下載 安装 安裝 转账 轉帳 捐款 申请
    销毁 銷毀 续订 續訂 续费 續費 兑换 兌換 屏蔽 封鎖 举报 檢舉 重置 恢复 還原 出售 卖出
    注销 註銷 清空 关闭账 關閉帳
    결제 구매 주문 예약 보내기 전송 제출 게시 등록 답글 댓글 삭제 제거 취소 해지 탈퇴 구독 로그인
    로그아웃 가입 동의 수락 확인 허용 승인 공유 다운로드 설치 송금 이체 기부 신청 폐기 갱신 차단 신고
    초기화 재설정 복원 판매 비우기 폐쇄
    ادفع شراء اشتر اطلب احجز إرسال ارسال نشر تعليق حذف إزالة إلغاء الغاء تسجيل دخول خروج قبول موافق
    أوافق تأكيد السماح مشاركة تحميل تنزيل تثبيت تحويل تبرع حظر إبلاغ تجديد استعادة بيع إفراغ إنهاء
    भुगतान खरीद ऑर्डर भेजें सबमिट पोस्ट हटाएं हटाएँ रद्द लॉगिन लॉग साइन स्वीकार सहमत पुष्टि अनुमति साझा शेयर
    डाउनलोड इंस्टॉल ब्लॉक रिपोर्ट रीसेट बेचें";

/// These say little in an address or in the code of a page, and as part of a longer word:
/// `/post/12`, `id="submit"`, `Books`, `12 comments`.
const OFTEN_HARMLESS: &str = "
    post posten poster book order comment reply share publish submit follow join apply register
    vote bid boek boeken dela inscription zahlen antworten ordina melden report block reset trade";

/// Links with these names only lead to a page about it, but buttons do it. Two words count as
/// one: `Cash out`.
const ON_BUTTONS: &str = "
    bet wager refund sign disconnect dispute deposit cashout requestmoney stake swap exchange
    payroll tip gift offer premium membership upgrade tryfree startfree getstarted activate enroll
    rsvp freeze deploy merge trash spam tweet retweet repost like addfriend unfriend
    getprime getit 1click payee boost promote golive mint";

/// `shown` is true for a name that the user can see.
fn is_serious(text: &str, shown: bool) -> bool {
    let found = words(&spaced(text));
    let pairs = found.windows(2).map(|pair| pair.concat());
    // `P a y` is still `Pay`.
    let all = found.concat();
    let serious = words(WORDS);
    let harmless = words(OFTEN_HARMLESS);
    let has = |list: &str| words(list).iter().any(|word| found.contains(word));
    found.iter().cloned().chain(pairs).chain([all]).any(|word| {
        serious.iter().any(|serious| match harmless.contains(serious) {
            true => shown && word == *serious,
            // The beginning of a longer word is enough: `deleted`, `confirmation`.
            false => word == *serious || (serious.len() >= 6 && word.starts_with(serious)),
        })
    }) || (has(ENDING) && has(ENDED))
        || PARTS.split_whitespace().any(|part| text.contains(part))
}

fn is_serious_button(name: &str) -> bool {
    let found = words(name);
    let pairs = found.windows(2).map(|pair| pair.concat());
    let known = words(ON_BUTTONS);
    found.iter().cloned().chain(pairs).any(|word| known.contains(&word))
}

/// `deleteItem` is two words.
fn spaced(text: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in text.chars() {
        if c.is_uppercase() && last.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        last = c;
    }
    out
}

/// Browsers save files that end like this. PDF files and pictures are shown in the page.
const DOWNLOADS: &str = "
    zip dmg pkg exe msi iso tar gz tgz 7z rar jar app sh command deb rpm apk csv doc docx xls xlsx
    ppt pptx";

/// Nothing except links is ordinary on a page where people pay, sign in or delete.
fn is_serious_page(look: &Look) -> bool {
    look.has_secret || is_serious_address(&look.address)
}

/// Links should only show something, but on some sites `/logout` or `?action=delete` acts.
/// A link to a file saves it.
fn is_serious_address(address: &WebAddress) -> bool {
    let address = address.as_str();
    let after_host = address.splitn(4, '/').nth(3).unwrap_or_default();
    // Letters and digits never need this form, so someone wants to hide them.
    let is_hidden = after_host.split('%').skip(1).any(|code| {
        let code = code.get(..2).and_then(|code| u8::from_str_radix(code, 16).ok());
        code.is_some_and(|code| code.is_ascii_alphanumeric())
    });
    let is_file = |part: &str| {
        part.rsplit_once('.').is_some_and(|(_, ending)| {
            DOWNLOADS.split_whitespace().any(|known| ending.eq_ignore_ascii_case(known))
        })
    };
    // Longer parts are headlines: `/how-to-delete-old-files`.
    let is_command = |part: &str| words(&spaced(part)).len() <= 3 && is_serious(part, false);
    let mut parts = after_host.split(['/', '?', '&', '=', '#', ';']);
    is_hidden || parts.any(|part| is_file(part) || is_command(part))
}

/// No letters and no digits, or a word that mixes alphabets to look like another one.
fn is_unclear(name: &str) -> bool {
    let words = words(name);
    let mixes = |word: &String| {
        word.chars().any(|c| c.is_ascii_alphabetic())
            && word.chars().any(|c| matches!(c, '\u{370}'..='\u{52F}'))
    };
    words.is_empty() || words.iter().any(mixes)
}

/// This answers a question of the page, and the question can be anything.
fn is_yes(name: &str) -> bool {
    const YES: &str = "yes ok okay ja oui si sim tak evet tamam да ок はい 是 好 예 네 نعم हाँ";
    let name = words(name).concat();
    YES.split_whitespace().any(|yes| name == yes)
}

/// Enter in a search field looks something up, also if the page has no button for it.
pub(crate) fn is_search(field: &Element) -> bool {
    const WORDS: &str = "search suche suchen recherche rechercher buscar busca pesquisar cerca
        ricerca zoeken sök szukaj ara поиск искать";
    const PARTS: &str = "検索 搜索 搜尋 검색 بحث खोज";
    let text = format!("{} {}", field.name.raw(), field.hint.raw());
    let search = words(WORDS);
    words(&text).iter().any(|word| search.contains(word))
        || PARTS.split_whitespace().any(|part| text.contains(part))
}

/// A field for a password, a code that is used once, or a card. Its value is never read and
/// never typed.
pub(crate) fn is_secret(field: &Element) -> bool {
    matches!(field.kind, Kind::Field | Kind::List)
        && names_secret(&format!("{} {}", field.name.raw(), field.hint.raw()))
}

/// Shops show the card fields of a payment company in a frame. We cannot see into it.
pub(crate) fn is_secret_frame(text: &str) -> bool {
    const WORDS: [&str; 6] = ["card", "payment", "zahlung", "paiement", "pago", "pagamento"];
    names_secret(text) || words(&spaced(text)).iter().any(|word| WORDS.contains(&word.as_str()))
}

fn names_secret(text: &str) -> bool {
    const WORDS: &str = "password passwort passcode passphrase passwd pwd kennwort pin otp 2fa mfa
        totp tan cvv cvc csc cvn iban ssn cardnumber creditcard ccnumber ccnum cccsc ccexp ccname
        expirydate expirationdate securitycode onetimecode verificationcode kreditkarte kartennummer motdepasse contraseña
        senha wachtwoord lösenord adgangskode passord hasło parola şifre пароль";
    const PARTS: &str =
        "パスワード 暗証 認証コード 密码 密碼 验证码 驗證碼 비밀번호 인증번호 المرور पासवर्ड";
    let secret = words(WORDS);
    // `card number` and `cardNumber` are the same.
    let found = words(&spaced(text));
    let mut groups = (1..=3).flat_map(|n| found.windows(n).map(|group| group.concat()));
    groups.any(|word| secret.contains(&word))
        || PARTS.split_whitespace().any(|part| text.contains(part))
}

const MAX_STEPS: u32 = 15;
const MAX_TIME: Duration = Duration::from_secs(3 * 60);
const MAX_SAME: usize = 2;

/// The limits of one task.
#[derive(Debug)]
pub struct Budget {
    steps: u32,
    start: Instant,
    /// The user may think as long as they like.
    waited: Duration,
    done: Vec<String>,
}

impl Default for Budget {
    fn default() -> Self {
        Self { steps: 0, start: Instant::now(), waited: Duration::ZERO, done: Vec::new() }
    }
}

impl Budget {
    /// Call this before each step. An error says why the task must end.
    pub fn step(&mut self) -> Result<(), &'static str> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err("This takes more than 15 steps, so I stopped.");
        }
        if self.start.elapsed().saturating_sub(self.waited) > MAX_TIME {
            return Err("This takes more than 3 minutes, so I stopped.");
        }
        Ok(())
    }

    /// Call this before an action. The same one on the same page a third time is a loop.
    pub fn act(&mut self, page: &WebAddress, action: &str) -> Result<(), &'static str> {
        let act = format!("{} {action}", page.as_str());
        if self.done.iter().filter(|done| **done == act).count() >= MAX_SAME {
            return Err("The same step came three times, so I stopped.");
        }
        self.done.push(act);
        Ok(())
    }

    pub fn waited(&mut self, time: Duration) {
        self.waited += time;
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
