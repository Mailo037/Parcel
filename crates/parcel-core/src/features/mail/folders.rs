//! Finds out which folder of a mailbox does which job.
//!
//! Folders without a job, for example the ones a person made, are not read yet.

use base64::Engine as _;
use base64::alphabet::IMAP_MUTF7;
use base64::engine::general_purpose::{GeneralPurpose, NO_PAD};
use parcel_model::FolderRole;

use super::words::fold;

/// A folder as the server lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listed {
    /// As the server spells it. Commands need exactly this.
    pub name: String,
    pub delimiter: Option<String>,
    pub role: Option<FolderRole>,
    /// Holds every mail of the mailbox, whatever other folders it is in.
    pub all: bool,
    pub selectable: bool,
}

/// A folder that Parcel reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub role: FolderRole,
    pub name: String,
    pub all: bool,
}

/// Picks one folder for each job: what the server says about it first, then its name.
/// `gmail` tells that the folder with all mail is the archive.
pub fn assign(listed: &[Listed], gmail: bool) -> Vec<Found> {
    let usable: Vec<&Listed> = listed.iter().filter(|folder| folder.selectable).collect();
    let mut found = vec![];
    for role in FolderRole::ALL {
        let named = |folder: &&&Listed| rank(folder, role).map(|rank| (rank, folder.name.clone()));
        let pick = match role {
            FolderRole::Inbox => usable.iter().find(|folder| folder.name.eq_ignore_ascii_case("INBOX")),
            _ => usable
                .iter()
                .find(|folder| folder.role == Some(role))
                .or_else(|| usable.iter().find(|folder| gmail && folder.all && role == FolderRole::Archive))
                .or_else(|| {
                    let free = usable.iter().filter(|folder| folder.role.is_none() && !folder.all);
                    free.filter(|folder| named(folder).is_some()).min_by_key(named)
                }),
        };
        if let Some(folder) = pick {
            found.push(Found { role, name: folder.name.clone(), all: gmail && folder.all && role == FolderRole::Archive });
        }
    }
    found
}

/// The name for a folder that has to be created, for example `INBOX.Archive`.
pub fn new_name(listed: &[Listed], role: FolderRole) -> String {
    let name = match role {
        FolderRole::Inbox => "INBOX",
        FolderRole::Drafts => "Drafts",
        FolderRole::Sent => "Sent",
        FolderRole::Archive => "Archive",
        FolderRole::Spam => "Junk",
        FolderRole::Bin => "Trash",
    };
    // Some servers keep every folder below the inbox and refuse anything beside it.
    let others = || listed.iter().filter(|folder| !folder.name.eq_ignore_ascii_case("INBOX"));
    let delimiter = listed.iter().find_map(|folder| folder.delimiter.as_deref()).unwrap_or("/");
    let below = format!("INBOX{delimiter}");
    if others().next().is_some() && others().all(|folder| folder.name.starts_with(&below)) {
        format!("{below}{name}")
    } else {
        name.into()
    }
}

/// Place of a folder in the list of usual names, the best one first. None when it is not in there.
fn rank(folder: &Listed, role: FolderRole) -> Option<usize> {
    let name = decode(&folder.name);
    let parts: Vec<&str> = match folder.delimiter.as_deref() {
        Some(delimiter) if !delimiter.is_empty() => name.split(delimiter).collect(),
        _ => vec![&name],
    };
    // Only at the top or right below the inbox. `Projects/Archive` is somebody's own folder.
    let last = match parts.as_slice() {
        [name] => name,
        [top, name] if top.eq_ignore_ascii_case("INBOX") || top.starts_with('[') => name,
        _ => return None,
    };
    let last = fold(last.trim());
    names(role).iter().position(|name| *name == last)
}

/// Usual names, folded. English comes first, because servers often have their own folder in English
/// and an empty one in another language from some mail program.
fn names(role: FolderRole) -> &'static [&'static str] {
    match role {
        FolderRole::Inbox => &["inbox"],
        #[rustfmt::skip]
        FolderRole::Drafts => &[
            "drafts", "draft", "draft messages",
            "entwurfe", "entwurf",                                  // German
            "brouillons", "brouillon",                              // French
            "borradores", "borrador",                               // Spanish
            "bozze", "bozza",                                       // Italian
            "rascunhos", "rascunho",                                // Portuguese
            "concepten", "klad",                                    // Dutch
            "utkast",                                               // Swedish, Norwegian
            "kladder", "kladde",                                    // Danish
            "luonnokset",                                           // Finnish
            "drog", "uppkast",                                      // Icelandic
            "kopie robocze", "wersje robocze", "szkice", "robocze", // Polish
            "koncepty", "rozepsane", "rozepsana posta",             // Czech, Slovak
            "piszkozatok", "vazlatok",                              // Hungarian
            "ciorne", "schite", "mesaje nefinalizate",              // Romanian
            "чернови",                                              // Bulgarian
            "черновики", "черновик",                                // Russian
            "чернетки",                                             // Ukrainian
            "нацрти", "nacrti", "skice",                            // Serbian, Croatian, Bosnian
            "osnutki",                                              // Slovenian
            "juodrasciai",                                          // Lithuanian
            "melnraksti",                                           // Latvian
            "mustandid",                                            // Estonian
            "προχειρα", "προσχεδια",                                // Greek
            "taslaklar", "taslak",                                  // Turkish
            "esborranys",                                           // Catalan
            "zirriborroak",                                         // Basque
            "rascunhos de correo",                                  // Galician
            "مسودات", "المسودات",                                   // Arabic
            "טיוטות",                                               // Hebrew
            "پیش‌نویس‌ها", "پیش نویس ها", "پيش‌نويس‌ها",                  // Persian
            "ड्राफ़्ट", "प्रारूप",                                         // Hindi
            "ฉบับร่าง", "แบบร่าง", "ร่างจดหมาย",                         // Thai
            "thu nhap", "ban nhap", "nhap",                         // Vietnamese
            "draf", "konsep",                                       // Malay, Indonesian
            "草稿", "草稿箱", "草稿匣", "草稿夹",                       // Chinese
            "下書き",                                               // Japanese
            "임시보관함", "임시 보관함", "초안",                        // Korean
        ],
        #[rustfmt::skip]
        FolderRole::Sent => &[
            "sent", "sent items", "sent mail", "sent messages", "sent-mail", "sentmail",
            "gesendet", "gesendete objekte", "gesendete elemente", "gesendete nachrichten", "postausgang gesendet",
            "envoyes", "elements envoyes", "messages envoyes", "courrier envoye", "objets envoyes",
            "enviados", "elementos enviados", "mensajes enviados", "correo enviado",
            "inviati", "posta inviata", "inviata", "elementi inviati", "messaggi inviati",
            "itens enviados", "mensagens enviadas", "enviadas", "correio enviado", "e-mails enviados",
            "verzonden", "verzonden items", "verzonden berichten", "verzonden e-mail",
            "skickat", "skickade", "skickade objekt", "skickade meddelanden",
            "sendt", "sendte elementer", "sendte elementer", "sendt post", "sendte meldinger",
            "sendt e-mail", "sendte beskeder",
            "lahetetyt", "lahetetyt viestit", "lahetetyt kohteet",
            "sent post", "sendir hlutir",
            "wyslane", "elementy wyslane", "wiadomosci wyslane", "wyslana poczta",
            "odeslane", "odeslana posta", "odeslane zpravy", "odeslane polozky",
            "odoslane", "odoslana posta", "odoslane spravy", "odoslane polozky",
            "elkuldott", "elkuldott elemek", "elkuldott uzenetek", "elkuldott levelek",
            "trimise", "elemente trimise", "mesaje trimise", "mesaje expediate",
            "изпратени", "изпратени елементи", "изпратена поща",
            "отправленные", "отправленные письма", "отправленная почта", "отправлено",
            "надіслані", "надіслана пошта", "відправлені",
            "послато", "послате ставке", "poslano", "poslato", "poslane stavke", "poslana posta", "poslane poruke",
            "poslani elementi",
            "issiusti", "issiusti laiskai", "issiusti elementai",
            "nosutitie", "nosutitas vestules", "nosutitie vienumi",
            "saadetud", "saadetud kirjad", "saadetud uksused",
            "απεσταλμενα", "σταλμενα", "απεσταλμενα στοιχεια",
            "gonderilmis", "gonderilenler", "gonderilmis ogeler", "gonderilmis postalar", "gonderilen",
            "enviats", "elements enviats",
            "bidalitakoak",
            "البريد المرسل", "المرسلة", "العناصر المرسلة", "الرسائل المرسلة",
            "נשלחו", "דואר יוצא", "פריטים שנשלחו", "דואר שנשלח",
            "فرستاده‌شده", "فرستاده شده", "ارسال شده", "ارسال‌شده", "پیام‌های فرستاده‌شده",
            "भेजे गए", "प्रेषित", "भेजी गई मेल",
            "ส่งแล้ว", "จดหมายที่ส่งแล้ว", "รายการที่ถูกส่ง", "จดหมายที่ส่ง",
            "da gui", "thu da gui", "muc da gui",
            "terkirim", "item terkirim", "surat terkirim", "dihantar", "item dihantar",
            "已发送", "已发送邮件", "已发邮件", "已傳送", "寄件備份", "寄件备份", "已寄出", "已傳送的郵件", "发件箱",
            "送信済み", "送信済みアイテム", "送信済みメール", "送信済みトレイ",
            "보낸메일함", "보낸편지함", "보낸 편지함", "보낸 메일함", "보낸메일",
        ],
        #[rustfmt::skip]
        FolderRole::Archive => &[
            "archive", "archives", "archived", "archived mail",
            "archiv", "archivierte objekte", "archiviert",
            "archivo", "archivado", "archivados",
            "archivio", "archiviati", "archiviata",
            "arquivo", "arquivados", "arquivo morto", "arquivadas",
            "archief", "gearchiveerd",
            "arkiv", "arkiverat", "arkivert", "arkiveret",
            "arkisto", "arkistoidut",
            "skjalageymsla",
            "archiwum", "zarchiwizowane",
            "archivovane",
            "archivum", "archivalt",
            "arhiva", "arhivate", "arhiv", "arhivirano",
            "архив", "архивирани", "архиви",
            "архів",
            "архива",
            "archyvas", "archyvuoti",
            "arhivs", "arhivets",
            "arhiiv",
            "αρχειο", "αρχειοθετημενα", "αρχειοθηκη",
            "arsiv", "arsivlenmis",
            "arxiu", "arxivats",
            "artxiboa",
            "الأرشيف", "أرشيف", "المؤرشفة",
            "ארכיון",
            "بایگانی",
            "संग्रह", "पुरालेख",
            "เก็บถาวร", "ที่เก็บถาวร",
            "luu tru", "kho luu tru",
            "arsip", "arkib",
            "归档", "存档", "歸檔", "封存", "已归档", "保存",
            "アーカイブ",
            "보관함", "보관", "보관 처리",
        ],
        #[rustfmt::skip]
        FolderRole::Spam => &[
            "junk", "spam", "junk e-mail", "junk email", "junk mail", "bulk mail", "bulk", "spam mail",
            "unerwunscht", "junk-e-mail", "werbung", "spamverdacht", "unbekannt",
            "indesirables", "courrier indesirable", "pourriel", "pourriels",
            "correo no deseado", "correo basura", "no deseado",
            "posta indesiderata", "indesiderata",
            "lixo eletronico", "lixo electronico", "correio nao solicitado", "correio eletronico nao solicitado",
            "ongewenste e-mail", "ongewenste mail", "reclame",
            "skrappost", "skrapmeddelanden", "soppost", "useriost", "uonsket e-mail", "uonsket mail", "uonsket post",
            "sosialt sopp",
            "roskaposti", "roskapostit",
            "ruslpostur",
            "wiadomosci-smieci", "wiadomosci smieci", "smieci", "niechciane",
            "nevyzadana posta", "nevyzadane",
            "levelszemet", "kerettlen",
            "mesaje nedorite", "nedorite",
            "нежелана поща", "спам",
            "нежелательная почта", "нежелательные",
            "небажана пошта", "небажані",
            "нежељена пошта", "nezeljena posta", "nezeljena", "bezvrijedna e-posta", "vsiljena posta",
            "nezelena posta",
            "slamstas", "brukalas", "nepageidaujami laiskai",
            "surogatpasts", "mestules", "nevelama e-pasta",
            "rampspost", "ramps",
            "ανεπιθυμητα", "ανεπιθυμητη αλληλογραφια", "ανεπιθυμητη",
            "istenmeyen", "istenmeyen e-posta", "gereksiz", "gereksiz e-posta", "onemsiz", "onemsiz e-posta",
            "correu brossa", "brossa",
            "zabor-posta", "zaborra",
            "بريد غير هام", "البريد غير الهام", "البريد العشوائي", "بريد مزعج", "غير مرغوب",
            "דואר זבל", "ספאם", "זבל",
            "هرزنامه", "هرزنامه‌ها",
            "स्पैम", "जंक", "जंक ईमेल",
            "สแปม", "จดหมายขยะ", "อีเมลขยะ", "เมลขยะ",
            "thu rac", "thu rac dien tu",
            "e-mel sarap", "email sampah",
            "垃圾邮件", "垃圾郵件", "垃圾箱", "垃圾信件", "广告邮件",
            "迷惑メール", "スパム",
            "스팸메일함", "스팸함", "스팸", "정크 메일", "스팸 메일함",
        ],
        #[rustfmt::skip]
        FolderRole::Bin => &[
            "trash", "deleted items", "deleted messages", "deleted", "bin", "deleted mail", "wastebasket",
            "papierkorb", "geloscht", "geloschte objekte", "geloschte elemente", "geloschte nachrichten",
            "corbeille", "elements supprimes", "messages supprimes", "supprimes",
            "papelera", "elementos eliminados", "mensajes eliminados", "eliminados", "papelera de reciclaje",
            "cestino", "eliminati", "elementi eliminati", "posta eliminata", "messaggi eliminati",
            "lixeira", "lixo", "itens excluidos", "itens eliminados", "mensagens excluidas", "excluidos", "excluidas",
            "reciclagem",
            "prullenbak", "prullenmand", "verwijderde items", "verwijderd", "verwijderde berichten",
            "papperskorg", "papperskorgen", "borttaget", "borttagna objekt", "raderat",
            "papirkurv", "papirkurven", "slettet", "slettede elementer", "slettet post", "slettede beskeder", "soppel",
            "roskakori", "poistetut", "poistetut viestit", "poistetut kohteet",
            "ruslafata", "rusl", "eytt atridi",
            "kosz", "elementy usuniete", "usuniete", "kosz na smieci",
            "kos", "odstranena posta", "odstranene", "odstranene polozky", "smazane", "smazana posta",
            "vymazane", "odstranene spravy",
            "kuka", "lomtar", "torolt elemek", "torolt", "torolt uzenetek",
            "cos de gunoi", "gunoi", "elemente sterse", "sterse", "mesaje sterse",
            "кошче", "изтрити", "изтрити елементи",
            "корзина", "удаленные", "удаленные письма", "удаленная почта",
            "кошик", "видалені", "видалена пошта", "смітник",
            "отпад", "избрисане ставке", "smece", "otpad", "obrisano", "izbrisane stavke", "kanta za smece",
            "izbrisano", "izbrisani elementi", "smeti",
            "siuksline", "siuksliadeze", "istrinti", "istrinti elementai",
            "atkritne", "miskaste", "dzestie", "izdzestie vienumi",
            "prugikast", "kustutatud", "kustutatud kirjad", "kustutatud uksused",
            "καδοσ", "καδοσ απορριμματων", "διαγραμμενα", "απορριμματα", "διεγραμμενα στοιχεια", "διαγραμμενα στοιχεια",
            "cop", "cop kutusu", "silinmis", "silinmis ogeler", "silinenler",
            "paperera", "elements suprimits",
            "zakarrontzia",
            "سلة المهملات", "المهملات", "المحذوفة", "العناصر المحذوفة",
            "אשפה", "פח אשפה", "פריטים שנמחקו", "נמחקו",
            "زباله‌دان", "زباله دان", "سطل زباله", "حذف‌شده", "حذف شده",
            "ट्रैश", "रद्दी", "हटाए गए",
            "ถังขยะ", "ขยะ", "รายการที่ถูกลบ", "จดหมายที่ลบ",
            "thung rac", "da xoa", "muc da xoa",
            "sampah", "tempat sampah", "item terhapus", "item dipadam", "tong sampah",
            "已删除", "已删除邮件", "废纸篓", "回收站", "已刪除", "刪除的郵件", "垃圾桶", "已刪除的郵件", "已删除的邮件",
            "ゴミ箱", "ごみ箱", "削除済みアイテム", "削除済み", "削除済みメール",
            "휴지통", "지운편지함", "지운 편지함", "삭제된 항목",
        ],
    }
}

/// Reads a folder name. IMAP spells everything beyond ASCII in its own form of UTF-7 (RFC 3501, 5.1.3).
fn decode(name: &str) -> String {
    const CODE: GeneralPurpose = GeneralPurpose::new(&IMAP_MUTF7, NO_PAD.with_decode_allow_trailing_bits(true));
    let mut text = String::with_capacity(name.len());
    let mut rest = name;
    while let Some((before, coded)) = rest.split_once('&') {
        let Some((code, after)) = coded.split_once('-') else { return name.into() };
        text.push_str(before);
        if code.is_empty() {
            text.push('&');
        } else {
            let Ok(bytes) = CODE.decode(code) else { return name.into() };
            let units = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair));
            text.extend(char::decode_utf16(units).map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER)));
        }
        rest = after;
    }
    text.push_str(rest);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Listed {
        Listed { name: name.into(), delimiter: Some("/".into()), selectable: true, ..Listed::default() }
    }

    fn marked(name: &str, role: FolderRole) -> Listed {
        Listed { role: Some(role), ..folder(name) }
    }

    fn roles(listed: &[Listed], gmail: bool) -> Vec<(FolderRole, String)> {
        assign(listed, gmail).into_iter().map(|found| (found.role, found.name)).collect()
    }

    #[test]
    fn the_server_knows_better_than_the_name() {
        let listed = [
            folder("INBOX"),
            folder("Sent"),
            marked("Gesendete Objekte", FolderRole::Sent),
            marked("Second Sent", FolderRole::Sent),
            folder("Papierkorb"),
            folder("Projects/Archive"),
            Listed { selectable: false, ..folder("Drafts") },
        ];
        assert_eq!(
            roles(&listed, false),
            [
                (FolderRole::Inbox, "INBOX".into()),
                (FolderRole::Sent, "Gesendete Objekte".into()),
                (FolderRole::Bin, "Papierkorb".into())
            ]
        );
    }

    #[test]
    fn all_mail_is_the_archive_only_at_gmail() {
        let all = Listed { all: true, ..folder("[Gmail]/All Mail") };
        let listed = [folder("INBOX"), all.clone(), marked("[Gmail]/Spam", FolderRole::Spam)];
        let found = assign(&listed, true);
        assert!(found.iter().any(|folder| folder.role == FolderRole::Archive && folder.all));
        assert!(!roles(&listed, false).iter().any(|(role, _)| *role == FolderRole::Archive));
        let bridge = [folder("INBOX"), all, marked("Archive", FolderRole::Archive)];
        assert_eq!(roles(&bridge, false)[1], (FolderRole::Archive, "Archive".into()));
    }

    #[test]
    fn names_in_many_languages() {
        use FolderRole::*;
        for (name, role) in [
            ("Entw&APw-rfe", Drafts),
            ("&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-", Sent),
            ("INBOX/&AMk-l&AOk-ments envoy&AOk-s", Sent),
            ("&kAFP4W4IMH8-", Sent),
            ("&V4NXPpCuTvY-", Spam),
            ("G&APY-nderilmi&AV8- &ANY-&AR8-eler", Sent),
            ("&1zTJwNG1-", Bin),
            ("Archiwum", Archive),
            ("KOSZ", Bin),
            ("&A5oDrAO0A78Dwg-", Bin),
        ] {
            assert_eq!(roles(&[folder(name)], false), [(role, name.to_owned())], "{} is {}", name, decode(name));
        }
        assert!(roles(&[folder("Recipes"), folder("a&b")], false).is_empty());
        assert_eq!(decode("R&-D &broken"), "R&-D &broken");
        assert_eq!(decode("R&-D"), "R&D");
    }

    #[test]
    fn no_name_has_two_jobs() {
        let mut seen = std::collections::HashMap::new();
        for role in FolderRole::ALL {
            for name in names(role) {
                assert_eq!(fold(name), *name, "write it folded");
                if let Some(other) = seen.insert(*name, role) {
                    assert_eq!(other, role, "{name}");
                }
            }
        }
    }

    #[test]
    fn new_folders_go_where_the_others_are() {
        let dotted = |name: &str| Listed { delimiter: Some(".".into()), ..folder(name) };
        assert_eq!(new_name(&[dotted("INBOX"), dotted("INBOX.Sent")], FolderRole::Archive), "INBOX.Archive");
        assert_eq!(new_name(&[dotted("INBOX"), dotted("INBOX.Sent"), dotted("Work")], FolderRole::Archive), "Archive");
        assert_eq!(new_name(&[dotted("INBOX")], FolderRole::Bin), "Trash");
    }
}
