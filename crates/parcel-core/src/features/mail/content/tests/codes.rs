//! Which code somebody has to type in, and what only looks like one.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::code::find;
use super::*;

/// The languages of Parcel.
const LANGUAGES: &str = "ar bg ca cs da de el en es fa fi fr he hi hr hu id it ja ko nb nl pl pt-BR pt-PT ro ru sk sv th tr \
                         uk vi zh-Hans zh-Hant";

/// Language | code | subject | text. ` / ` is a line break, ` // ` an empty line.
const WITH_CODE: &str = "
en | 482913 | Your Nordbank verification code | We received a request to access your account. Your verification code is: // 482913 // If you did not ask for it, ignore this mail.
en | 482913 | 482913 is your Nordbank code | Hi Ana, // Someone tried to sign up with this address. If it was you, enter this confirmation code: // 482913
en | 482913 | Verify your address | G-482913 is your Nordmail verification code.
en | F7K2P | Access from a new computer | Here is the guard code you need to log in to account ana_b: // F7K2P // The attempt came from 203.0.113.5 (DE).
en | 482913 | Please verify your device | To complete the sign in, enter the verification code. // Device: Firefox on Linux / Verification code: 482913
en | KXD-RWP | Nordchat confirmation code: KXD-RWP | Your confirmation code is below. Enter it in your open window. // KXD-RWP // Did not request this mail? Ignore it.
en | 482913 | Verify your new account | Please use the following One Time Password (OTP): // 482913 // Do not share this OTP with anyone.
en | 7731 | Your sign-in code | Enter this code to sign in / 7731 / This code will expire in 15 minutes.
en | 482913 | 482913 – Your Klangwelt login code | Log in with the code from the subject. It is only valid for 20 minutes.
en | 7731 | Welcome aboard | Your Fahrdienst code is 7731. Never share this code.
en | 4821 | Your parcel is waiting | Order 778899 has arrived at locker 145, 12 Harbour Street. Pickup code: 4821. Collect it within 3 days.
en | 482913 | Reset your password | Your password reset code is 482 913 and works for 30 minutes.
en | 482913 | Nordbank | Use 482913 as your verification code. It expires in 5 minutes.
en | X7K2PQ | Sign in to Studio | Your one-time code: X7K2PQ
en | 48291375 | Two-factor authentication | Your two-factor code is 4829-1375.
en | 7731 | Your new card | Your card is on its way. The PIN is 7731. Learn it by heart and delete this mail.
en | WDJB-MJHT | Connect your television | Enter this code on your television to sign in: // WDJB-MJHT
en | 482913 | Your access code | Hello Ana, / 482913 / Thanks, / Nordbank
en | 482913 | Confirm your payment | You are paying 1,250.00 EUR to Shopix. To confirm, enter the security code 482913. Card ending in 5521.
en | 482913 | Your code | To confirm your phone number, enter this code: 482913. Questions? Call 0800 1234.
en | 482913 | Sign in to Nordbank | Your verification code for signing in to Nordbank Online Banking is / 482913. It is valid for ten minutes.
en | 482913 | Your verification code | Your verification code for order 4711 is 482913.
en | 4821 | Your door code | Hi Ana, the door PIN for your stay is 4821. It works from 3 pm.
en | 482913 | Your login request | To log in, type 482913 when asked.
en | 482913 | Nord: 482913 is your security code | -
en | 4829137 | Hello from Nord | Here's your code, Ana! // 4829137 // It's good for the next 30 minutes.
en | 482913 | Your Kite Store verification code | Use verification code 482913 to finish your purchase of 1500 USD. Order no. 773104.
en | 90412 | Device authorization | Your device authorization code is 90412
en | 482913 | Finish creating your account | You're almost there! Copy and paste this code: // 482913
en | X7K2PQ | Password reset | Reset code: X7K2PQ. Expires 30 Dec 2026, 10:15 UTC.
en | 7H4K-92QX | Activate your TV | Go to x.example/activate and enter code 7H4K-92QX to sign in on your TV.
en | 482913 | Email change | You asked us to change your email to ana@parcel.example. // Confirm the change with the 6-digit code 482913.
en | 048213 | Your bank | OTP 048213 for txn of INR 1,500.00 at KITE STORE on card XX7731. Valid till 09:51. Do not share OTP.
en | 7K2P-X9QM | Confirm your device | Use code 7K2P-X9QM to authorize this device. The code expires in 15 minutes.
en | X7K2PQ | Your Nord login | Verification Code // X7K2PQ // Please note that this code is only valid for 5 minutes.
en | 482913 | Your account verification | Verification Code: 482913. / Customer ID: 77310448 / Need help? Quote 7731904.
en | 482913 | Confirm it's you | Enter code / 482913 / on the sign-in page.
en | 0482 | Security check | Your security PIN: 0482 (valid 5 min)
en | 48291377 | Token | Your authentication token is 48291377
en | 482913 | Access code for your documents | Bo shared a document with you. Your access code is 482913.
en | ABX-392 | Invite | Your sign-in code is ABX-392.
en | 48291 | Your code is 48291 | Hey ana, // here's the code you asked for. // Cheers
en | 482913 | New device sign-in | We need to verify your identity. Code: 482913. It's valid for 5 min. If you have questions about order 7731904 reply to this mail.
en | 4829137 | Confirm your bank transfer | You are about to send 1,500.00 EUR to Bo. Approve with TAN 4829137. Never pass on a TAN.
en | ZK4-9QP | Your event login | Use access code ZK4-9QP to log in to the exhibitor portal.
en | 482913 | Workspace invitation | Bo invited you to Nordspace. To join, enter this code on the sign-up page: 482913
en | 48291 | Your locker is open | Your parcel is in locker 14. Pickup code: 48291. You have until 2 January.
en | 482913 | Unlock your account | Your account is locked. Your unlock code is 482913.
en | 8K3F-2MZQ | Authorize Nord CLI | Your one-time code: 8K3F-2MZQ. Open https://x.example/device and paste it.
en | 482913 | Your code:482913 | Code:482913. Do not share it.
en | 482913 | Fwd: Your code | ---------- Forwarded message --------- / From: Nord <no-reply@nord.example> / Date: Wed, 30 Dec 2026 / Subject: Your code / To: <ana@parcel.example> // Your verification code is 482913.
en | 773104 | New code | Your verification code is 773104. / The code 482913 no longer works.
en | 482913 | Forgot your password? | Use this code to choose a new password: // 482913
en | 482913 | Kite | Use 482913 to change your password.
en | 482913 | Kite | Your verification code for login 77310448 is 482913.
en | 482913 | Kite | Verification code for login 77310448 // 482913
en | 482913 | Kite | Please enter the following code to complete your / registration: 482913
en | 482913 | Kite | To finish signing in, please enter the verification code / below: 482913
en | 482913 | Kite | The code you need to confirm your new address in the Kite / app is 482913.
en | 482913 | Kite | Hello, 482913 is your / verification code for Kite.
en | 4829 | Kite | Your Kite code is 4829. Never share it.
en | 482913 | Kite code: 482913 | Enter it in the app.
en | 482913 | Kite | Your verification code for kite.example is 482913
en | 482913 | Kite | Your verification code for your Kite ID is 482913.
en | 482913 | Confirm your email | Your confirmation code: 482913 // Free delivery on orders over $50
en | 482913 | Confirm your email | Your confirmation code: 482913 // Order hotline 0800 1234
en | 482913 | Confirm your email | Your confirmation code: 482913 // Track your order in the app.
en | 482913 | Confirm your email | Your confirmation code: 482913 // You will get order updates and offers at this address.
en | 482913 | Kite | Confirm your email with the code 482913 and get your voucher.
en | 482913 | Kite | Enter this code to confirm your email and get 10% off your first order: // 482913
en | 482913 | Kite | Your code to approve the payment of 48.29 GBP is 482913.
en | 482913 | Kite | Use the code 482913 to confirm the payment of 48.29 USD to Kite Store.
en | 4829 | Your parcel is ready | Use the code 4829 to collect your parcel.
en | 4829 | Your parcel is ready | Show the code 4829 to collect your package.
en | 4829 | Your parcel is ready | Use the code 4829 to pick it up.
en | 4829 | Your order is ready | Collection PIN: 4829 / Order: 7731904
en | 4829 | Your parcel is ready | PIN: 4829 / Order: 7731904
en | 4829 | Your order is ready | Your PIN to collect the parcel is 4829. / Order: 7731904
en | 482913 | Kite | Your activation PIN for order 7731904 is 482913
en | 482913 | Your Kite login code | If your browser asks for a verification code, enter 482913
en | 482913 | Kite | If your browser asks for a verification code enter 482913
en | 482913 | Kite | When prompted for a code, type 482913.
en | 482913 | Your verification code | Hi Ana, you asked for a verification code. Here it is: 482913
en | 482913 | Your verification code | Please enter: 482913
en | 482913 | Your verification code | Please use 482913 to continue.
en | 482913 | Your verification code | Here it is: 482913
en | 482913 | Kite | Use 482913 to sign in to your account.
en | 482913 | Kite | Use 482913 to log in.
en | 482913 | Kite | Use 482913 to verify your account.
en | 482913 | Kite | Use 482913 to reset your password.
en | 482913 | Your sign-in code | Enter 482913 on the sign-in page.
en | 482913 | Your sign-in code | Enter 482913 on the page to verify your address.
en | 482913 | Kite | Use this code to finish setting up your account: // 482913
en | 482913 | Kite | Your code is 482913. It is valid until 22:25.
en | 482913 | Kite | Your code is 482913. It is valid for 60 seconds.
en | 482913 | Kite | Your code is 482913. Do not give it to anyone.
en | 482913 | Kite | Your code is 482913. If this wasn't you, ignore this mail.
en | 482913 | Kite | Your 6-digit code is 482913
en | 482913 | Your code | 482913
en | 482913 | Your code | Hi Ana, // 482913 // Thanks
en | 482913 | Kite verification code (482913) | Hello Ana
en | 482913 | Kite | Your verification code is (482913).
en | 482913 | Klangwelt code | ---------- Forwarded message --------- / From: Nord <no-reply@nord.example> / Date: Wed, 30 Dec 2026 / Subject: Your code / To: <ana@parcel.example> // Your verification code is 482913.
en | 482913 | New login | New login / From: Berlin / Device: Chrome / Verification code: 482913
en | 482913 | Kite | You're sending money / From: Current account / To: Bo Hart / Amount: 250.00 EUR / Verification code: 482913
en | 482913 | Kite | Your verification code: // 482913 Copy
en | 482913 | Kite | Your verification code: 482913 NEVER share it.
en | 482913 | Kite | Your verification code is 482913 NOT valid after 10 minutes
en | 48291 | FB-48291 is your Nordbook confirmation code | -
en | dkfmz-gjsoe | Your login code | Enter this login code. It is valid for 5 minutes: // dkfmz-gjsoe
en | k7xwpqdr | Your confirmation code is k7xwpqdr | Enter this single-use code to complete the login: // k7xwpqdr
en | 482913 | Kite | Your one-off code: 482913
en | 482913 | Kite | Your multifactor code: 482913
en | 482913 | Kite | Your approval code: 482913
en | 482913 | Kite | Your pairing code: 482913
en | 482913 | Kite | Your bypass code: 482913
en | 482913 | Verify your email | Please enter these 6 digits in the app: // 482913
en | 482913 | Verify your email | Enter the 6 digits below: // 482913
en | 482913 | Verify your email | Please enter this number in the app: // 482913
en | 482913 | Kite | Confirm your email / 482913 / Enter it in the app.
en | 482913 | Kite | 482913 // Enter it in the app to finish signing in
en | 482913 | Kite | Your authentication number is 482913.
en | 482913 | Kite | Your verification number is 482913.
en | 482913 | Kite | Your verification code for Kite Inc. is 482913.
en | 482913 | Kite | Your verification code for Kite! is 482913.
en | 4711 | Saturday | The door code is 4711.
en | 4711 | Saturday | The gate code is 4711
en | 4711 | Saturday | The code for the door is 4711
en | 482913 | Your Kite Card verification code | Hi Ana, // Use 482913 to add your card ending 7731 to Kite Wallet. // It expires in 30 minutes.
en | 482913 | Welcome to Kite! Please confirm your email | Hi Ana, / Welcome to Kite! / To finish setting up your account, please confirm your email address. / Your code / 482913 / The code is valid for 24 hours. / Get the app: App Store | Google Play / © 2026 Kite Inc. 4829 Example Ave, Suite 1200, Springfield, IL 62704
en | 482913 | Your verification code | Your verification code is below. / 482913 / Thank you, / Kite Support // Follow us: Nordbook / Twitter / Instagram // Kite Ltd, Registered in England No. 04829137, VAT GB482913771
en | 4829 | Your parcel locker code | Locker: Example Street 12 / Compartment: 14 / Code: 4829 / Pick up before: 5 January
en | 712086 | Kite | Your code: 712086 // For security reasons this code is only valid for 10 minutes. // Kite Inc., Springfield, IL / 62704 / USA
en | 482913 | Kite | Login code for Kite / Hi Ana, / 482913 / Thanks
en | 482913 | Kite | Here's the code you requested, Ana: 482913
en | 482913 | Your sign-in | Here is the code for your account / 482913
en | 482913 | Your appointment | Please confirm your email address. / Your confirmation code: 482913
en | 482913 | Confirm your booking | Confirmation code: 482913 / Enter it on the page.
en | 482913 | Kite | Your confirmation code: 482913 / Start your free trial today.
en | 482913 | Confirm your email | Your confirmation code: 482913 // Get 3 months free.
en | 482913 | Your access code | Your access code is 482913. / Works best in a modern browser.
en | 482913 | Your confirmation code | Your confirmation code is 482913. / New: dark mode is here!
en | 482913 | Your access code | Your access code is 482913. / The moderation team
en | 773104 | Re: Login | The verification code 482913 has expired. Your new code: 773104
en | 482913 | Kite | Enter the verification code 482913 if the link does not work.
en | 482913 | Kite | Your verification code 482913 will no longer be valid after 10 minutes.
en | 482913 | Kite | The verification code 482913 is no longer valid after 10 minutes.
en | 4829 | Your booking | Your door code is 4829.
en | 4829 | Your stay | Check-in is from 3 pm. / The lockbox code is 4829.
en | 6140 | Everything for your stay | Check-in / Fri 14 Feb, from 15:00 / Check-out / Mon 17 Feb, until 11:00 / Door code / 6140 / Total / 250.00 EUR
en | 482913 | Your Kite code | Here's your code: 482913 / Kite Ltd, 14 Harbour Street, London
en | 482913 | Your Kite code | Hi Ana, // here's your code: // 482913 // Need help? Contact support.
en | 4829 | Your booking | Your door PIN is 4829.
en | 482913 | Your Kite code | Here's your code: 482913 / Kite Ltd, 14 Harbour Lane, London
en | 482913 | Your access code | Your access code is 482913. / Kite, Museum of Modern Things
en | 482913 | Your access code | Your access code is 482913. / Motel Kite, Springfield
en | 482913 | Sign in to Kite | You requested a login code for Kite. It expires in 10 minutes. // 482913
en | 482913 | Welcome to Kite | You need a verification code to activate your account. It is valid for 24 hours. // 482913
en | 482913 | Kite | A login code was requested for account 77310448. It expires in 10 minutes. Never share it. // 482913
en | 482913 | Kite | You requested a login code for Kite. // Here it is: // 482913
en | 482913 | Kite | Your verification code is ready. // Hi Ana, // 482913
en | 482913 | Your code: 482913 | The code is valid for 10 minutes. // Around the clock / 4821
en | 4829 | Your booking | The code for the front door: 4829
en | 482913 | Kite | Enter this code to verify +44 7700 900118 / 482913
en | 482913 | Your verification code | We are verifying +1 (555) 555-0118 / 482913
en | 482913 | Your login code | Requested on 01/05/2027 / 482913
en | 482913 | Kite | Your verification code: 482913 // If the code 482913 has expired, request a new one.
de | 482913 | Dein Bestätigungscode | Hallo Ana, // dein Bestätigungscode lautet 482913. Er ist 10 Minuten gültig.
de | 482913 | Einmalkennwort | Verwenden Sie das folgende Einmalkennwort (OTP), um Ihre Adresse zu bestätigen: // 482913 // Geben Sie es nicht weiter.
de | 482913 | Ihre TAN | Ihre TAN für die Überweisung von 250,00 EUR lautet 482913. Kontonummer 12345678.
de | 4821 | Deine Sendung liegt bereit | Sendungsnummer 778899 / Packstation 145, 10115 Berlin / Abholcode: 4821 / Abholbar bis 05.01.2027
de | 482913 | Sicherheitscode | Ihr Sicherheitscode: 482 913
de | 7731 | Ihre neue PIN | Ihre Kundennummer ist 556677. / Ihre PIN lautet 7731.
de | 482913 | Anmeldung bei Nordbank | Gib den Code 482913 in der App ein, um dich anzumelden.
de | 482913 | Sicherheitscode | Ihr Einmalpasswort (OTP) für die Kartenzahlung bei Kite Store über 48,29 EUR lautet 482913.
de | 4829 | Ihre PIN zur Abholung | Ihr Paket ist da. Mit der PIN 4829 öffnen Sie das Fach.
de | 482913 | Bitte bestätige deine Anmeldung | Hallo Ana, / um dich anzumelden, gib bitte folgenden Code ein: / 482913 / Der Code verfällt nach 10 Minuten. / Dein Nord-Team
de | 48291377 | Freischaltcode | Sehr geehrte Frau Lind, / Ihr Freischaltcode: 4829 1377 / Bitte bewahren Sie ihn auf.
de | 482913 | Dein Code: 482913 | Hallo, // dein Code lautet 482913. // Bis bald, dein Nord-Team
de | 482913 | Ihre mTAN | mTAN 482913 für die Zahlung von 48,29 EUR an Kite Store.
de | 4829 | Abhol-PIN | Ihre Abhol-PIN lautet: 4829. Filiale Hauptstr. 12, 10827 Berlin. Sendungsnr. 773190448213.
de | 482913 | Zwei-Faktor-Authentifizierung | Dein Authentifizierungscode / 482913 / Gib ihn nicht weiter.
de | 482913 | Einmalcode | Ihr Einmalcode für die Freigabe der Zahlung über 1.500,00 EUR ist 482913.
de | 482913 | Dein Einmal-Code | Hey Ana, // hier ist dein Einmal-Code zum Einloggen: // 482913
de | 4829 | Lieferung in die Paketbox | Dein Paket wartet in Fach 14. Öffne es mit dem Code 4829. Abholung bis 02.01.2027.
de | 48291377 | Geräteaktivierung | Aktivierungscode: 48291377 / Gerät: Pixel 8 / Bitte innerhalb von 24 Stunden eingeben.
de | 482913 | Ihr Code | Ihr persönlicher Sicherheits-Code lautet 482913 (gültig bis 10:51 Uhr).
de | x7k2pq | Anmeldung | Ihr Anmeldecode lautet: // x7k2pq
de | 482913 | Passwort vergessen? | Hier ist dein Code, um ein neues Passwort zu vergeben: // 482913
de | 482913 | Kite | Ihr Bestätigungscode zur Anmeldung 7731904 lautet 482913.
de | 482913 | Kite | Ihre TAN für den Zugang 77310448 lautet 482913.
de | 482913 | Kite | Bitte geben Sie für die Anmeldung den folgenden Code / ein: 482913
de | 482913 | Kite | Guten Tag, 482913 ist Ihr / Bestätigungscode für Kite.
de | 482913 | Bestätige deine E-Mail-Adresse | Dein Bestätigungscode: 482913 // Kostenloser Versand ab 50 € Bestellwert
de | 4829 | Dein Paket ist da | Mit dem Code 4829 kannst du dein Paket abholen.
de | 4829 | Dein Paket ist da | Öffnungscode: 4829
de | 4829 | Dein Paket ist da | Dein Code zum Öffnen des Fachs: 4829
de | 4829 | Deine Bestellung | Deine Bestellung 7731904 ist abholbereit. PIN: 4829
de | F7K2P | Dein Kite-Account: Zugriff von einem neuen Computer | Hier ist der Kite-Guard-Code, den du benötigst, um dich mit dem Account ana_b anzumelden: // F7K2P
de | 482913 | Kite | Hier ist der Code, den Sie benötigen, um sich anzumelden: 482913
de | 482913 | Kite | Nutze den Code 482913, um dich einzuloggen.
de | 482913 | Kite | Nutzen Sie den Code 482913, um die Zahlung freizugeben.
de | 482913 | Kite | Sie haben einen Bestätigungscode angefordert. Hier ist er: 482913
de | 482913 | Kite | Bitte tragen Sie den Code 482913 ein.
de | 482913 | Kite | Ihr Code ist 482913. Er ist bis 22:25 Uhr gültig.
de | 482913 | Dein Code | Hallo Ana, // 482913 // Dein Kite-Team
de | 482913 | Kite | Ihr Verifizierungscode (482913) ist 10 Minuten gültig.
de | 482913 | Neue Anmeldung | Neue Anmeldung / Von: Berlin / Gerät: Chrome / Zeit: 22:15 / Bestätigungscode: 482913
de | 482913 | Kite | Dein Bestätigungscode: // 482913 KOPIEREN
de | 482913 | Kite | Prüfcode: 482913
de | 482913 | Kite | Ihr Zahlencode: 482913. Geben Sie ihn in der App ein.
de | 482913 | E-Mail bestätigen | Gib diese Zahl in der App ein: // 482913
de | 4711 | Samstag | Der Türcode ist 4711
de | 4711 | Samstag | Der Code für die Haustür ist 4711
de | 482913 | Zugriff bestätigen | Jemand möchte sich mit deinem Konto anmelden. Bist du das? Dann gib 482913 in der App ein.
de | 482913 | Bestätige deine Anmeldung | Hallo Ana, / vielen Dank für deine Registrierung. / Dein Bestätigungscode: / 482913 / Der Code ist 24 Stunden gültig. / Kite SE, Musterstr. 12, 10115 Berlin, Amtsgericht Charlottenburg HRB 48291 B / Tel.: 030 48291377
de | 482913 | 2FA | 2FA-Code: 482913
de | 712086 | Kite | Ihr Bestätigungscode: 712086 // Der Code ist aus Sicherheitsgründen nur 10 Minuten gültig. // Sie erreichen uns unter 0800 555 / 4821.
de | 712086 | Ihr Bestätigungscode | Ihr Bestätigungscode: // 712086 // Der Code ist aus Sicherheitsgründen nur 10 Minuten gültig. // Sie erreichen uns unter +49 (0)30 / 4829.
de | 712086 | Kite | Ihr Code: 712086 // Der Code ist aus Sicherheitsgründen nur 10 Minuten gültig. // Kite GmbH, Postfach / 10115 / Berlin
de | 47193826 | Passwort zurücksetzen | Ihr Code: 4719 3826 // Geben Sie den Code auf der Seite ein, auf der Sie das Zurücksetzen gestartet haben. Der Code ist 60 Minuten gültig. // Hauptsitz Berlin, Amtsgericht Berlin, HRB / 7666
de | 604718 | Ihr Bestätigungscode | Ihr Bestätigungscode lautet: / 604718 / Der Sicherheitscode ist 5 Minuten gültig. / Hilfe: / 116 116
de | 482913 | Kite | Ihr Bestätigungscode: 482913 / Der Code ist aus Sicherheitsgründen nur 5 Minuten gültig. / Berater: / 4821
de | 4821 | Dein Paket ist da | Dein Abholcode für Fach 05 / 4821
de | 482913 | Kite | Gib diesen Code ein, um dich anzumelden: 482913
de | 482913 | Kite | Verwende diesen Code, um dich anzumelden: 482913
de | 482913 | Kite | Verwende diesen Code, um die Zahlung freizugeben: 482913
de | 482913 | Kite | Hier ist der Code, den du angefordert hast: 482913
de | 482913 | Bestätigungscode | Geben Sie diesen Code ein, um die Anmeldung bei Kite abzuschließen: 482913 // Dieser Code ist 5 Minuten lang gültig.
de | 482913 | Kite | Dein Bestätigungscode lautet 482913. / Deine Redaktion
de | 482913 | Kite | Dein Bestätigungscode lautet 482913. / Kite GmbH, verantwortlich für dieses Internetangebot
de | 482913 | Kite | Ihr Bestätigungscode für die Abbestellung: 482913
de | 482913 | Terminbuchung bestätigen | Ihr Bestätigungscode: 482913 / Geben Sie ihn auf der Seite ein.
de | 482913 | Terminbuchung bestätigen | Ihr Bestätigungscode: / 482913 / Bitte geben Sie diesen Code auf der Seite ein.
de | 482913 | Kite | Ihr Code zur Terminbestätigung: 482913. Er ist 30 Minuten gültig.
de | 482913 | Kite | Ihr Zugangscode für den Online-Kurs: 482913
de | 482913 | Ihr Termin | Ihr Zugangscode für den Termin: 482913
de | 712086 | Ihr Freischaltcode | Ihr Freischaltcode lautet 712086. / Sie erreichen uns kostenlos unter 0800 5550 118.
de | 7120 | Ihre PIN | Ihre PIN lautet 7120. / Rufen Sie uns kostenlos an: 0800 5550 118
de | 482913 | Kite | Dein Bestätigungscode: 482913 / Danach kannst du Kite kostenlos nutzen.
de | 482913 | Kite | Ihre SMS-TAN lautet 482913.
de | 482913 | Kite | Ihre SMS-TAN: 482913
de | 482913 | Kite | Ihr Sicherheitscode (SMS-TAN): 482913
de | 482913 | Kite | Ihre mobileTAN lautet 482913.
de | 482913 | Kite | Ihre mobile TAN lautet 482913.
de | 712086 | Ihr Freischaltcode | Ihr Freischaltcode lautet 712086. / Er ist 24 Stunden gültig. Bei Fragen sind wir telefonisch für Sie da.
de | 712086 | Ihr Zugangscode | Ihr Zugangscode lautet 712086. / Geben Sie ihn nie telefonisch weiter.
de | 7120 | Ihre neue PIN | Ihre PIN lautet 7120. / Bei Fragen erreichen Sie uns telefonisch unter 040 5550-1180.
de | 482913 | Dein Bestätigungscode | Dein Bestätigungscode lautet 482913. // Viele Grüße / Dein Team von Kite Mode
de | 773104 | AW: Login | Der Bestätigungscode 482913 ist abgelaufen. Ihr neuer Bestätigungscode: 773104
de | 482913 | Kite | Ihr Bestätigungscode 482913 läuft in 10 Minuten ab.
de | 482913 | Kite | Ihr Bestätigungscode 482913 ist nur einmal gültig und kann nicht wiederverwendet werden.
de | 482913 | Kite | Ihr Bestätigungscode 482913 ist nach 10 Minuten ungültig.
de | 4829 | Ihre Buchung | Ihr Türcode lautet 4829.
de | 4829 | Ihr Aufenthalt | Ihr Türcode lautet 4829.
de | 4829 | Ihr Mietwagen | Ihre Reservierung ist bereit. / Ihr Code für den Schlüsseltresor: / 4829
de | 4829 | Ihre Buchung | Der Code für die Schlüsselbox ist 4829.
de | 4829 | Raum für die Besprechung | Hallo Ana, / der Türcode ist 4829.
de | 482913 | Dein Kite-Code | Hier ist dein Code: 482913 / Dein Kite-Kundenservice
de | 482913 | Kite | Ihre TAN für die Zahlung von 1250,- EUR lautet 482913.
de | 482913 | Kite | Ihre TAN für die Zahlung von 1.250,-- EUR lautet 482913.
de | 482913 | Dein Kite-Code | Hier ist dein Code: 482913 / Dein Kite-Team
de | 482913 | Kite | Dein Code: 482913 // Melde dich mit diesem Code an. Er läuft in 10 Minuten ab. // Telefon: 0800 555 / 4821
de | 4829 | Samstag | Ihr Türcode lautet 4829.
de | 482913 | Kite | Ihre TAN für 250,- € ist 482913.
de | 482913 | Kite | Ihr Sicherheitscode: 482913, - geben Sie ihn nicht weiter.
de | 482913 | Anmeldung bei Kite | Sie haben einen Anmeldecode angefordert. Er ist 10 Minuten gültig. // 482913
de | 482913 | Kite | Sie haben einen Anmeldecode angefordert. // Hallo Ana, // 482913
de | 482913 | Kite | Dein Anmeldecode ist 10 Minuten gültig. // Hallo Ana, // 482913 // Kite GmbH / Ring 5 / 10115 / Berlin
de | 482913 | Kite | Ihr Bestätigungscode ist da! // Hallo Ana, // 482913
de | 482913 | Kite | Ihr Code: 482913 // Der Code ist 10 Minuten gültig. // Rund um die Uhr / 4821
de | 482913 | Kite | Dein Code zur Anmeldung 482913 ist 10 Minuten gültig. // Rund um die Uhr / 4821
de | 4829 | Ihre Buchung | Türcode: 4829
de | 4829 | Ihre Buchung | Code für die Haustür: 4829
de | 482913 | Buchung bestätigen | Ihr Bestätigungscode: 482913 / Gib den Code in der App ein, um deine Buchung zu bestätigen.
de | 482913 | Dein Bestätigungscode | Dein Bestätigungscode für +49 151 5551180 / 482913
de | 482913 | Dein Abholcode | Packstation 012 / 482913
de | 482913 | Kite | Ihr Autorisierungscode für die Abbuchung von 49,90 EUR lautet 482913.
de | 482913 | Kite | Ihr Bestätigungscode: 482913 // Falls der Code 482913 nicht funktioniert, fordern Sie einen neuen an.
de | 482913 | Kite | Ihr Bestätigungscode: 482913 // Wenn der Code 482913 abgelaufen ist, fordern Sie einen neuen an.
fr | 482913 | Votre code de vérification | Bonjour, // Voici votre code de vérification : // 482913 // Il expire dans 10 minutes.
fr | 482913 | Connexion à Nordbank | 482913 est votre code de connexion. Ne le communiquez à personne.
fr | 4821 | Votre colis est arrivé | Commande n° 778899 / Votre code de retrait : 4821 / Point relais, 12 rue du Port, 75011 Paris
fr | 482913 | Paiement en ligne | Votre code confidentiel est le 482913 pour valider votre paiement de 48,29 EUR chez Kite.
fr | 4821 | Colis disponible | Votre colis XY482913775FR vous attend. Présentez le code 4821 au relais avant le 06/01/2027.
fr | 482913 | Votre code | Votre code n°482913 est valable 10 minutes.
fr | 482913 | Mot de passe oublié | Voici votre code pour choisir un nouveau mot de passe : // 482913
fr | 482913 | Kite | Votre code pour l'accès 77310448 est 482913.
fr | 482913 | Kite | Votre code de vérification pour Kite est le 482913.
fr | 482913 | Kite | Pour continuer, saisissez le code de sécurité / suivant : 482913
fr | 482913 | Kite | Utilisez le code 482913 pour confirmer le paiement de 48,29 EUR à Kite Store.
fr | 4829 | Votre colis est arrivé | Présentez le code 4829 pour retirer votre colis.
fr | 482913 | Kite | Votre code pour accéder à votre compte est 482913
fr | 482913 | Kite | Renseignez le code 482913.
fr | 482913 | Kite | Code de contrôle : 482913
fr | 482913 | Activez votre compte | Il ne vous reste plus qu'à saisir ce code dans l'application : 482913
fr | 482913 | Confirmez votre adresse e-mail | Bonjour, / Pour terminer votre inscription, entrez ce code : / 482913 / Kite SAS, 12 rue de l'Exemple, 75011 Paris – RCS Paris 482 913 771
fr | 482913 | Kite | Entrez ce code, pour vous connecter : 482913
fr | 4829 | Votre réservation | Code de la porte : 4829
fr | 482913 | Bienvenue chez Kite | Vous avez besoin d'un code de vérification pour activer votre compte. Il est valable 24 heures. // 482913
fr | 482913 | Votre code de connexion | Demandé le 01/05/2027 / 482913
fr | 482913 | Kite | Votre code de vérification : 482913 // Si le code 482913 ne fonctionne pas, demandez-en un autre.
es | 482913 | Código de verificación | Tu código de verificación es 482913. Caduca en 10 minutos.
es | 482913 | Inicio de sesión | Introduce este código para iniciar sesión: // 482913 // No lo compartas con nadie.
es | 482913 | Tu clave dinámica | Clave dinámica: 482913 para la compra de 35,00 EUR
es | 482913 | Código de seguridad | Tu código de seguridad de un solo uso: 482 913. Nunca lo compartas.
es | 4829 | Recogida de tu paquete | Tu paquete está listo. Código de recogida: 4829. Horario: 0900-2100.
es | 482913 | ¿Has olvidado tu contraseña? | Usa este código para crear una contraseña nueva: // 482913
es | 482913 | Kite | Su código para el acceso 77310448 es 482913.
es | 4829 | Kite | Tu código de Kite es 4829. No lo compartas con nadie.
es | 482913 | Kite | Código 482913 para confirmar tu compra de 48,29 EUR en KITE STORE.
es | 4829 | Tu paquete ha llegado | Código de apertura: 4829
es | 482913 | Kite | Tu código para acceder es 482913
es | 482913 | Kite | Tu código para entrar es 482913
es | 482913 | Kite | Copia el código 482913 en la página.
es | 482913 | Kite | Tu código de verificación: // 482913 COPIAR
es | 482913 | Kite | Código de control: 482913
es | 482913 | Kite | 482913 es tu código de Kite.
es | 482913 | Verifica tu correo electrónico | ¡Gracias por registrarte! / Tu código: / 482913 / Kite S.L., Calle Ejemplo 12, 28013 Madrid
es | 482913 | Kite: comprueba tu identidad | Escribe estos 6 dígitos en la app: 482913
es | 4829 | Tu reserva | Código del portal: 4829
es | 482913 | Kite | Tu código de verificación: 482913 // Si el código 482913 ha caducado, solicita otro.
it | 482913 | Il tuo codice di verifica | Il tuo codice di verifica è 482913. Scade tra 10 minuti.
it | 482913 | Accesso al tuo conto | Inserisci il seguente codice monouso per accedere: // 482913 // Non condividerlo con nessuno.
it | 482913 | Accesso al conto | Codice OTP: 482913 per autorizzare il bonifico di 1500 euro.
it | 4829 | Il tuo pacco è pronto | Codice di ritiro: 4829 / Punto di ritiro: Tabacchi, Via Roma 5, 20121 Milano
it | 482913 | Password dimenticata? | Usa questo codice per scegliere una nuova password: // 482913
it | 482913 | Kite | Digita il codice 482913.
it | 482913 | Kite | Usa il codice 482913 per confermare il pagamento di 48,29 EUR a Kite Store.
it | 4829 | Il tuo pacco è arrivato | Codice di apertura: 4829
it | 482913 | Kite | Il tuo codice per entrare è 482913
it | 482913 | Kite | Immetti il codice 482913.
it | 482913 | Kite | Il tuo codice di verifica: // 482913 COPIA
it | 482913 | Kite | Codice di controllo: 482913
it | 482913 | Kite | Codice segreto: 482913
it | 482913 | Kite | 482913 è il tuo codice Kite.
it | 482913 | Verifica la tua e-mail | Grazie per esserti registrato! / Il tuo codice / 482913 / Kite S.r.l., Via Esempio 12, 20121 Milano, P.IVA 04829137731
it | 482913 | Kite | Il tuo codice di verifica: 482913 // Se il codice 482913 non funziona, richiedine uno nuovo.
pt-BR | 482913 | Seu código de verificação | Seu código de verificação é 482913. Ele expira em 10 minutos.
pt-BR | 482913 | Entre na sua conta | Digite este código para fazer login: // 482913 // Não compartilhe com ninguém.
pt-BR | 482913 | Código para redefinir sua senha | Digite este código para redefinir sua senha: // 482913 // Válido por 1 hora.
pt-BR | 482913 | Token de acesso | Seu token de acesso é 482913. Não compartilhe.
pt-BR | 482913 | Esqueceu sua senha? | Use este código para criar uma nova senha: // 482913
pt-BR | 4829 | Kite | Seu código do Kite é 4829. Não compartilhe com ninguém.
pt-BR | 482913 | Código de acesso kite.example | Seu código de acesso kite.example é 482913
pt-BR | 482913 | Kite | Seu código de acesso kite.com.example é 482913.
pt-BR | 482913 | Kite | Digite o código 482913 no aplicativo.
pt-BR | 482913 | Kite | Use o código 482913 para confirmar o pagamento de R$ 48,29 para Kite Store.
pt-BR | 482913 | Kite | Use o código 482913 para entrar.
pt-BR | 482913 | Kite | Informe o código 482913.
pt-BR | 482913 | Kite | 482913 é o seu código do Kite.
pt-BR | 482913 | Confirme seu e-mail | Falta pouco! Use o código abaixo para confirmar seu e-mail: / 482913 / Kite Ltda, CNPJ 48.291.377/0001-00
pt-PT | 482913 | Código de confirmação | O seu código de confirmação é: // 482913 // O código expira dentro de 10 minutos.
pt-PT | 4821 | A sua encomenda chegou | Encomenda 778899 / Código de levantamento: 4821 / Rua do Porto 12, 1100-148 Lisboa
pt-PT | 482913 | Código de confirmação | O código para confirmar a sua conta é: / 482913 / É válido durante 15 minutos.
pt-PT | 4829 | A sua encomenda chegou | Código de levantamento: 4829. Encomenda DA482913775PT.
pt-PT | 482913 | Kite | Código para repor a palavra-passe: 482913
pt-PT | 4829 | Kite | O seu código da Kite é 4829. Não o partilhe com ninguém.
pt-PT | 482913 | Kite | O seu código para aceder é 482913
nl | 482913 | Je verificatiecode | Je verificatiecode is 482913. Deze code verloopt over 10 minuten.
nl | 482913 | Inloggen bij Nordbank | Vul deze code in om in te loggen: // 482913 // Deel deze code met niemand.
nl | 4821 | Je pakket ligt klaar | Zending 778899 / Afhaalcode: 4821 / Havenstraat 12, 1012 AB Amsterdam
nl | 482913 | Bevestig je e-mailadres | Vul deze code in: / 482913 / Je code verloopt over 15 minuten.
nl | 482913 | Verificatiecode | Beste Ana, // je verificatiecode is 482913. Deel deze code met niemand.
nl | 482913 | Kite | Gebruik code 482913 om in te loggen.
nl | 482913 | Kite | Gebruik de code 482913 om in te loggen
nl | 482913 | Wachtwoord vergeten? | Gebruik deze code om een nieuw wachtwoord te kiezen: // 482913
nl | 482913 | Kite | Je betaalt 48,29 EUR aan Kite Store. Bevestig met de code 482913.
nl | 4829 | Je pakket is er | Haal je pakket op met code 4829.
nl | 4829 | Je pakket is er | Gebruik code 4829 om je pakket op te halen.
nl | 4829 | Je pakket is er | Code om de kluis te openen: 4829
nl | 482913 | Kite | Je code om je aan te melden is 482913.
nl | 482913 | Kite | Controlecode: 482913
nl | 482913 | Bevestig je account | Bijna klaar! Typ deze code in de app: / 482913 / Kite B.V., Voorbeeldstraat 12, 1012 AB Amsterdam, KvK 48291377
nl | 482913 | Kite | Je herstelcode is 482913.
nl | 482913 | Kite | Je hebt een inlogcode aangevraagd. Deze is 10 minuten geldig. // 482913
nl | 4829 | Uw boeking | Code voor de voordeur: 4829
nl | 482913 | Je inlogcode | Aangevraagd op 01-05-2027 / 482913
nl | 482913 | Kite | Je toegangscode: 482913 / In overleg met je team kun je beginnen.
sv | 482913 | Din verifieringskod | Din verifieringskod är 482913. Koden går ut om 10 minuter.
sv | 482913 | Logga in | Ange engångskoden för att logga in: // 482913 // Dela inte koden med någon.
sv | 482913 | Verifiera din e-post | Ange koden 482913 för att verifiera din e-postadress.
sv | 482913 | Inloggningskod | Här är din inloggningskod: / 482913
sv | 482913 | Kite | Använd koden 482913 för att logga in.
sv | 482913 | Glömt lösenordet? | Använd den här koden för att välja ett nytt lösenord: // 482913
sv | 482913 | Kite | Kod för att godkänna köpet på 482,90 kr: 482913
sv | 4829 | Ditt paket har kommit | Hämta ditt paket med koden 4829.
sv | 4829 | Ditt paket har kommit | Koden för att öppna skåpet är 4829.
sv | 482913 | Kite | Fyll i koden 482913.
sv | 482913 | Kite | 482913 är din Kite-kod.
sv | 482913 | Bekräfta din e-post | Tack för att du registrerade dig! / Din kod: / 482913 / Kite AB, Exempelgatan 12, 111 22 Stockholm, org.nr 556482-9137
sv | 482913 | Kite | Ange den här koden, för att logga in: 482913
sv | 4829 | Din bokning | Portkod: 4829
da | 482913 | Din bekræftelseskode | Din bekræftelseskode er 482913. Koden udløber om 10 minutter.
da | 482913 | Log ind på Nordbank | Indtast denne engangskode for at logge ind: // 482913 // Del ikke koden med andre.
da | 482913 | Din sikkerhedskode | Din sikkerhedskode er 482913. Del den ikke med nogen.
da | 4829 | Din pakke er klar | Afhentningskode: 4829 / Pakkeshop: Kiosken, Gade 5, 2100 København
da | 482913 | Kite | Brug koden 482913 for at logge ind.
da | 482913 | Glemt adgangskode? | Brug denne kode til at vælge en ny adgangskode: // 482913
da | 4829 | Din pakke er kommet | Hent pakken med koden 4829.
da | 4829 | Din pakke er kommet | Kode til at åbne boksen: 4829
da | 482913 | Kite | Koden til at logge på er 482913
da | 482913 | Kite | Brug denne kode for at afslutte din tilmelding: // 482913
da | 482913 | Kite | 482913 er din Kite-kode.
da | 482913 | Bekræft din e-mail | Tak for din tilmelding! / Din kode: / 482913 / Kite ApS, Eksempelvej 12, 2100 København, CVR 48291377
da | 482913 | Kite | Bekræftelseskode: 482913 / Kærlig hilsen, mor og moder
nb | 482913 | Din bekreftelseskode | Bekreftelseskoden din er 482913. Koden utløper om 10 minutter.
nb | 482913 | Logg inn på Nordbank | Skriv inn denne engangskoden for å logge inn: // 482913 // Ikke del koden med noen.
nb | 482913 | Bekreft e-postadressen | Skriv inn denne koden for å bekrefte e-postadressen din: // 482913
nb | 482913 | Bekreftelseskode | Din bekreftelseskode er: / 482913
nb | 482913 | Kite | Bruk koden 482913 for å logge inn.
nb | 482913 | Glemt passordet? | Bruk denne koden for å velge et nytt passord: // 482913
nb | 482913 | Kite | Engangskode for innlogging på kite.example: 482913
nb | 4829 | Pakken din har kommet | Hent pakken med koden 4829.
nb | 482913 | Kite | Koden for å logge på er 482913
nb | 482913 | Kite | Angi koden 482913.
nb | 482913 | Kite | 482913 er din Kite-kode.
nb | 482913 | Kite | Tilgangskode: 482913 / Hilsen overlege Hansen
fi | 482913 | Vahvistuskoodisi | Vahvistuskoodisi on 482913. Koodi vanhenee 10 minuutin kuluttua.
fi | 482913 | Kirjaudu sisään | Syötä tämä kertakäyttökoodi kirjautuaksesi sisään: // 482913 // Älä jaa koodia kenellekään.
fi | 482913 | Kirjautumiskoodi | Kirjautumiskoodisi: / 482913 / Koodi vanhenee 15 minuutissa.
fi | 4829 | Pakettisi on noudettavissa | Noutokoodi: 4829. Seurantatunnus JJFI48291377.
fi | 482913 | Kite | Kirjaudu sisään tällä koodilla: 482913
fi | 482913 | Kite | Salasanan palautuskoodi: 482913
fi | 482913 | Unohditko salasanasi? | Valitse uusi salasana tällä koodilla: // 482913
fi | 4829 | Pakettisi on saapunut | Lokerokoodi: 4829
fi | 4829 | Pakettisi on saapunut | Avauskoodi: 4829
fi | 482913 | Kite | Kirjaudu koodilla 482913.
fi | 482913 | Kite | Viimeistele rekisteröityminen tällä koodilla: // 482913
fi | 482913 | Kite | 482913 on Kite-koodisi.
fi | 482913 | Vahvista sähköpostiosoitteesi | Kiitos rekisteröitymisestä! / Koodisi: / 482913 / Kite Oy, Esimerkkikatu 12, 00100 Helsinki, Y-tunnus 4829137-7
pl | 482913 | Twój kod weryfikacyjny | Twój kod weryfikacyjny to 482913. Kod wygaśnie za 10 minut.
pl | 482913 | Logowanie do Nordbank | Wpisz poniższy kod, aby się zalogować: // 482913 // Nie udostępniaj go nikomu.
pl | 482913 | Paczka czeka w automacie | Zamówienie 778899 / Kod odbioru: 482913 / Telefon: 500 600 700
pl | 482913 | Potwierdź adres e-mail | Wpisz poniższy kod, aby potwierdzić swój adres e-mail: // 482913
pl | 482913 | Kod jednorazowy | Kod jednorazowy do logowania: 482913. Nord Sp. z o.o., KRS 0000482913
pl | 482913 | Kite | Aby się zalogować, użyj kodu 482913.
pl | 482913 | Kite | Kod do zmiany hasła: 482913
pl | 482913 | Paczka czeka | Odbierz paczkę kodem 482913.
pl | 4829 | Paczka czeka | Kod otwarcia skrytki: 4829
pl | 482913 | Kite | Przepisz kod 482913.
pl | 482913 | Kite | Użyj tego kodu, aby dokończyć rejestrację: // 482913
pl | 482913 | Kite | Kod SMS: 482913
pl | 482913 | Kite | 482913 to Twój kod Kite.
pl | 482913 | Potwierdź płatność | Kod autoryzacyjny do płatności 48,29 PLN w KITE STORE: 482913. Nikomu go nie podawaj.
pl | 482913 | Potwierdź adres e-mail | Dziękujemy za rejestrację! / Twój kod: / 482913 / Kite sp. z o.o., ul. Przykładowa 12, 00-950 Warszawa, NIP 4829137731
pl | 482913 | Kite | Wpisz ten kod, aby się zalogować: 482913
pl | 482913 | Kite | Twój kod dostępu: 482913 / Termin ważności: 24 godziny
pl | 4829 | Rezerwacja | Kod do drzwi: 4829
pl | 482913 | Kite | Twój kod weryfikacyjny: 482913 // Jeśli kod 482913 nie działa, poproś o nowy.
cs | 482913 | Váš ověřovací kód | Váš ověřovací kód je 482913. Platnost vyprší za 10 minut.
cs | 482913 | Přihlášení do Nordbank | Pro přihlášení zadejte tento jednorázový kód: // 482913 // Nikomu ho nesdělujte.
cs | 482913 | Přihlášení | Pro přihlášení zadejte kód 482913.
cs | 482913 | Potvrzení e-mailu | Potvrzovací kód: / 482 913 / Platí 30 minut.
cs | 482913 | Kite | Pro přihlášení použijte kód 482913.
cs | 482913 | Zapomenuté heslo | Tímto kódem si nastavíte nové heslo: // 482913
cs | 482913 | Kite | Váš ověřovací kód pro Kite je 482913.
cs | 482913 | Kite | Potvrzovací kód pro platbu 482,90 Kč je 482913.
cs | 4829 | Zásilka dorazila | Zásilku vyzvednete pomocí kódu 4829.
cs | 482913 | Kite | Vložte kód 482913.
cs | 4829 | Zásilka čeká | Heslo k zásilce: 4829
cs | 482913 | Kite | 482913 je váš kód Kite.
cs | 482913 | Potvrďte svůj e-mail | Děkujeme za registraci! / Váš kód: / 482913 / Kite s.r.o., Příkladná 12, 110 00 Praha, IČO 48291377
cs | 482913 | Kite | Zadejte tento kód, abyste se přihlásili: 482913
cs | 482913 | Kite | Váš ověřovací kód: 482913 // Pokud kód 482913 nefunguje, požádejte o nový.
sk | 482913 | Váš overovací kód | Váš overovací kód je 482913. Platnosť vyprší o 10 minút.
sk | 482913 | Prihlásenie do Nordbank | Na prihlásenie zadajte tento jednorazový kód: // 482913 // Nikomu ho neposkytujte.
sk | 482913 | Prihlásenie | Váš jednorazový kód je 482913.
sk | 4829 | Zásielka čaká | Kód na vyzdvihnutie: 4829
sk | 482913 | Kite | Na prihlásenie použite kód 482913.
sk | 482913 | Zabudnuté heslo | Týmto kódom si nastavíte nové heslo: // 482913
sk | 482913 | Kite | Váš overovací kód pre Kite je 482913.
sk | 4829 | Zásielka čaká | Heslo k zásielke: 4829
hr | 482913 | Vaš kôd za potvrdu | Vaš kôd za potvrdu je 482913. Kôd istječe za 10 minuta.
hr | 482913 | Prijava u Nordbank | Unesite ovaj jednokratni kod za prijavu: // 482913 // Nemojte ga dijeliti ni s kim.
hr | 482913 | Prijava | Vaš jednokratni kod za prijavu je 482913.
hr | 4829 | Paket je stigao | Kod za preuzimanje: 4829
hr | 482913 | Kite | Za prijavu upotrijebite kod 482913.
hr | 482913 | Zaboravljena lozinka | Ovim kodom postavite novu lozinku: // 482913
hr | 482913 | Kite | Vaš verifikacijski kod za Kite je 482913.
hr | 4829 | Paket je stigao | Paket preuzmite kodom 4829.
hr | 4829 | Paket je stigao | Kod za otvaranje pretinca: 4829
hr | 482913 | Kite | Kontrolni kod: 482913
hr | 482913 | Kite | 482913 je vaš Kite kod.
hu | 482913 | Az ellenőrző kódod | Az ellenőrző kódod: 482913. A kód 10 perc múlva lejár.
hu | 482913 | Bejelentkezés | Írd be ezt az egyszer használatos kódot a bejelentkezéshez: // 482913 // Ne oszd meg senkivel.
hu | 482913 | Bejelentkezési kód | Bejelentkezési kódod: / 482913
hu | 4829 | Csomagod megérkezett | Átvételi kód: 4829
hu | 482913 | Elfelejtett jelszó | Ezzel a kóddal adhat meg új jelszót: // 482913
hu | 4829 | Csomagod megérkezett | Nyitókód: 4829
hu | 482913 | Kite | Jóváhagyó kód: 482913
hu | 482913 | Erősítsd meg az e-mail-címed | Köszönjük a regisztrációt! / A kódod: / 482913 / Kite Kft., 1051 Budapest, Példa utca 12.
hu | 4829 | Foglalás | Kapukód: 4829
ro | 482913 | Codul tău de verificare | Codul tău de verificare este 482913. Expiră în 10 minute.
ro | 482913 | Conectare la Nordbank | Introdu acest cod pentru a te conecta: // 482913 // Nu îl distribui nimănui.
ro | 482913 | Confirmă adresa | Introdu codul de mai jos pentru a confirma adresa de e-mail: // 482913
ro | 482913 | Cod de securitate | 482913 este codul tău de securitate.
ro | 482913 | Kite | Folosește codul 482913 pentru a te conecta.
ro | 482913 | Ai uitat parola? | Folosește acest cod pentru a alege o parolă nouă: // 482913
ro | 4829 | Kite | Codul tău Kite este 4829. Nu îl partaja.
ro | 4829 | Coletul tău a ajuns | Codul de deschidere: 4829
ro | 482913 | Kite | Codul de logare este 482913
ro | 482913 | Kite | Completează codul 482913.
ro | 482913 | Kite | Cod SMS: 482913
ro | 482913 | Kite | Cod de validare: 482913
ro | 482913 | Kite | Parolă unică: 482913
ro | 482913 | Kite | 482913 este codul tău Kite.
ro | 482913 | Confirmă adresa de e-mail | Mulțumim pentru înregistrare! / Codul tău: / 482913 / Kite SRL, Str. Exemplu 12, București 010101
ca | 482913 | El teu codi de verificació | El teu codi de verificació és 482913. Caduca d'aquí a 10 minuts.
ca | 482913 | Inici de sessió | Introdueix aquest codi per iniciar la sessió: // 482913 // No el comparteixis amb ningú.
ca | 482913 | Verifica el correu | El codi de verificació és 482913.
ca | 482913 | Has oblidat la contrasenya? | Fes servir aquest codi per triar una contrasenya nova: // 482913
ca | 4829 | Kite | El teu codi de Kite és 4829. No el comparteixis amb ningú.
ca | 4829 | El teu paquet ha arribat | Codi d'obertura: 4829
ca | 482913 | Kite | El teu codi per accedir és 482913
ca | 482913 | Kite | Escriviu el codi 482913.
ca | 482913 | Kite | El teu codi és 482913. És vàlid durant 10 minuts.
ca | 482913 | Kite | La clau d'accés és 482913.
ca | 482913 | Kite | 482913 és el teu codi de Kite.
ru | 482913 | Код подтверждения | Ваш код подтверждения: 482913. Он действует 10 минут.
ru | 482913 | Вход в Нордбанк | Введите этот код, чтобы войти: // 482913 // Никому его не сообщайте.
ru | 4821 | Посылка в постамате | Заказ 778899 / Код получения: 4821 / ул. Портовая, 12, 101000 Москва
ru | 482913 | Вход в аккаунт | Код для входа: 482913. Никому его не говорите.
ru | 4829 | Посылка в постамате | Ваша посылка в постамате. Код для получения: 4829. Хранение до 02.01.2027.
ru | 482913 | Kite | Для входа используйте код 482913.
ru | 482913 | Забыли пароль? | Используйте этот код, чтобы задать новый пароль: // 482913
ru | 482913 | Kite | Код 482913 для оплаты 4829 руб.
ru | 482913 | Kite | СМС-код: 482913
ru | 482913 | Kite | Код из СМС: 482913
ru | 482913 | Kite | 482913 — ваш код Kite.
ru | 482913 | Подтвердите адрес почты | Спасибо за регистрацию! / Ваш код: / 482913 / ООО «Кайт», 101000 Москва, ул. Примерная, 12, ИНН 4829137731
ru | 482913 | Kite | Введите этот код, чтобы войти: 482913
ru | 482913 | Kite | Ваш код подтверждения готов. // Здравствуйте, Ана! // 482913
ru | 482913 | Kite | Ваш код подтверждения: 482913 // Если код 482913 не работает, запросите новый.
uk | 482913 | Код підтвердження | Ваш код підтвердження: 482913. Він дійсний 10 хвилин.
uk | 482913 | Вхід до Нордбанку | Введіть цей код, щоб увійти: // 482913 // Нікому його не повідомляйте.
uk | 482913 | Підтвердження пошти | Введіть цей код, щоб підтвердити адресу: // 482913
uk | 4829 | Посилка у поштоматі | Код відкриття комірки: 4829. Посилка 20450482913775.
uk | 482913 | Kite | Для входу використовуйте код 482913.
uk | 482913 | Забули пароль? | Скористайтеся цим кодом, щоб встановити новий пароль: // 482913
uk | 4829 | Посилка прибула | Код відкриття: 4829
uk | 482913 | Kite | Скористайтеся цим кодом, щоб завершити реєстрацію: // 482913
uk | 482913 | Kite | 482913 — ваш код Kite.
uk | 482913 | Підтвердьте адресу пошти | Дякуємо за реєстрацію! / Ваш код: / 482913 / ТОВ «Кайт», 01001 Київ, вул. Прикладна, 12
uk | 482913 | Kite | Введіть цей код, щоб увійти: 482913
bg | 482913 | Код за потвърждение | Вашият код за потвърждение е 482913. Валиден е 10 минути.
bg | 482913 | Вход в Нордбанк | Въведете този еднократен код, за да влезете: // 482913 // Не го споделяйте с никого.
bg | 482913 | Код за вход | Въведете кода 482913, за да влезете.
bg | 482913 | Kite | Използвайте код 482913, за да влезете.
bg | 482913 | Забравена парола | Използвайте този код, за да изберете нова парола: // 482913
bg | 4829 | Пратката ви пристигна | Код за отваряне: 4829
bg | 482913 | Kite | Код за вписване: 482913
el | 482913 | Κωδικός επαλήθευσης | Ο κωδικός επαλήθευσής σας είναι 482913. Λήγει σε 10 λεπτά.
el | 482913 | Σύνδεση στη Nordbank | Εισαγάγετε αυτόν τον κωδικό μίας χρήσης για να συνδεθείτε: // 482913 // Μην τον μοιραστείτε με κανέναν.
el | 482913 | Κωδικός μίας χρήσης | Ο κωδικός μίας χρήσης είναι 482913.
el | 482913 | Ξεχάσατε τον κωδικό πρόσβασης; | Χρησιμοποιήστε αυτόν τον κωδικό για να ορίσετε νέο κωδικό πρόσβασης: // 482913
el | 4829 | Kite | Ο κωδικός σας Kite είναι 4829. Μην τον μοιραστείτε.
el | 482913 | Kite | Χρησιμοποιήστε τον κωδικό 482913 για να επιβεβαιώσετε την πληρωμή 48,29 EUR.
el | 482913 | Kite | Ο κωδικός για την είσοδο είναι 482913
el | 482913 | Kite | Ο κωδικός σου στο Kite είναι 482913.
el | 482913 | Επιβεβαιώστε το email σας | Ευχαριστούμε για την εγγραφή! / Ο κωδικός σας: / 482913 / Kite ΑΕ, Οδός 12, 10431 Αθήνα
tr | 482913 | Doğrulama kodunuz | Doğrulama kodunuz: 482913. Kodun süresi 10 dakika içinde dolar.
tr | 482913 | DOĞRULAMA KODU | GİRİŞ YAPMAK İÇİN KODU GİRİN: // 482913 // Kimseyle paylaşmayın.
tr | 482913 | Nordbank girişi | Tek kullanımlık şifreniz 482913.
tr | 482913 | Giriş kodu | Giriş yapmak için bu kodu girin: // 482913
tr | 4829 | Kargonuz hazır | Teslim alma kodu: 4829
tr | 482913 | Şifrenizi mi unuttunuz? | Yeni bir şifre belirlemek için bu kodu kullanın: // 482913
tr | 4829 | Kite | Kite kodunuz 4829. Kimseyle paylaşmayın.
tr | 4829 | Kargonuz geldi | Kargo teslim kodunuz: 4829
tr | 482913 | Kite | Kaydınızı tamamlamak için bu kodu kullanın: // 482913
tr | 482913 | Kite | 482,90 TL tutarındaki işleminiz için 3D Secure şifreniz: 482913
tr | 4829 | Kargonuz teslim noktasında | Teslimat kodunuz 4829. Kargonuzu 3 gün içinde alın.
tr | 482913 | E-posta adresinizi doğrulayın | Kaydolduğunuz için teşekkürler! / Kodunuz: / 482913 / Kite A.Ş., Örnek Cad. No:12, 34000 İstanbul
tr | 4829 | Rezervasyon | Kapı kodu: 4829
id | 482913 | Kode verifikasi Anda | Kode verifikasi Anda adalah 482913. Kode ini kedaluwarsa dalam 10 menit.
id | 482913 | Masuk ke Nordbank | Masukkan kode sekali pakai ini untuk masuk: // 482913 // Jangan bagikan kepada siapa pun.
id | 482913 | Kode OTP | Kode OTP Anda: 482913. JANGAN berikan kode ini kepada siapa pun.
id | 482913 | Kite | Gunakan kode 482913 untuk masuk.
id | 482913 | Kite | Kode untuk mengatur ulang kata sandi: 482913
id | 482913 | Lupa kata sandi? | Gunakan kode ini untuk membuat kata sandi baru: // 482913
id | 482913 | Kite | Kode verifikasi kite.co.example Anda adalah 482913
id | 482913 | Kite | 482913 adalah kode Kite Anda.
id | 482913 | Konfirmasi email Anda | Terima kasih sudah mendaftar! / Kode Anda: / 482913 / PT Kite, Jl. Contoh 12, Jakarta 10110
vi | 482913 | Mã xác minh của bạn | Mã xác minh của bạn là 482913. Mã hết hạn sau 10 phút.
vi | 482913 | Đăng nhập Nordbank | Nhập mã này để đăng nhập: // 482913 // Không chia sẻ mã này với bất kỳ ai.
vi | 482913 | Nordbank | Mã OTP của quý khách là 482913.
vi | 482913 | Mã OTP | Mã OTP của quý khách là 482913, có hiệu lực trong 5 phút.
vi | 482913 | Đăng nhập | Nhập mã này để đăng nhập: // 482913
vi | 482913 | Kite | Sử dụng mã 482913 để đăng nhập.
vi | 482913 | Quên mật khẩu? | Dùng mã này để tạo mật khẩu mới: // 482913
vi | 482913 | Kite | Ma xac minh cua ban la 482913.
vi | 482913 | Kite | Ma xac thuc: 482913
vi | 482913 | Kite | Ma OTP cua quy khach la 482913.
vi | 482913 | Kite | 482913 là mã Kite của bạn.
vi | 482913 | Xác nhận email của bạn | Cảm ơn bạn đã đăng ký! / Mã của bạn: / 482913 / Công ty Kite, 12 Đường Ví Dụ, Hà Nội 100000
ar | 482913 | رمز التحقق الخاص بك | رمز التحقق الخاص بك هو 482913. تنتهي صلاحيته خلال 10 دقائق.
ar | 482913 | تسجيل الدخول إلى نوردبنك | أدخل هذا الرمز لتسجيل الدخول: // ٤٨٢٩١٣ // لا تشاركه مع أي شخص.
ar | 482913 | رمز لمرة واحدة | كلمة المرور لمرة واحدة: ٤٨٢ ٩١٣
ar | 482913 | رمز الدخول | استخدم الرمز 482913 لتسجيل الدخول إلى حسابك.
ar | 482913 | كلمة مرور لمرة واحدة | كلمة المرور لمرة واحدة: ٤٨٢٩١٣
ar | 482913 | هل نسيت كلمة المرور؟ | استخدم هذا الرمز لاختيار كلمة مرور جديدة: // 482913
ar | 4829 | وصلت شحنتك | رمز فتح الخزانة: 4829
ar | 482913 | Kite | استخدم هذا الرمز لإكمال التسجيل: // 482913
ar | 482913 | Kite | 482913 هو رمز Kite الخاص بك.
ar | 482913 | تأكيد بريدك الإلكتروني | شكرًا لتسجيلك! / الرمز الخاص بك: / 482913 / شركة كايت، الرياض 11564
fa | 482913 | کد تأیید شما | کد تأیید شما: ۴۸۲۹۱۳. این کد تا ۱۰ دقیقه معتبر است.
fa | 482913 | ورود به نوردبانک | برای ورود این کد یک‌بار مصرف را وارد کنید: // ۴۸۲۹۱۳ // آن را به کسی ندهید.
fa | 482913 | رمز یکبار مصرف | رمز یکبار مصرف شما: 482913
fa | 482913 | Kite | برای ورود از کد 482913 استفاده کنید.
fa | 482913 | رمز عبور خود را فراموش کرده‌اید؟ | از این کد برای انتخاب رمز عبور جدید استفاده کنید: // 482913
fa | 482913 | Kite | کد فعال‌سازی حساب شما 482913 است.
fa | 482913 | Kite | 482913 کد Kite شماست.
he | 482913 | קוד האימות שלך | קוד האימות שלך הוא 482913. הקוד יפוג בעוד 10 דקות.
he | 482913 | כניסה לנורדבנק | יש להזין את הקוד החד-פעמי כדי להתחבר: // 482913 // אין לשתף אותו עם אף אחד.
he | 482913 | קוד חד פעמי | הקוד החד-פעמי שלך: 482913
he | 482913 | כניסה לחשבון | הזינו את הקוד הבא כדי להתחבר: // 482913
he | 482913 | שכחת את הסיסמה? | השתמשו בקוד הזה כדי לבחור סיסמה חדשה: // 482913
he | 4829 | החבילה הגיעה | קוד לפתיחת התא: 4829
he | 482913 | Kite | 482913 הוא קוד ה-Kite שלך.
he | 482913 | אימות כתובת הדוא\"ל | תודה שנרשמת! / הקוד שלך: / 482913 / קייט בע\"מ, תל אביב 61000
hi | 482913 | आपका सत्यापन कोड | आपका सत्यापन कोड ४८२९१३ है। यह 10 मिनट में समाप्त हो जाएगा।
hi | 482913 | नॉर्डबैंक में लॉग इन | लॉग इन करने के लिए यह ओटीपी दर्ज करें: // 482913 // इसे किसी के साथ साझा न करें।
hi | 482913 | लॉगिन ओटीपी | 482913 आपका ओटीपी है। इसे साझा न करें।
hi | 482913 | पासवर्ड रीसेट | पासवर्ड रीसेट करने के लिए यह कोड दर्ज करें: // 482913
hi | 482913 | Kite | लॉग इन करने के लिए इस कोड का उपयोग करें: 482913
hi | 482913 | पासवर्ड भूल गए? | नया पासवर्ड चुनने के लिए इस कोड का उपयोग करें: // 482913
hi | 482913 | Kite | 482913 आपका Kite कोड है।
hi | 482913 | अपना ईमेल सत्यापित करें | पंजीकरण के लिए धन्यवाद! / आपका कोड: / 482913 / काइट, नई दिल्ली 110001
th | 482913 | รหัสยืนยันของคุณ | รหัสยืนยันของคุณคือ 482913 รหัสจะหมดอายุใน 10 นาที
th | 482913 | เข้าสู่ระบบ Nordbank | กรอกรหัสนี้เพื่อเข้าสู่ระบบ // 482913 // อย่าบอกรหัสนี้กับใคร
th | 482913 | OTP | รหัส OTP ของคุณคือ 482913 (Ref: ABXK) ใช้ได้ภายใน 5 นาที
th | 482913 | เข้าสู่ระบบ | กรอกรหัสนี้เพื่อเข้าสู่ระบบ // 482913
th | 482913 | Kite | ใช้รหัส 482913 เพื่อเข้าสู่ระบบ
th | 482913 | ลืมรหัสผ่าน | ใช้รหัสนี้เพื่อตั้งรหัสผ่านใหม่ // 482913
th | 4829 | พัสดุมาถึงแล้ว | รหัสเปิดตู้: 4829
th | 482913 | Kite | 482913 คือรหัส Kite ของคุณ
th | 482913 | ยืนยันอีเมลของคุณ | ขอบคุณที่ลงทะเบียน! / รหัสของคุณ: / 482913 / บริษัท ไคท์ กรุงเทพฯ 10110
ja | 482913 | 認証コードのお知らせ | 認証コードは 482913 です。10分以内に入力してください。
ja | 482913 | ログインの確認 | ログインするには、次のコードを入力してください。 // ４８２９１３ // このコードを他人に教えないでください。
ja | 4821 | 荷物が届きました | ご注文番号 778899 / 受け取りコード：4821
ja | 4821 | お荷物が届いています | お荷物を宅配ボックスに入れました。 / 暗証番号：4821 / 伝票番号：1234-5678-9012
ja | 482913 | ログイン認証 | 以下の認証コードを入力してください。 // 482913 // ※このコードの有効期限は30分です。
ja | 482913 | パスワードをお忘れですか | 新しいパスワードを設定するには、このコードを使用してください。 // 482913
ja | 4829 | お荷物が届いています | 受取番号：4829
ja | 4829 | お荷物が届いています | 解錠コード：4829
ja | 482913 | Kite | 登録を完了するには、次のコードを使用してください。 // 482913
ja | 4829 | お荷物が届いています | お荷物が宅配便ロッカーに届いています。 / パスワード：4829
ja | 482913 | Kite | 482913 があなたの Kite コードです。
ja | 482913 | メールアドレスの確認 | ご登録ありがとうございます。 / コード： / 482913 / Kite株式会社 〒100-0001 東京都千代田区
ja | 482913 | Kite ログイン | 認証コードをお送りします。有効期限は10分です。 // 482913
ko | 482913 | 인증 코드 안내 | 인증번호는 482913입니다. 10분 이내에 입력해 주세요.
ko | 482913 | 노르드뱅크 로그인 | 로그인하려면 다음 코드를 입력하세요. // 482913 // 다른 사람에게 알려주지 마세요.
ko | 482913 | [노르드뱅크] 본인확인 | 인증번호 [482913]을 입력해 주세요.
ko | 482913 | 로그인 코드 | 로그인 코드: 482913 / 이 코드는 10분 후 만료됩니다.
ko | 482913 | 이메일 인증 | 아래 인증 코드를 입력해 주세요. // 482913
ko | 482913 | 비밀번호를 잊으셨나요? | 새 비밀번호를 설정하려면 이 코드를 사용하세요. // 482913
ko | 4829 | Kite | Kite 코드는 4829입니다. 공유하지 마세요.
ko | 482913 | Kite | 가입 코드: 482913
ko | 482913 | Kite | 인증번호(482913)를 입력해 주세요.
ko | 482913 | 482913이(가) Kite 인증 코드입니다. | -
ko | 482913 | Kite | 482913은(는) 회원님의 인증 코드입니다
ko | 4829 | 택배 도착 | 택배함 비밀번호: 4829
ko | 482913 | 이메일 주소 확인 | 가입해 주셔서 감사합니다. / 코드: / 482913 / 카이트 주식회사, 서울 04524, 사업자등록번호 482-91-37731
zh-Hans | 482913 | 您的验证码 | 您的验证码是482913，10分钟内有效，请勿泄露。
zh-Hans | 482913 | 登录北方银行 | 请输入以下代码登录： // 482913 // 请勿告诉他人。
zh-Hans | 4821 | 您的包裹已到 | 订单号：778899 / 取件码：4821 / 快递柜 145
zh-Hans | 482913 | 登录提醒 | 482913（登录验证码），请在10分钟内完成登录。
zh-Hans | 4821 | 取件通知 | 您的快递已到，取件码4821，请到菜鸟驿站领取。
zh-Hans | 482913 | 忘记密码 | 请使用此代码设置新密码： // 482913
zh-Hans | 482913 | 您的快递已到 | 提取码：482913
zh-Hans | 482913 | Kite | 验证码（482913），10分钟内有效。
zh-Hans | 482913 | 确认您的邮箱 | 感谢注册！ / 您的代码： / 482913 / Kite 公司，北京 100000，电话 010-48291377
zh-Hant | 482913 | 您的驗證碼 | 您的驗證碼是 482913，10 分鐘內有效，請勿洩漏。
zh-Hant | 482913 | 登入北方銀行 | 請輸入以下一次性密碼以登入： // 482913 // 請勿告訴他人。
zh-Hant | 482913 | 登入驗證 | 您的一次性密碼為：482913
zh-Hant | 4829 | 取貨通知 | 取貨驗證碼：4829，門市：北街店
zh-Hant | 482913 | 忘記密碼 | 請使用此代碼設定新密碼： // 482913
zh-Hant | 482913 | Kite | 認證碼：482913
zh-Hant | 482913 | Kite | 網路刷卡密碼：482913
";

/// The same without a code.
const WITHOUT_CODE: &str = "
en | - | Your invoice 2026-1234 | Invoice No. 482913 from 12 May 2026. Total: 1250.00 EUR. Customer number: 556677.
en | - | Order confirmed | Thank you for your order #482913. We will send the tracking number 77889900 soon.
en | - | 20% off everything | Use code SPRING25 at checkout. Only until 31 March 2026.
en | - | A gift for you | Your voucher code: 482913. Redeem it in our shop.
en | - | Summer sale | Enter the code 4829 at the checkout and save 10 EUR.
en | - | Your flight is booked | Booking reference: X7K2PQ. Flight ND4821 on 12 May, seat 14A.
en | - | Your stay in Porto | Your reservation is confirmed. Confirmation code: X7K2PQ. Check-in from 3 pm.
en | - | Team call | Join the meeting: https://meet.example/j/4829131234 / Meeting ID: 812 3456 7890 / Passcode: 482913
en | - | Alert | Job backup failed with error code 5021 at 14:30.
en | - | Dial-in | The area code for Berlin is 0301. Call us on +49 30 482913.
en | - | New address | Our new postal code is 10115. Please update your records.
en | - | Parcel 1.24 | Version 2026 is out. Build 482913 fixes the login code screen.
en | - | [Ticket 482913] Login does not work | We are looking into your ticket 482913. Do not send us your password.
en | - | Stay safe | We never ask for your PIN or one-time password. Customer number: 482913.
en | - | New sign-in | We noticed a new sign-in at 14:30 on 12.05.2026 from 203.0.113.5. If it was not you, reset your password.
en | - | Your backup codes | Keep these recovery codes in a safe place: // 48291375 / 11223344 / 99887766 / 55443322
en | - | Two codes | Your verification code is 482913 or 773104.
en | - | Verify your address | Click the link to verify your address: https://x.example/verify?code=482913 // Nordbank, Ring 5, 10115 Berlin
en | - | Pictures | Product code: 482913, colour code FF8800, item 7731.
en | - | Your sign-in link | The link expires in 10 minutes. // Nordbank Inc., 500 Harbour Street, San Francisco, CA 94107 // © 2026 Nordbank
en | - | Review my code | Hi, I pushed the source code. See line 4821 in main.rs, commit 7F9K2Q.
en | - | Survey | 4821 people used our new login code last year. Thank you!
en | - | Yearbook | The class code of 2026 and the dress code: 1950s.
en | - | Welcome | Your username is ana4821. Set a password to sign in.
en | - | Card used | Your card ending in 4821 was used for 35.00 EUR. Your PIN was entered.
en | - | Bank details | Sort code 12-34-56, account number 12345678, SWIFT code NORDDEFF.
en | - | Delivery | Deliver to: 12 MG Road, Bengaluru, Karnataka, PIN 560001, India
en | - | Invite friends | Share your referral code ANA4821 and both of you get 10 EUR.
en | - | Re: lunch | Fine, see you at 12:30. The door code is on the note. // On 12 May 2026 at 10:02, Bea wrote: / > Your verification code is 482913
en | - | Re: login | Thanks, it works now. // -----Original Message----- / From: Nordbank / Your verification code is 482913.
en | - | Newsletter 482913 | Security news: 5000 accounts hacked. Read how two-factor login helps in 2026.
en | - | Gift card | Card number 4829 1375 1122 3344, PIN 7731. Gift card value: 25 EUR.
en | - | Your card was used | A payment of 4821 USD was made with your card ending 7731. Authorization code: 048291. // If you don't recognise it call 0800 482913.
en | - | Payment receipt | Terminal ID 48291377 / Auth code: 482913 / Batch 0042 / Total 20.00 EUR
en | - | The security code on your card | Please have your card ready. The security code is the 3-digit number on the back. Card ending in 4821 expires 01/2028.
en | - | Service outage report | Error code 5032 was returned by 4821 requests. Status code: 50300. Please check line 1337 of the source code.
en | - | Winter school registration | Your registration number is 482913. Dress code: 1920s. Room 4210. Zip code 94107.
en | - | We're moving! Our new area code | Our phone number changes: the new area code is 0341 and the country code is 0049.
en | - | Job alert | 4821 new jobs for “code reviewer”. Job ID 482913. Requisition code: 77310.
en | - | Password changed | Your password was changed on 30 Dec 2026 at 09:41. If you did not do this, contact support and mention case 48291377.
en | - | Two-factor authentication enabled | Here are your backup codes. Keep them safe. // 4829-1377 / 7731-9044 / 1182-7365 / 5593-1840
en | - | Your licence | Thanks for buying PhotoTool. Your activation key: 7QH2M-X9KLP-22ABC-PPQ71-ZZ81K. Order 482913.
en | - | Fwd: old mail | See below // -----Original Message----- / From: a@x.example / Sent: Monday / To: b@x.example / Subject: Code // some text without number
en | - | Your lottery numbers | Winning numbers 4821 7731 9044. Raffle ticket 482913. Good luck!
en | - | Survey | Tell us what you think and get 500 points. Survey code 48291. Store 0042, register 3.
en | - | Welcome to Fit Club | Member ID: 482913 / Locker code: ask at the desk / Opening hours 0600-2200 / Club 1402
en | - | Your rental car | Reservation 48291377 / Vehicle class code: ECAR / Location code BER01 / Pick-up 30 Dec 1200, drop-off 2 Jan 1200
en | - | Webinar starts soon | Join with webinar code 482913 or by phone, access code 771-904-482, attendee ID 4821.
en | - | Kite Rewards | Earn 2500 bonus points with code POINTS2500. Members only: enter 482913 at checkout to redeem.
en | - | Exam results | Course code: 48213. Student number 4829137. Your score: 1480 of 1600.
en | - | Parcel notification | Shipment 4829137 will be delivered today between 1200 and 1400. You need no code.
en | - | Your verification was successful | Thank you for verifying your identity. Your reference number is 4829137. We open at 0900.
en | - | Verification needed | We need to verify your address. Please upload form 1040 or W8BEN and mention application 482913.
en | - | You're in! Party at ours | Ring 4821 at the gate. Bus 1420 stops outside. Street 12, 10115 Berlin
en | - | Your PIN has been changed | The PIN for your card ending 4821 was changed on 30 December at 0941. If this wasn't you call 0800 7731.
en | - | Password reset | Someone asked to reset the password for user ana4821. Click the link within 60 minutes. Request ID 7731904.
en | - | How to keep your passcode safe | Never use 1234, 0000 or 1111 as your PIN. Codes like 2580 are easy to guess too.
en | - | Security update 4821 | Patch KB5021233 fixes CVE-2026-48213. Install version 10.0.19045 today. Security code review found 1500 issues.
en | - | Your 2026 in code | You pushed 4821 commits, wrote 77310 lines of code and closed 1204 issues.
en | - | Code of conduct | Please sign the code of conduct 2027 before 15 January. Room 4210.
en | - | Coupon inside | Your unique code: 48291377 // Show it in store and get 10% off your next order.
en | - | Get 3 months free | Activate your free months with promo code 482913. New customers only.
en | - | Class confirmation | Your class is confirmed. Class code: 4821. Meet us at 1800 Oak Avenue at 1830.
en | - | Wi-Fi at the office | Network: Nord-Guest / Password: summer4821 / Please do not share it.
en | - | Your appointment | Appointment confirmed for 01/08/2027 at 1430. Confirmation # 482913. Reply C to confirm.
en | - | Your train tickets | Collection reference: X7K2PQ9A. Collect from any machine. Order 48291377, 2 adults, total 48.20 GBP.
en | - | Domain renewal | Domain x.example expires 2027-01-15. Auth code (EPP) can be requested in the panel. Customer 482913.
en | - | Delivery update | Driver Bo is 5 stops away. Van 4821. Delivery between 1210 and 1310. Tracking 1Z482913775.
en | - | Bank holiday | Our branch, sort code 204829, is closed on 1 January. Call 0345 6077 731.
en | - | Two new messages | Bo: my PIN is not working any more, call me at 4821 / Lea: which code? 1920 or 1290?
en | - | Tax documents | Your 1099 form for 2026 is ready. Access it with your account. Tax code 1257L.
en | - | Recipe of the week | Bake at 1800 for 20 minutes. Serves 4. Recipe code: 48213
en | - | Your subscription | You will be charged 1500 JPY on 30 January. Activation date: 20261230. Plan ID 482913.
en | - | Re: PIN for the garage | Sure, I'll tell you when we meet. Back at 1830!
en | - | Contest | Text WIN to 48291 for a chance to win. Message and data rates may apply. Short code 48291.
en | - | Verify your purchase | Did you buy this? Kite Store, 1500 USD, card 4821. Reply YES or NO.
en | - | Unsubscribe confirmation | You are unsubscribed. Campaign code NL4821. 1200 Oak Street, Suite 4210, Austin, TX 78701
en | - | Your Kite Store order is confirmed | Thanks for your order! / Confirmation code: 48291377 / We'll email you when it ships. / Ship to: 14 Mill Lane, Leeds
en | - | It's your birthday | Happy birthday, Ana! Treat yourself: your code 48291377 is good for one free coffee until 31 January.
en | - | Quick question | Hi Ana, could you send me the code for project 4821? I need it before 1500. Thanks, Bo
en | - | Lunch? | PIN me when you're free. Table for 4 at 1230, 1482 Oak Street.
en | - | Agenda | 0900 Welcome / 0930 Code review / 1015 Security / 1100 Login redesign / 1230 Lunch
en | - | Your storage unit | Unit 4210, gate opens 0600. Payment of 77.00 due 01/15. Account 48291377. Manage your access online.
en | - | API key created | An API key ending in 7X2Q was created for project 482913. If this wasn't you, reset your password.
en | - | Weekly security report | 4821 emails scanned, 1290 blocked, 77 phishing. Top sender 203.0.113.7. Report code SR2026.
en | - | Release 2026.4 | New: passkeys, one-time codes, 2FA. Fixed #4821, #7731. Build 20264821.
en | - | Prescription ready | Your prescription RX 7731904 is ready for pick up at Nord Pharmacy, 1482 Oak St. Hours 0900-1800.
en | - | Library notice | Your hold is ready for pickup: “The Code Book”, shelf 4821. Pick up by Jan 5. Card 21482913775000.
en | - | Vote for us | Text vote 4821. Enter by 15 January. Login to see the results: x.example.
en | - | Conference badge | Your badge ID is 482913. Security will scan your QR code at entrance 4. Hall 1204.
en | - | Bug bounty | Reward: 1500 USD for report 482913. The code lives in line 4821 of auth.rs.
en | - | Parental control | Set a 4-digit PIN for purchases. Default is 0000.
en | - | Your car service | Radio code card included. Mileage 48291. Plate BNA4821. Pick up after 1600.
en | - | Statement of account | Customer number 482913. IBAN DE12 3456. Please quote code 77310 when you pay your invoice.
en | - | Gym closed | Access is closed on 1 January. The door code will change on 2 January. Old members: 1500.
en | - | OTP outage resolved | OTP delivery was delayed between 0900 and 1015. 4821 users were affected.
en | - | Never share your OTP | Scammers ask for your one-time password. Report them to 1930 or call 48291377.
en | - | SMS login ends | Login by SMS code ends on 20270115. Use the app.
en | - | Your code review is waiting | Bo requested your review on #48291: “Add OTP screen”. 1500 additions, 1204 deletions.
en | - | Shipping label created | Label 48291377 created. Drop off code will be sent later. Locker 1402, 77 Oak Road, NY 10013
en | - | Your January statement | Total due 1,482.91 USD. Account 4829-1377. Pay by phone with access number 7731904.
en | - | You were mentioned | @ana 482913 is the ticket for the login bug, code freeze is on 2027-01-15.
en | - | Price drop | Lamp 4821 is now $19.99. Login to buy. Sign up for SMS alerts: text LAMP to 77310.
en | - | Room booking | Room 2210 is booked for you from 1000 to 1130. PIN for the projector is on the wall.
en | - | Your tax code changed | Your new tax code is 1257L for 2026/27. Employer reference 120/AB482.
en | - | Reset complete | Your password was reset. Your recovery codes were renewed on 20261230.
en | - | Welcome to the beta | Beta build 48291 (2026.12). Report bugs with code BETA. Sign in with your Nord ID.
en | - | Donate | Give 1500 meals. Text MEAL to 48291. Charity no. 7731904.
en | - | Confirm your address | Click to confirm: https://x.example/confirm?user=ana / &code=482913&lang=en / Thanks
en | - | Confirm your address | Click the link: / <https://x.example/confirm?code=482913> / or this one x.example/c/482913
en | - | Re: Your code | It did not work! // From: Nord <no-reply@nord.example> / Sent: Wednesday, December 30, 2026 / To: Ana / Subject: Your code // Your verification code is 482913.
en | - | Re: Your code | It did not work! // On Wed, 30 Dec 2026 Nord wrote: / > Your verification code is 482913. / >> Your verification code is 773104.
en | - | Two codes | Your verification code is 482913. / Your verification code is 773104.
en | - | Weekend at Kite Store | Show code 48291 at the till. // New in: lamps, chairs and tables. // Visit us in Leeds. // Hours: 0900 to 1800.
en | - | Our new catalogue | Quote code 77310 when you visit. // We are open for 9 hours a day. // See you soon.
en | - | News | Code 48291 is our best seller this week. // Bo writes about lamps. // Share this mail with friends.
en | - | Your flight | Confirmation code: X7K2PQ / Check-in opens 24 hours before departure.
en | - | Your flight | Confirmation code: X7K2PQ / Special requests: none
en | - | Your stay | Confirmation code: X7K2PQ / Room type: Double
en | - | Your flight | Confirmation code: X7K2PQ / Share your itinerary
en | - | Your flight | Confirmation code: X7K2PQ / Boarding starts 30 minutes before departure
en | - | Your booking | PIN code: 4821 / Free cancellation up to 24 hours before
en | - | Your code | We sent a verification code to •••• 4821.
en | - | Your code | Use the verification code to pay with card •••• 4821.
en | - | Stay safe | Never share your one-time code, helpline: 155260
en | - | Your order | You will get a pickup code soon. / Order / 482913
en | - | Your PIN was changed | Card ending in / 4821
en | - | Kite | You need no pickup code. / Order / 482913
en | - | Your login code was sent | We sent you a login code. / Branch / 4821
en | - | Your login code was sent | We sent you a login code. / User / 48291
en | - | Receipt | Authorization code: 048291 / Total: 35.00 USD / Customer copy
en | - | Receipt | Authorization code: 048291 / Total: 35.00 USD / Refunds within 48 hours
en | - | Receipt | Terminal 48291377 / PIN verified
en | - | Your account | Card 4821 / PIN: not set
en | - | Help | Call us on 4829 1377 / PIN help is available
en | - | Nordbank | Account 48291377: security code changed
en | - | Nordbank | Card 4821: one-time code used
en | - | [482913] Login code does not arrive | We are looking into it.
en | - | 482913 - Verification code not received | We are looking into it.
en | - | INC48213: Login code does not work | We are looking into it.
en | - | [NORD-4821] Login code is not accepted | Bo commented.
en | - | NORD-4821: Login code is not accepted | Bo commented.
en | - | [APP-482] Login code | Bo commented.
en | - | WEB-482 Login code screen | Bo commented.
en | - | A gift | Your one-time code: 482913 / 20% off your next order
en | - | A gift | Single-use code: X7K2PQ9A. 20% off.
en | - | A gift | Your unlock code: 482913 / 20% off everything
en | - | A thank you | 20% off / on all lamps / until Sunday / Code: BFCM25 / Log in to shop
en | - | A thank you | 20% off / on all lamps / until Sunday / Your code: 482913 / Log in to shop
en | - | A thank you | 20% off with code 482913. Sign in, only 30 minutes left.
en | - | Welcome | Code HEY10 for you when you sign up.
en | - | Give 10, get 10 | Share your code 482913 with friends.
en | - | News | New lamps are here. Your code: 482913. Log in to shop.
en | - | Kite | Transaction code: 48291377 / Never share your password. Log in for details.
en | - | Your order | Lamp Fjord / Code: 48291 / Log in to see your order.
en | - | Your order | Lamp Fjord / Code: 48291 / Pick up in store
en | - | Company | Identification code: 48291377
en | - | Bank | Bank identifier code: KITEHKHH
en | - | Your certificate | Check this certificate with the verification code 48291377.
en | - | Our address | 12 MG Road, Bengaluru / Pin code: 560001
en | - | Interview | Kite Ltd, 12 MG Road, Bengaluru / Pincode 560001
en | - | Interview | Kite Ltd, 12 MG Road, Bengaluru / PIN - 560001
en | - | Weekly sync | Meeting ID: 829 1377 5001 / Passcode: 482913 / 30 minutes
en | - | Weekly sync | Dial +49 30 4829130 / Access code: 482913#
en | - | Weekly sync | Dial +49 30 4829130 / Access code: 482913
en | - | Sign-in failed | Sign-in error code: 50126
en | - | Kite | authentication error code 5021
en | - | Backup | The backup exited with code 1204. Log in to see why.
en | - | Kite | Login failed with code 5021.
en | - | Kite | SMTP code 5021, security policy. Try again in 30 minutes.
en | - | Kite | Your token: 4821. Please wait, it takes about 10 minutes.
en | - | Login | The login failed with error / code 5021.
en | - | Kite | Log in to update our postal / code 94107.
en | - | Kite | Patient / code: 48291 / Log in
en | - | Jobs | Job code: 48213. Log in to apply. 40 hours per week.
en | - | Exam | Exam code: SY0-701, 90 minutes. Log in 10 minutes early.
en | - | Customs | HS code: 851762. Please log in within 24 hours.
en | - | Kite | Parcel code: 48291377. Pick up within 48 hours.
en | - | Kite | Shipment code: 48291377. Pick up within 48 hours.
en | - | Kite | Batch code 48291 / Log in / 24 hours
en | - | Your trip to Porto | Confirmation code: HM4X9K2P
en | - | Your place in Porto is booked | Confirmation code: HM4X9K2P / Free cancellation for 48 hours
en | - | Stats | You sent 4821 verification codes.
en | - | Stats | 4821 login codes were sent today.
en | - | Stats | Login codes: 4821
en | - | Stats | Rework login code: 1204 additions
en | - | Stats | Bo refactored the login code: 1204 lines less.
en | - | Your board | Pin: 1204 views this week
en | - | CI | Fix login code (a1b2c3d)
en | - | Tickets | TAN KAI NORD: 48291377
en | - | Secure Code 2026 | See you on Monday.
en | - | Code Security 2026 | See you on Monday.
en | - | OTP 2027: what will change | Read more on our page.
en | - | Login code 2027 | See you on Monday.
en | - | Kite | Login code used at: 0941
en | - | Kite | Login code used: 30 12 26
en | - | Agenda | 0930 Security code review
en | - | Agenda | 1015 Login code: who does it?
en | - | Offer ends soon | Use your code now: / 02 / 14 / 35 / hours, minutes, seconds / Log in
en | - | Report | Login codes / 482 / 913
en | - | New shoes | Your access code opens the drop. / 38 39 40
en | - | Your code | Your login code was sent to 4821.
en | - | Vote | Text LOGIN CODE to 48291
en | - | Trends | A login code is a MUST-HAVE.
en | - | Settings | PIN: NOT-SET
en | - | Re: 482913 is your login code | I did not ask for this.
en | - | Kite | Your verification code is 48291 377
en | - | Kite | Your verification code is 4829 13
en | - | Kite | Your verification code is X7K2 PQ9M RT4W
en | - | Kite | Your verification code is X7K2 PQ9
en | - | Kite | Your verification code is X7K2 pq9m
en | - | Kite | Your verification code is 482 9137
en | - | Your verification code | Your verification code // HOKAPE // Kite Ltd / 12 Harbour Street / 10115 / Berlin
en | - | Your verification code | Your verification code // aB3dE9 // 773104
en | - | Your verification code | Your verification code // 4829137755 // 7731
en | - | Kite Weekly #4829 | Top stories: // How one-time codes work, and why 1234 is a bad PIN // 5 tips for safer logins // Read more
en | - | Enter to win | Text WIN to 48291 or enter code 7731904 on our site to win a prize!
en | - | Seating | Your registration is confirmed! Registration code: 482913. Bring your ticket.
en | - | API changes | The error_code 48291 is returned when the token expires after 10 minutes. See issue 7731.
en | - | Fwd: Agenda | 0900 Sign-in and coffee / 0930 PIN pads: 4829 units shipped / 1015 Break
en | - | Protect your account | Never share your verification code / We will never ask you for it by phone. / Scams this year / 48291 / Report anything odd.
en | - | Kite | Never share your code, service: 95588
en | - | Kite | Never share your code, the service: 95588
en | - | Kite | Use the code to sign in, account: 48291377
en | - | Kite | Use the code to sign in, your account: 48291377
en | - | Kite | Enter the code on our page, Kite Berlin: 48291
en | - | Kite | You asked for a verification code, Kite Berlin: 48291
en | - | Appointment confirmed | Your appointment on January 14 / Confirmation code: 482913
en | - | Interview confirmed | Your interview is confirmed. Confirmation code: 482913
en | - | You're booked! | See you on January 14. / Confirmation code: 482913
en | - | Your appointment | Confirmation code: 482913 / Enter through the garden.
en | - | Your order | Confirmation code: 48291377 / Enter it on our page to track your order.
en | - | 3 months free | Your activation code: KT7X2PQ. Sign up at kitemusic.example.
en | - | Your 3 free months of Kite Music | Your activation code: KT7X2PQ / Sign up and enter it.
en | - | Your watch | Authenticity code: 48291377
en | - | Re: Login | Hi Ana, the verification code 482913 has expired. Please request a new one.
en | - | Re: Login | The verification code 482913 has already been used.
en | - | Re: Login | The verification code 482913 does not work.
en | - | Re: Login | The verification code 482913 doesn't work for me, can you help?
en | - | Re: Login | The verification code 482913 is no longer valid.
en | - | Re: Login | The verification code 482913 has expired and cannot be used.
en | - | Your code has expired | Your code 482913 has expired. Request a new one in the app.
en | - | Your booking portal | Portal code: 48291
en | - | Your booking | You will get the door code by text. / 18609 / Kite Village
en | - | Your booking | Entrance code: 48291377
en | - | Your tickets | Order 482913 // Show this code at the door: 7731904
en | - | Your order | Brand code: 48291
en | - | Your booking | Port code: 48291
en | - | Your Kite code | Here's your code: 482913 / Your order has shipped.
en | - | Your Kite code | Here's your code: 482913 / Your account 7731904 was charged.
en | - | Your survey code | Here's your code: 482913 / Thanks
en | - | Your code | Customer 7731904 / Your code: 482913
en | - | Kite | Never share your login code. It expires in 10 minutes. // Around the clock / 4821
en | - | Stay safe | A login code expires in 10 minutes. Never share it. / Scams this year / 48291
en | - | Your Kite code | Your code: 48291377 / Show it to our staff at any branch.
en | - | Your code | Your code: 482913 / Use it to take our customer survey.
en | - | Re: Login | If the verification code 482913 has expired, please request a new one.
de | - | Ihre Rechnung | Rechnungsnummer 482913 vom 12.05.2026 über 1.250,00 EUR. Kundennummer: 556677.
de | - | 20 % Rabatt | Mit dem Code FRUEHLING25 sparst du bis zum 31.03.2026.
de | - | Dein Gutschein | Gutscheincode: 482913. Im Warenkorb einlösen.
de | - | Fehler | Fehlercode 5021. Bitte rufen Sie 0800 482913 an.
de | - | Sicherheit | Nennen Sie niemandem Ihre PIN oder TAN. Vorgangsnummer: 482913
de | - | Anmeldung | Der Link ist 10 Minuten gültig. // Nordbank AG, Ring 5, 10115 Berlin, HRB 482913
de | - | Ihre Reservierung | Reservierungscode: X7K2PQ / Zimmer 4210 / Anreise 08.01.2027 ab 1500 Uhr
de | - | Ihr Zählerstand | Bitte teilen Sie uns Ihren Zählerstand mit. Zählernummer 48291377, Vertragskonto 7731904, Zugangscode auf der Karte.
de | - | Gewinnspiel | Gib den Aktionscode 482913 ein und gewinne 1000 Euro. Teilnahme bis 31.01.2027.
de | - | Bewerbung | Ihre Bewerbung mit der Kennziffer 4821 ist eingegangen. Referenzcode: 77310.
de | - | Fehlermeldung | Fehlercode 0815 im Modul 4711. Bitte Version 2026.4 installieren. Quellcode Zeile 1337.
de | - | Notizen | Hallo Bo, der Code für die Haustür steht im Kalender. Wir treffen uns 1930 am Tor 2210. Gruß Ana
de | - | Kontoauszug | Ihr Kontoauszug 12/2026 ist da. Geben Sie Ihre PIN oder TAN niemals weiter. Kontonummer 48291377, BLZ 10050000.
de | - | Neues TAN-Verfahren | Ab 14.09.2026 ersetzen wir die SMS-TAN. Bitte registrieren Sie sich bis 2027 unter Nord-Banking. Filiale 4821.
de | - | Ihre PIN wurde geändert | Die PIN Ihrer Karte mit der Endung 4821 wurde geändert. Fragen? 0800 7731904
de | - | Anmeldung zum Kurs | Ihre Anmeldung ist bestätigt. Kursnummer 48213, Raum 4210, Beginn 1830 Uhr.
de | - | Sicherheitshinweis | Neue Anmeldung bei deinem Konto am 30.12.2026 um 09:41 Uhr. Gerät: Pixel 8, Ort: 10115 Berlin. Vorgang 482913.
de | - | Dein Gutschein | Hier ist dein persönlicher Code: / 48291377 / 10 € ab 50 € Einkaufswert.
de | - | WLAN im Büro | Netz: Nord-Gast, Passwort: Sommer4821. Viele Grüße, Bo
de | - | Stromrechnung | Vertragsnummer 48291377, Zähler 1EMH0048213775, Verbrauch 1500 kWh, Abschlag 77 €. Kundencode 4821.
de | - | Kennwort läuft ab | Ihr Kennwort läuft in 14 Tagen ab. Ticket 482913. Hotline: 4821 (intern).
de | - | Paket kommt heute | Zustellung zwischen 1210 und 1310 Uhr. Sendungsnummer 773190448213. Ablageort: Garage
de | - | Protokoll 4821 | Anwesend: Ana, Bo. Thema: Code-Freigabe am 14.09. Raum 2210. Quellcode liegt in Zweig 4821.
de | - | Bestellung bestätigt | Bestätigungscode: 48291377 / Artikel: Lampe 4821 / Summe: 48,29 €
de | - | Alles Gute zum Geburtstag | Dein Code 48291377 bringt dir ein Eis im Laden. Gültig bis 31.01.
de | - | Kurze Frage | Hi Ana, schickst du mir den Code zu Aufgabe 4821? Brauche ihn bis 1500. Danke, Bo
de | - | Achtung Betrug | Geben Sie niemals eine TAN am Telefon weiter. Melden Sie sich unter 48291377 oder in der Filiale 4210.
de | - | Einladung zum Elternabend | Raum 2210, Beginn 1930. Parken Sie auf Platz 4821. Der Türcode wird vor Ort verraten.
de | - | Zugangsdaten | Ihr Benutzername: 482913. Das Passwort kommt mit der Post.
de | - | Abstimmung | Stimme für Ana: SMS mit Code 4821 an 77310.
de | - | Rezept bereit | Ihr Medikament liegt zur Abholung bereit. Abholnummer 4821.
de | - | Störung | Fehler 5032 bei der Anmeldung, Code 77310. Version 4.8.21.
de | - | Dein Paketlabel | Der QR-Code für die Filiale hängt an. Auftragsnummer 48291377. Porto 5,49 €.
de | - | Geänderte Öffnungszeiten | Ab 02.01. öffnen wir 0900 bis 1830. Hotline 0800 482913. Kundenportal: neuer Login ab 15.01.2027.
de | - | Ihre Prämie | Nur noch 2500 Punkte bis zur Prämie. Prämiencode 48291. Teilnahmenummer 7731904.
de | - | Vereinsnachrichten | Der Code fürs Tor ist jetzt neu, fragt Bo. Beitrag 2027: 120 Euro. Konto 48291377.
de | - | Umfrage | Ihr Umfragecode: 48291. Dauer: 10 Minuten.
de | - | Ihr Hotel | Bestätigungscode: X7K2PQ / Kostenlose Stornierung bis 24 Stunden vorher
de | - | Dein Code | Wir haben einen Bestätigungscode an dein Handy •••• 4821 geschickt.
de | - | Sicherheit | Geben Sie Ihre TAN nie weiter, Sperr-Notruf: 116 116
de | - | Kite | Den Abholcode schicken wir dir, sobald alles da ist. / Bestellung / 482913
de | - | Kontoübersicht | Konto 48291377 / TAN-Verfahren: pushTAN
de | - | Hilfe | Sperr-Notruf 116 116 / PIN ändern
de | - | Nordbank | Konto 48291377: PIN geändert
de | - | [482913] Kein Bestätigungscode erhalten | Wir schauen uns das an.
de | - | Ein Geschenk | Dein Einmalcode: 482913 / 10 % auf alles
de | - | Ein Geschenk | Dein einmaliger Code: 482913 / 10 % auf alles
de | - | Nur für dich | Dein Geheimcode: 482913 / 10 % auf alles
de | - | Deine Bestellung | Lampe Fjord / Code: 48291 / Anmeldung
de | - | Telefontermin | Einwahl: +49 30 4829130 / Zugangscode: 482913
de | - | Telefonkonferenz am Montag | Zugangscode: 482913
de | - | Kite | Anmeldefehlercode: 50126
de | - | Kite | Die Anmeldung schlug mit Code 5021 fehl.
de | - | PIN 2027: was sich ändert | Mehr dazu im Artikel.
de | - | Uhrzeit | Der Anmeldecode gilt bis: 1430 Uhr
de | - | Kite | Unsere TAN kommt immer von: 48291
de | - | Gewinnspiel | Gib den Code 482913 auf unserer Aktionsseite ein und gewinne.
de | - | Notfall | Geben Sie niemals eine TAN weiter. / 24 Stunden erreichbar / 116 116
de | - | Notfall | Geben Sie niemals eine TAN weiter. / 24 Stunden erreichbar / 4821
de | - | Ihr Kontoauszug | Ihr Kontoauszug ist da. // Wir fragen niemals per E-Mail nach Ihrer PIN oder TAN. / Rund um die Uhr erreichbar / 116 116
de | - | Vorsicht vor Betrug | Geben Sie Ihre TAN nie weiter. / Notfall? / 116 116
de | - | Vorsicht vor Betrug | Geben Sie Ihre TAN nie weiter. / 116 117
de | - | Vorsicht vor Betrug | Wir fragen nie nach Ihrer PIN. / Kite eG, Amtsgericht Berlin, HRB / 7666
de | - | Kite | Geben Sie Ihre TAN nie weiter, der Service: 95588
de | - | Kite | Verwende den Code zur Anmeldung, dein Konto: 48291377
de | - | Dein Geburtstagsgutschein | Alles Gute! Dein Code: 48291377. Gib ihn im Shop ein.
de | - | Dein Gutschein | Alles Gute! Dein Code: 48291377. Gib ihn im Shop ein.
de | - | Dein Willkommensrabatt | Danke für deine Anmeldung zum Newsletter! Dein Code: KT7X2PQ
de | - | Dein Willkommensgeschenk | Danke für deine Anmeldung! / Dein Code: 48291377 / Einfach im Shop eingeben.
de | - | Dein Treuerabatt | Hallo Ana, gib den Code 48291377 beim nächsten Einkauf ein.
de | - | Tischreservierung | Bestätigungscode: 482913
de | - | Terminbuchung | Bestätigungscode: 482913
de | - | Vorbestellung | Ihre Vorbestellung ist da. / Bestätigungscode: 482913
de | - | Tischreservierung | Ihr Bestätigungscode: 482913 / Geben Sie ihn am Einlass an.
de | - | Terminbestätigung | Ihr Termin am 14.01.2027 / Bestätigungscode: 482913
de | - | Impftermin | Ihr Impftermin: 14.01.2027, 08:30 Uhr / Bestätigungscode: 48291377
de | - | Anmeldebestätigung | Sie sind für den Kurs „Yoga am Morgen“ angemeldet. / Bestätigungscode: 482913 / Beginn: 14.01.2027, 08:30 Uhr
de | - | Ihr Termin | Bestätigungscode: 482913 / Bitte geben Sie diesen Code bei Fragen an.
de | - | 3 Monate gratis | Dein Aktivierungscode: KT7X2PQ. Registriere dich auf klangwelt.example.
de | - | Dein Gratismonat | Dein Aktivierungscode: 48291377 / Melde dich an und gib ihn ein.
de | - | Deine Kinofreikarte | Dein Code: 48291377 / Melde dich an und gib den Code ein.
de | - | Kite | Ihr Sicherheitscode (SMS-TAN) ist 5 Minuten gültig.
de | - | Einmalpasswort | Sie erhalten Ihr Einmalpasswort als SMS-TAN.
de | - | Ihre Bestellung 7731904 | Bremsscheibe vorn / Hersteller: Kite / Herstellercode: 48291377 / Preis: 24,90 €
de | - | Bremsscheibe | Hersteller-Code: 48291377
de | - | Gewerbe | Branchencode: 48291
de | - | Ihre Uhr | Authentizitätscode: 48291377
de | - | AW: Login | Hallo Frau Lindner, der Bestätigungscode 482913 ist abgelaufen. Bitte fordern Sie einen neuen an.
de | - | AW: Login | Hallo Frau Lindner, / der Code 482913 ist leider abgelaufen. Bitte fordern Sie einen neuen an.
de | - | AW: Login | Der Bestätigungscode 482913 wurde bereits verwendet.
de | - | Problem mit dem Code | Der Bestätigungscode 482913 funktioniert nicht. Könnt ihr mir helfen?
de | - | Problem mit dem Code | Der Bestätigungscode 482913 funktioniert bei mir nicht, und ich brauche einen neuen.
de | - | AW: Login | Der von Ihnen genannte Bestätigungscode 482913 ist ungültig.
de | - | AW: Login | Der Bestätigungscode 482913 ist nicht mehr gültig.
de | - | Problem mit dem Code | Mein Bestätigungscode: 482913. / Der Code 482913 geht nicht.
de | - | Ihre Buchung | Den Türcode erhalten Sie am Anreisetag. // Ferienhaus Seeblick / 18609
de | - | Ihre Buchung | Den Türcode erhalten Sie am Anreisetag. // 18609 / Seeblick
de | - | Ihre Bestellung | Kapitelcode: 48291
de | - | Dein Rücksende-Code | Zeige diesen Code im Laden vor: / 48291377 / Gültig bis 14.01.2027 / Kite GmbH, Ring 5, 10115 Berlin
de | - | Neues Limit | Für Aufträge ab 5000,- EUR brauchen Sie eine neue TAN.
de | - | Neues Limit | Für Aufträge ab 5000,-- EUR brauchen Sie eine neue TAN.
de | - | Neues Limit | Ihr Limit für Aufträge mit TAN: 5000,- Euro
de | - | Kite | Zur Freigabe der Zahlung von 1250,- geben Sie bitte Ihre TAN ein.
de | - | Kite | Zur Freigabe der Zahlung von 1250,– € geben Sie bitte Ihre TAN ein.
de | - | Kite | Zur Freigabe der Zahlung von 1250.– geben Sie bitte Ihre TAN ein.
de | - | Dein Rabatt | Danke für deine Anmeldung zum Newsletter! Dein Code: KT7X2PQ
de | - | Reservierung | Bestätigungscode: 482913
de | - | Buchungsbestätigung | Ihr Termin am 14.01.2027 / Bestätigungscode: 482913
de | - | Vorsicht vor Betrug | Geben Sie Ihre TAN nie weiter. / Karte sperren / 116 116
de | - | Ihre Bestellung 7731904 | Bremsscheibe vorn / Herstellernummer: 48291377 / Preis: 24,90 €
de | - | Neues Limit | Für Aufträge ab 5000 EUR brauchen Sie eine neue TAN.
de | - | Kite | Zur Freigabe der Zahlung von 1250,- € geben Sie bitte Ihre TAN ein.
de | - | Ihre Karte | Ihre neue Karten-PIN erhalten Sie per Post. / Nordbank AG / Friedrichswall 10 / 30159
de | - | Ihre Karte | Sie haben eine neue PIN angefordert. Sie erhalten sie in den nächsten Tagen per Post. / Nordbank AG, / Friedrichswall 10, / 30159
de | - | Sicher bleiben | Eine TAN ist nur 5 Minuten gültig. / So erkennen Sie Betrug. / 48291 / Menschen haben mitgemacht.
de | - | Buchungsbestätigung | Bestätigungscode: 482913 / Geben Sie den Code bitte am Empfang ab.
de | - | Ihre Reservierung | Bestätigungscode: 482913 / Bitte geben Sie diesen Code unserem Fahrer.
de | - | Dein Kite-Code | Dein Code: 48291377 / Zeig ihn in unserer Filiale vor.
de | - | Dein Code | Dein Code: 482913 / Nutze ihn für unsere Umfrage.
de | - | Problem mit dem Code | Mein Bestätigungscode: 482913. / Wenn ich ihn eingebe, kommt ein Fehler: Der Code 482913 ist ungültig.
fr | - | Votre commande | Commande n° 482913 confirmée. Code postal : 75011.
fr | - | Offre spéciale | Code promo : 482913, -20 % sur tout le site.
fr | - | Bienvenue | Merci de confirmer votre adresse e-mail en cliquant sur le lien. Votre numéro client : 482913. Code postal 75011.
fr | - | Facture | Facture n° 20264821, code client 77310, échéance 15/01/2027, montant 1500 EUR, SIRET 482 913 775 00021.
fr | - | Votre carte cadeau | Carte cadeau de 50 €. Code PIN : 4821. Numéro 6006 4912 3456 7890.
fr | - | Rappel | Réunion le 12 mai 2027 à 1430, salle 4210. Code d'accès à la réunion : 482913.
fr | - | Votre commande | Votre commande n°482913 est validée, code de suivi n°77310.
fr | - | Votre hôtel | Code de confirmation : X7K2PQ / Annulation gratuite jusqu'à 24 heures avant
fr | - | Votre code | Nous avons envoyé un code de vérification au •••• 4821.
fr | - | Sécurité | Ne partagez jamais votre code de vérification, service client : 3639
fr | - | Reçu | Code d'autorisation : 048291 / Montant : 35,00 EUR / Sous 48 heures
fr | - | Pour vous | Code à usage unique : 482913 / -20 % sur tout
fr | - | Kite | Code de transaction : 48291377 / Ne partagez jamais votre mot de passe. Connectez-vous pour voir les détails.
fr | - | Votre commande | Lampe Fjord / Code : 48291 / Connectez-vous pour voir la commande
fr | - | Mentions | Code APE : 6201Z / Connexion
fr | - | Mentions | Code NAF : 6201Z / Connexion
fr | - | Webinaire | Code d'accès : 482913
fr | - | Re: Connexion | Le code de vérification 482913 a expiré.
fr | - | Re: Connexion | Le code de vérification 482913 n'est plus valable.
fr | - | Votre réservation | Code de confirmation : 482913 / Merci d'indiquer ce code à votre arrivée.
fr | - | Votre code Kite | Votre code : 48291377 / Présentez-le dans votre agence.
es | - | Tu pedido | Número de pedido: 482913. Código postal: 28013.
es | - | Descuento | Código de descuento: 482913. Ahorra 10 EUR.
es | - | Factura | Factura 48291377. Código de cliente 7731. Código de barras 8412345678905. CP 28013.
es | - | Aviso de seguridad | Nuevo inicio de sesión el 30/12/2026. Madrid 28013. Si no fuiste tú, cambia tu contraseña. Caso 482913.
es | - | Cupón | Usa el código 482913 y ahorra 10 €. Tienda 4821.
es | - | Recibo | Código de operación 482913. Importe 1500 EUR. Tarjeta 4821.
es | - | Tu hotel | Código de confirmación: X7K2PQ / Cancelación gratuita hasta 24 horas antes
es | - | Tu código | Hemos enviado un código de verificación al •••• 4821.
es | - | Seguridad | No compartas tu código de verificación, atención al cliente: 48291
es | - | Recibo | Código de autorización: 048291 / Importe: 35,00 EUR / En 48 horas
es | - | Para ti | Código de un solo uso: 482913 / 20 % de descuento
es | - | Kite | Código de transacción: 48291377 / No compartas tu contraseña. Inicia sesión para ver más.
es | - | Tu pedido | Lámpara Fjord / Código: 48291 / Inicia sesión para ver tu pedido
es | - | Factura | Código identificativo: 48291377
es | - | Kite | Código de usuario: 48291. Inicia sesión. No compartas tu contraseña.
es | - | Re: Acceso | El código de verificación 482913 ha caducado.
es | - | Su reserva | Código de confirmación: 482913 / Indique este código en la recepción.
es | - | Tu código Kite | Tu código: 48291377 / Muéstralo en nuestra sucursal.
it | - | Fattura | Numero fattura: 482913. Codice cliente: 556677. Codice fiscale richiesto.
it | - | Sconto | Codice sconto: 482913, solo oggi.
it | - | Buono sconto | Usa il codice 482913 alla cassa e risparmi 10 euro. Partita IVA 01234567890.
it | - | Fattura | Fattura 20264821. Codice destinatario M5UXCR1. Codice fiscale LNDNAA90A41F205X. Totale 1500 euro.
it | - | Prenotazione | Codice prenotazione X7K2PQ, PIN 4821, camera 4210.
it | - | Ordine confermato | Codice di conferma: 48291377. Totale 48,29 €.
it | - | Per te | Codice monouso: 482913 / Sconto 20%
it | - | Kite | Codice operazione: 48291377 / Non condividere la password. Accedi per i dettagli.
it | - | Il tuo ordine | Lampada Fjord / Codice: 48291 / Accedi per vedere l'ordine
it | - | Pratica | Codice identificativo della pratica: 482913
it | - | Fattura | Codice SDI: T4ZKR3H / Accedi al tuo account
it | - | Fattura | Codice Univoco: T4ZKR3H / Accedi al tuo account
it | - | Videoconferenza | Codice di accesso: 482913
it | - | Scadenza IMU | Codice tributo: 3918 / Accedi per pagare
it | - | Bolletta | Codice contratto: 48291377 / Scadenza: 15 gennaio / Accedi per pagare
it | - | Re: Accesso | Il codice di verifica 482913 è scaduto.
pt-BR | - | Seu pedido | Número do pedido: 482913. Código de rastreio: 77889900.
pt-BR | - | Pedido | Pedido 482913. Cupom 77310. CEP 01310-100. Código do produto 48213.
pt-BR | - | Alerta de login | Novo acesso à sua conta em 30/12/2026, São Paulo 01310-100. Protocolo 48291377.
pt-BR | - | Boleto | Código de barras 34191.79001 01043.510047 91020.150008 1 48291377. Vencimento 15/01/2027.
pt-BR | - | Seu código | Enviamos um código de verificação para •••• 4821.
pt-BR | - | Recibo | Código de autorização: 048291 / Valor: R$ 35,00 / Em 48 horas
pt-BR | - | NFS-e 4821 | Código de verificação: 8UVR-CHWB
pt-BR | - | Nota fiscal | Número da nota: 4821 / Código de verificação: 8UVR-CHWB / Valor: R$ 1.500,00
pt-BR | - | Imposto | Código da receita: 2089 / Vence em 24 horas / Entre para pagar
pt-BR | - | Re: Acesso | O código de verificação 482913 já não é válido.
pt-BR | - | Sua reserva | Código de confirmação: 482913 / Informe o código na recepção.
pt-PT | - | Desconto | Código promocional: 482913. Válido até 31.03.2026.
pt-PT | - | O seu hotel | Código de confirmação: X7K2PQ / Cancelamento grátis até 24 horas antes
nl | - | Factuur | Factuurnummer 482913, postcode 1012 AB, kortingscode 7731.
nl | - | Actie | Gebruik actiecode 482913 en krijg 10 euro korting. Winkelnummer 4821.
nl | - | Beveiligingsmelding | Nieuwe aanmelding op 30-12-2026 om 09:41. Amsterdam 1012 AB. Referentie 482913.
nl | - | Je tickets | Reserveringscode X7K2PQ. Stoel 14A. Zaal 4210.
nl | - | Bestelling bevestigd | Bevestigingscode: 48291377. Totaal 48,29 €.
nl | - | Je hotel | Bevestigingscode: X7K2PQ / Gratis annuleren tot 24 uur van tevoren
nl | - | Bon | Terminal 48291377 / PIN akkoord
nl | - | Voor jou | Je eenmalige code: 482913 / 20% korting
nl | - | Telefonische vergadering | Toegangscode: 482913
nl | - | Re: Inloggen | De verificatiecode 482913 is niet meer geldig.
nl | - | Uw boeking | Geef deze code door: 482913
nl | - | Overleg | Maandag overleggen we telefonisch. / Toegangscode: 482913
nl | - | Telefonisch teamoverleg | Toegangscode: 482913
sv | - | Rabatt | Rabattkod: 482913. Ordernummer 778899.
sv | - | Din faktura | Fakturanummer 48291377, OCR 7731904482, bankgiro 482-9137, kundnummer 4821. Ange OCR vid betalning.
sv | - | Ny inloggning | Ny inloggning 2026-12-30 kl. 09.41 i Stockholm 111 22. Ärende 482913. Byt lösenord om det inte var du.
sv | - | Rabattkod | Din rabattkod är 48291377. Ange den i kassan.
sv | - | Enkät | Enkätkod: 48291. Tack!
sv | - | Ditt hotell | Bekräftelsekod: X7K2PQ / Gratis avbokning upp till 24 timmar före
sv | - | Kvitto | Terminal 48291377 / PIN verifierad
sv | - | Till dig | Din engångskod: 482913 / 20 % rabatt
sv | - | Veckans möte | Åtkomstkod: 482913
sv | - | I morgon | Möteskod: 482913
sv | - | Sv: Inloggning | Verifieringskoden 482913 har gått ut.
sv | - | Din bokning | Kod för din tur: 48291
sv | - | Din bokning | Turkod: 48291
sv | - | Inbjudan till möten | Åtkomstkod: 482913
sv | - | Mötets kod | Åtkomstkod: 482913
da | - | Tilbud | Rabatkode: 482913. Ordrenummer 778899. Skift adgangskode her.
da | - | Din ordre | Ordrenummer 482913. Rabatkode: VINTER20. Postnr. 2100 København.
da | - | Nyt login | Nyt login den 30.12.2026 fra 2100 København. Sag 482913.
da | - | Undersøgelse | Kode til undersøgelsen: 48291.
da | - | Dit hotel | Bekræftelseskode: X7K2PQ / Gratis afbestilling indtil 24 timer før
da | - | Kite | Vi har sendt en engangskode. / Kundeservice / 48 29 13 77
da | - | Møde i morgen | Mødekode: 482913
da | - | Ugentligt møde | Adgangskode: 482913
da | - | Sv: Log ind | Bekræftelseskoden 482913 er udløbet.
da | - | Din bestilling | Kode til turen: 48291
nb | - | Tilbud | Rabattkode: 482913. Ordrenummer 778899.
nb | - | Faktura | KID 48291377, kontonummer 1503 48 29137, beløp 1500 kr, kundenummer 77310.
nb | - | Timebestilling | Time 12.01.2027 kl. 1430. Referanse 482913. Kode til parkering: P4821
nb | - | Hotellet ditt | Bekreftelseskode: X7K2PQ / Gratis avbestilling inntil 24 timer før
nb | - | Møte i morgen | Tilgangskode: 482913
nb | - | Sv: Innlogging | Bekreftelseskoden 482913 virker ikke.
nb | - | Din bestilling | Turkode: 48291
nb | - | Bekreftelse på reservasjon | Bekreftelseskode: 482913 / Oppgi koden i resepsjonen.
nb | - | Dine møter i dag | Tilgangskode: 482913
fi | - | Tarjous | Alennuskoodi: 482913. Tilausnumero 778899.
fi | - | Tilausvahvistus | Tilausnumero 482913. Alennuskoodi TALVI20. Postinumero 00100 Helsinki. Seurantakoodi JJFI482913.
fi | - | Uusi kirjautuminen | Uusi kirjautuminen tilillesi 30.12.2026, 00100 Helsinki. Tapaus 482913.
fi | - | Hotellisi | Vahvistuskoodi: X7K2PQ / Varaus kahdelle
fi | - | Vs: Kirjautuminen | Vahvistuskoodi 482913 on vanhentunut.
pl | - | Zamówienie | Numer zamówienia: 482913. Kod rabatowy: 7731. Kod pocztowy 00-950.
pl | - | Faktura | Numer klienta 482913, NIP 5252482913, kod kreskowy 5901234123457, kod produktu 48213.
pl | - | Nowe logowanie | Nowe logowanie 30.12.2026 09:41, Warszawa 00-838. Zgłoszenie 482913. Jeśli to nie Ty, zmień hasło.
pl | - | Ankieta | Kod ankiety: 48291. Dziękujemy.
pl | - | Wizyta | Wizyta 12.01.2027 o 14:30. Kod recepty 4829. PESEL potrzebny.
pl | - | Twój hotel | Kod potwierdzenia: X7K2PQ / Bezpłatne odwołanie do 24 godzin przed
pl | - | Twój kod | Wysłaliśmy kod weryfikacyjny na numer •••• 4821.
pl | - | Paragon | Kod autoryzacji: 048291 / Kwota: 35,00 zł
pl | - | Kite | Kod transakcji: 48291377 / Nie udostępniaj hasła. Zaloguj się.
pl | - | Odp: Logowanie | Kod weryfikacyjny 482913 już wygasł.
pl | - | Potwierdzenie rezerwacji | Kod potwierdzenia: 482913 / Podaj ten kod w recepcji.
cs | - | Objednávka | Číslo objednávky: 482913. Slevový kód: 7731.
cs | - | Sleva | Slevový kód 482913 uplatněte v košíku. Objednávka č. 773190.
cs | - | Nové přihlášení | Nové přihlášení 30.12.2026, Praha 110 00. Případ 482913. Variabilní symbol 48291377.
cs | - | Průzkum | Kód průzkumu: 48291.
cs | - | Váš hotel | Potvrzovací kód: X7K2PQ / Zrušení zdarma do 24 hodin předem
cs | - | Účtenka | Autorizační kód: 048291 / Částka: 350,00 Kč
cs | - | Re: Přihlášení | Ověřovací kód 482913 vypršel.
sk | - | Objednávka | Číslo objednávky: 482913. Zľavový kód: 7731.
sk | - | Faktúra | Faktúra 20264821, variabilný symbol 48291377, suma 1500 EUR, zákaznícky kód 77310.
sk | - | Objednávka prijatá | Číslo objednávky 482913, kód tovaru 77310, PSČ 811 01.
sk | - | Doklad | Autorizačný kód: 048291 / Suma: 35,00 EUR
hr | - | Narudžba | Broj narudžbe: 482913. Kod za popust: 7731. Kod nas 2026.
hr | - | Nova prijava | Nova prijava 30.12.2026., Zagreb 10000. Predmet 482913.
hr | - | Račun | Račun 48291377, šifra kupca 7731, iznos 48,29 EUR.
hr | - | Račun | Identifikacijski kod: 48291377
hu | - | Rendelés | Rendelésszám: 482913. Kuponkód: 7731. Minden működik 2026.
hu | - | Rendelés | Rendelésszám: 482913. Kuponkód: TEL2026. Irányítószám: 1051 Budapest.
hu | - | Új bejelentkezés | Új bejelentkezés 2026.12.30., Budapest 1051. Ügyszám: 482913.
hu | - | Felmérés | A felmérés kódja: 48291.
hu | - | Szállás | Megerősítő kód: X7K2PQ / Foglalás két főre
hu | - | Biztonság | Ne ossza meg az ellenőrző kódját, ügyfélszolgálat: 48291
hu | - | Átutalás | OTP Bank: 48291377
hu | - | OTP Bank értesítő | Kártya / •••• 4821
hu | - | OTP Bank értesítő | Kártya / 4821
hu | - | Számla | OTP Bank , 1051 Budapest
ro | - | Comanda | Numărul comenzii: 482913. Cod de reducere: 7731.
ro | - | Comanda ta | Comanda nr. 482913 a fost expediată. Cod poștal 010011. Cod reducere: IARNA20.
ro | - | Conectare nouă | Conectare nouă pe 30.12.2026, București 010011. Dosar 482913.
ro | - | Hotelul tău | Cod de confirmare: X7K2PQ / Anulare gratuită cu 24 de ore înainte
ro | - | Chitanță | Cod de autorizare: 048291 / Suma: 35,00 RON / În 48 de ore
ro | - | Factura | Cod de identificare fiscală 48291377
ro | - | Date firmă | Cod unic de înregistrare: 48291377
ro | - | Date firmă | Cod unic de înregistrare: 48291377 / Valabil 24 ore
ca | - | Comanda | Número de comanda: 482913. Codi de descompte: 7731.
ca | - | Nou inici de sessió | Nou inici de sessió el 30/12/2026, Barcelona 08001. Cas 482913.
ca | - | El teu hotel | Codi de confirmació: X7K2PQ / Cancel·lació gratuïta fins a 24 hores abans
ru | - | Ваш заказ | Номер заказа: 482913. Промокод: 7731. Индекс 101000.
ru | - | Скидка 20% | Введите промокод 482913 до 31.12.2026. Код товара 77310. Телефон 8 800 482 91 37.
ru | - | Новый вход | Новый вход в аккаунт 30.12.2026, Москва 101000. Обращение 482913. Если это были не вы, смените пароль.
ru | - | Опрос | Код опроса: 48291. Спасибо.
ru | - | Счёт | Лицевой счёт 48291377, сумма 1500 руб., код подразделения 770-001.
ru | - | Отель | Код подтверждения брони: X7K2PQ
ru | - | Безопасность | Никому не сообщайте код подтверждения, горячая линия: 900482
ru | - | Чек | Код авторизации: 048291 / Сумма: 350,00 руб.
ru | - | Для вас | Секретный код: 482913 / Скидка 20%
ru | - | Kite | Код операции: 48291377 / Никому не сообщайте пароль. Войдите в кабинет.
ru | - | Вебинар | Код доступа: 482913
ru | - | Re: Вход | Код подтверждения 482913 истёк.
ru | - | Подтверждение бронирования | Код подтверждения: 482913 / Укажите этот код при заселении.
uk | - | Замовлення | Номер замовлення: 482913. Промокод: 7731.
uk | - | Замовлення | Номер замовлення 482913. Код товару: 77310. Поштовий індекс 01001.
uk | - | Новий вхід | Новий вхід 30.12.2026, Київ 01001. Звернення 482913.
uk | - | Опитування | Код опитування: 48291.
uk | - | Готель | Код підтвердження бронювання: X7K2PQ
uk | - | Чек | Код авторизації: 048291 / Сума: 350,00 грн
uk | - | Рахунок | Ідентифікаційний код 48291377
uk | - | Документ | код ЄДРПОУ: 48291377 / Увійдіть в кабінет
uk | - | Re: Вхід | Код підтвердження 482913 вже не працює.
uk | - | Підтвердження бронювання | Код підтвердження: 482913 / Вкажіть цей код під час заселення.
bg | - | Поръчка | Номер на поръчка: 482913. Код за отстъпка: 7731.
bg | - | Ново влизане | Ново влизане на 30.12.2026, София 1000. Случай 482913.
bg | - | Хотел | Код за потвърждение: X7K2PQ / Резервация за двама
el | - | Παραγγελία | Αριθμός παραγγελίας: 482913. Κωδικός έκπτωσης: 7731.
el | - | Παραγγελία | Αριθμός παραγγελίας: 482913. Εκπτωτικός κωδικός: XEIM20. Ταχυδρομικός κώδικας 10431.
el | - | Νέα σύνδεση | Νέα σύνδεση στις 30/12/2026, Αθήνα 10431. Υπόθεση 482913.
el | - | Έρευνα | Κωδικός έρευνας: 48291.
el | - | Λογαριασμός | Κωδικός πελάτη 482913, κωδικός πληρωμής RF48291377, ποσό 48,29 €.
el | - | Ξενοδοχείο | Κωδικός επιβεβαίωσης κράτησης: X7K2PQ
tr | - | Sipariş | Sipariş numarası: 482913. İndirim kodu: 7731.
tr | - | Yeni giriş | Hesabınıza 30.12.2026 tarihinde giriş yapıldı, İstanbul 34000. Talep 482913.
tr | - | Anket | Anket kodu: 48291.
tr | - | Fatura | Abone no 48291377, tesisat 7731904, son ödeme 15.01.2027, 482,91 TL.
tr | - | Otel | Rezervasyon onay kodu: X7K2PQ
tr | - | Güvenlik | Doğrulama kodunuzu kimseyle paylaşmayın, müşteri hizmetleri: 4440724
tr | - | Fiş | Onay kodu: 048291 / Tutar: 350,00 TL
tr | - | Banka | Şube kodu: 4821 / Giriş yapın / 24 saat
tr | - | Rezervasyonunuz | Tur kodu: 48291
id | - | Pesanan | Nomor pesanan: 482913. Kode promo: 7731. Kode pos 10110.
id | - | Pesanan Anda | Nomor pesanan 482913 / Kode promo: 77310 / Kode pos 10110
id | - | Login baru | Login baru pada 30/12/2026, Jakarta 10110. Kasus 482913.
id | - | Survei | Kode survei: 48291
id | - | Tagihan | ID pelanggan 48291377, kode bayar 7731904, total Rp 48.291.
id | - | Hotel Anda | Kode konfirmasi: X7K2PQ / Pembatalan gratis hingga 24 jam sebelumnya
id | - | Keamanan | Jangan bagikan kode OTP Anda, pusat layanan: 1500482
id | - | Untukmu | Kode rahasia: 482913 / Diskon 20%
id | - | Kite | Kode transaksi: 48291377 / Jangan bagikan kata sandi. Masuk untuk detail.
vi | - | Đơn hàng | Mã đơn hàng: 482913. Mã giảm giá: 7731.
vi | - | Xác nhận đơn hàng | Mã đơn hàng: 482913 / Mã giảm giá: 77310 / Mã vận đơn 48291377
vi | - | Đăng nhập mới | Đăng nhập mới lúc 09:41 30/12/2026, Hà Nội 100000. Yêu cầu số 482913.
vi | - | Khảo sát | Mã khảo sát: 48291
vi | - | Đặt phòng | Mã xác nhận đặt phòng: X7K2PQ
vi | - | Bảo mật | Không chia sẻ mã OTP, hotline: 19004829
vi | - | Giao dịch | Mã giao dịch: 48291377 / Không chia sẻ mật khẩu. Đăng nhập để xem.
ar | - | طلبك | رقم الطلب: ٤٨٢٩١٣. رمز الخصم: 7731.
ar | - | تسجيل دخول جديد | تم تسجيل دخول جديد في 30/12/2026، الرياض 11564. رقم الحالة 482913.
ar | - | استبيان | رمز الاستبيان: 48291
ar | - | فندقك | رمز التأكيد: X7K2PQ / إلغاء مجاني حتى 24 ساعة قبل
ar | - | الأمان | لا تشارك رمز التحقق، الخط الساخن: 19623
fa | - | سفارش شما | شماره سفارش: ۴۸۲۹۱۳. کد تخفیف: ۷۷۳۱.
fa | - | سفارش شما | شماره سفارش: ۴۸۲۹۱۳ / کد تخفیف: ۷۷۳۱۰ / کد پستی ۱۱۳۶۵
fa | - | ورود جدید | ورود جدید در ۱۴۰۵/۱۰/۰۹، تهران ۱۱۳۶۵. شماره پرونده ۴۸۲۹۱۳.
fa | - | امنیت | کد تأیید را به کسی ندهید، پشتیبانی: 48291377
fa | - | Kite | کد تراکنش: 48291377 / رمز عبور را به کسی ندهید. ورود
he | - | ההזמנה שלך | מספר הזמנה: 482913. קוד קופון: 7731. מיקוד 6100001.
he | - | אישור הזמנה | מספר הזמנה: 482913. קוד קופון: HOREF20. מיקוד 6100001.
he | - | התחברות חדשה | התחברות חדשה בתאריך 30/12/2026, תל אביב 6100001. מספר פנייה 482913.
he | - | סקר | קוד הסקר: 48291
he | - | חשבון חשמל | מספר חוזה 48291377, קוד לקוח 7731, לתשלום עד 15/01/2027.
he | - | המלון שלך | קוד אישור: X7K2PQ / ביטול חינם עד 24 שעות לפני
he | - | אבטחה | אין לשתף את קוד האימות, מוקד: 48291
hi | - | आपका ऑर्डर | ऑर्डर नंबर: 482913. कूपन कोड: 7731. पिन कोड: 560001.
hi | - | आपका ऑर्डर | ऑर्डर नंबर 482913। कूपन कोड 77310। पिन कोड 110001।
hi | - | नया लॉगिन | 30/12/2026 को नया लॉगिन, दिल्ली 110001। केस नंबर 482913।
hi | - | सर्वेक्षण | सर्वेक्षण कोड: 48291
hi | - | बिजली बिल | खाता संख्या 48291377, उपभोक्ता कोड 7731, राशि ₹482।
hi | - | आपका होटल | पुष्टि कोड: X7K2PQ / 24 घंटे पहले तक मुफ्त रद्द
hi | - | सुरक्षा | ओटीपी साझा न करें, हेल्पलाइन: 155260
hi | - | Kite | लेनदेन कोड: 48291377 / पासवर्ड साझा न करें। लॉगिन करें।
th | - | คำสั่งซื้อ | หมายเลขคำสั่งซื้อ: 482913 / รหัสส่วนลด: 7731 / รหัสไปรษณีย์ 10110
th | - | ยืนยันคำสั่งซื้อ | หมายเลขคำสั่งซื้อ 482913 / รหัสส่วนลด 77310 / รหัสไปรษณีย์ 10110
th | - | การเข้าสู่ระบบใหม่ | มีการเข้าสู่ระบบเมื่อ 30/12/2026 กรุงเทพฯ 10110 หมายเลขเคส 482913
th | - | แบบสำรวจ | รหัสแบบสำรวจ: 48291
th | - | โรงแรม | รหัสยืนยันการจอง: X7K2PQ
th | - | แจ้งเตือน | ห้ามบอกรหัส OTP กับใคร Call Center: 1572
th | - | Kite | รหัสรายการ: 48291377 / อย่าบอกรหัสผ่าน เข้าสู่ระบบเพื่อดู
ja | - | ご注文の確認 | 注文番号：482913 / クーポンコード：7731 / 2026年5月12日 / 〒100-0001
ja | - | 会議のご案内 | ミーティングID: 829 1377 5001 / パスコード: 482913
ja | - | 新しいログイン | 2026年12月30日 09:41 に新しいログインがありました。東京都 100-0001。お問い合わせ番号 482913
ja | - | アンケート | アンケートコード：48291
ja | - | 電気料金のお知らせ | お客様番号 48291377、ご請求金額 7,731円、供給地点特定番号 03-0011-4829-1377
ja | - | ご予約のホテル | 確認コード：X7K2PQ / 24時間前までキャンセル無料
ja | - | お取引 | 銘柄コード：7203 / ログイン / 24時間
ja | - | お振込 | 支店コード：4821 / ログイン / 24時間
ja | - | Kite | お客様コード：48291377 / ログイン / 24時間
ja | - | 商品 | 有機JAS認証番号：482913
ko | - | 주문 확인 | 주문번호: 482913 / 할인 코드: 7731 / 2026년 5월 12일
ko | - | 회의 초대 | 회의 ID: 829 1377 5001 / 암호: 482913
ko | - | 새 로그인 | 2026년 12월 30일 새 로그인이 있었습니다. 서울 06133. 접수번호 482913
ko | - | 설문 | 설문 코드: 48291
ko | - | 요금 안내 | 고객번호 48291377, 납부금액 48,290원, 가상계좌 110-482-913775
ko | - | 호텔 예약 | 확인 코드: X7K2PQ / 24시간 전까지 무료 취소
ko | - | 보안 안내 | 인증번호를 알려주지 마세요, 고객센터: 15882100
ko | - | 주식 | 종목코드: 005930 / 로그인 / 24시간
ko | - | 인증 | 유기농 인증번호: 4829137
ko | - | 식품 | HACCP 인증번호: 4829137
zh-Hans | - | 订单确认 | 订单号：482913 / 优惠码：7731 / 2026年5月12日 / 邮编：100000
zh-Hans | - | 新登录提醒 | 您的账号于2026年12月30日09:41在北京100000登录。工单号482913。
zh-Hans | - | 问卷 | 问卷码：48291
zh-Hans | - | 电费通知 | 户号48291377，应缴金额482.91元，缴费代码7731。
zh-Hans | - | 您的酒店 | 确认码：X7K2PQ / 24小时前可免费取消
zh-Hans | - | 安全提醒 | 请勿泄露验证码，客服热线：95588。
zh-Hans | - | 收据 | 授权码：048291 / 金额：350.00元
zh-Hans | - | Kite | 交易代码：48291377 / 请勿泄露密码。登录查看。
zh-Hans | - | 电子发票 | 发票号码：48291377 / 校验码：482913
zh-Hans | - | 产品 | 防伪验证码：48291377
zh-Hans | - | 股票 | 股票代码：600519，登录查看，24小时有效
zh-Hant | - | 訂單確認 | 訂單編號：482913 / 優惠碼：7731 / 2026年5月12日 / 電話：02-2345-6789
zh-Hant | - | 會議邀請 | 會議 ID：829 1377 5001 / 密碼：482913
zh-Hant | - | 新的登入 | 您的帳號於 2026 年 12 月 30 日在台北 100001 登入。案件編號 482913。
zh-Hant | - | 安全提醒 | 請勿洩漏驗證碼，客戶服務熱線：2748 1234
zh-Hant | - | 收據 | 授權碼：048291 / 金額：350.00元
";

struct Case {
    language: &'static str,
    code: Option<&'static str>,
    subject: &'static str,
    text: String,
}

fn cases(table: &'static str) -> Vec<Case> {
    let read = |line: &'static str| {
        let fields: Vec<&str> = line.splitn(4, " | ").collect();
        let [language, code, subject, text] = fields[..] else { panic!("four fields: {line}") };
        let text = format!("{text}\n").replace(" // ", "\n\n").replace(" / ", "\n");
        Case { language, code: (code != "-").then_some(code), subject, text }
    };
    table.lines().filter(|line| !line.is_empty()).map(read).collect()
}

/// Says everything that is wrong at once, because one word changes many cases.
fn check(table: &'static str) {
    let wrong: Vec<String> = cases(table)
        .iter()
        .filter_map(|Case { language, code, subject, text }| {
            let found = find(subject, text);
            (found.as_deref() != *code).then(|| format!("{language}: {found:?}, not {code:?}: {subject} | {text:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn codes_are_found_in_every_language() {
    check(WITH_CODE);
}

#[test]
fn other_numbers_are_not_codes() {
    check(WITHOUT_CODE);
}

#[test]
fn every_language_has_samples() {
    let mut count: BTreeMap<&str, (usize, usize)> = LANGUAGES.split(' ').map(|language| (language, (0, 0))).collect();
    assert_eq!(count.len(), 35);
    for case in cases(WITH_CODE) {
        count.get_mut(case.language).expect(case.language).0 += 1;
    }
    for case in cases(WITHOUT_CODE) {
        count.get_mut(case.language).expect(case.language).1 += 1;
    }
    for (language, (with, without)) in &count {
        assert!(*with >= 2 && *without >= 1, "{language} has {with} with a code and {without} without");
    }
    assert!(cases(WITHOUT_CODE).len() >= 40);
}

/// The code of a mail that is only HTML, in the list and in the reader.
fn in_html(html: &str) -> Option<String> {
    // Every mail that was sent ends with a line break.
    let raw = html_mail(&format!("{html}\r\n"));
    let (header, body) = split(&raw);
    let code = content(&raw).envelope.code;
    assert_eq!(envelope(header, body).code, code, "list and reader");
    code
}

#[test]
fn a_page_may_split_its_code() {
    let digits = |open: &str, close: &str| "482913".chars().map(|digit| format!("{open}{digit}{close}\n")).collect::<String>();
    for (open, close) in [
        ("<td style='border:1px solid #ccc'>", "</td>"),
        ("<td><table><tr><td><p>", "</p></td></tr></table></td>"),
        ("<td><b>", "</b>&nbsp;</td>"),
    ] {
        let html = format!("<p>Your verification code is</p><table><tr>{}</tr></table><p>Thanks</p>", digits(open, close));
        assert_eq!(in_html(&html).as_deref(), Some("482913"), "{html}");
    }
    for (open, close) in
        [("<span>", "</span>"), ("<div style='display:inline-block'>", "</div>"), ("<span style='display:block'>", "</span>")]
    {
        let html = format!("<div>Your verification code is</div><div>{}</div><div>Thanks</div>", digits(open, close));
        assert_eq!(in_html(&html).as_deref(), Some("482913"), "{html}");
    }
    let halves = "<p>Your sign-in code:</p><p><span>482</span><span> – </span><span>913</span></p>";
    assert_eq!(in_html(halves).as_deref(), Some("482913"));
    let letters = "<p>Your sign-in code:</p><table><tr><td>F</td><td>7</td><td>K</td><td>2</td><td>P</td></tr></table>";
    assert_eq!(in_html(letters).as_deref(), Some("F7K2P"));
}

#[test]
fn a_page_with_everything_around_its_code() {
    let page = "<html><head><title>Mail 771122</title><style>.a{color:#482222;width:6000px}</style></head><body>
        <div style='display:none;max-height:0'>Use this code to sign in &#8203;&zwnj;&nbsp;&#8199;&#847;</div>
        <table width=600><tr><td><img src='https://img.x.example/4821.png' alt='Nordbank'></td></tr>
        <tr><td><h1>Sign in to Nordbank</h1><p>Hello Ana,</p><p>Enter this code within 10&nbsp;minutes:</p>
        <table><tr><td style='letter-spacing:8px;font-size:32px'><strong> 482913 </strong></td></tr></table>
        <p>Not you? <a href='https://x.example/r/778899'>Reset your password</a> or call +49 30 998877.</p></td></tr>
        <tr><td style='font-size:11px'>Nordbank AG, Ring 5, 10115 Berlin, HRB 556677<br>© 2026 Nordbank<br>
        <a href='https://x.example/u/112233'>Unsubscribe</a></td></tr></table></body></html>";
    assert_eq!(in_html(page).as_deref(), Some("482913"));
    let link_only = page
        .replace("Use this code to sign in", "")
        .replace("Enter this code within 10&nbsp;minutes:", "")
        .replace("<strong> 482913 </strong>", "<a href='https://x.example/s/482913'>Sign in</a>");
    assert_eq!(in_html(&link_only), None);
}

/// Nothing in the subject names it, and the box has nothing but the code.
#[test]
fn a_page_with_its_code_in_a_box_below() {
    let page = |start: &str, number: &str| {
        format!(
            "<html><body><table width=600><tr><td><h1>Kite</h1><p>{start}</p></td></tr>
            <tr><td><table><tr><td style='font-size:32px'><b>{number}</b></td></tr></table></td></tr>
            <tr><td style='font-size:11px'>Kite GmbH<br>Ring 5<br>10115<br>Berlin</td></tr></table></body></html>"
        )
    };
    for start in [
        "Sie haben einen Anmeldecode angefordert. Er ist 10 Minuten gültig.",
        "Du brauchst einen Bestätigungscode, um dein Konto zu aktivieren. Er gilt 24 Stunden.",
        "You requested a login code for Kite.<br>It expires in 10 minutes. Never share it.",
        "Your login code is ready.</p><p>Hi Ana,",
    ] {
        assert_eq!(in_html(&page(start, "482913")).as_deref(), Some("482913"), "{start}");
        assert_eq!(in_html(&page(start, "")), None, "{start}");
    }
}

/// Banks print the number to block a card in a box of its own.
#[test]
fn a_box_with_a_phone_number_is_not_a_code() {
    let page = |text: &str| {
        format!(
            "<html><body><table width=600><tr><td><h1>Nordbank</h1><p>Hallo Ana,</p>{text}<p>Dieser Sicherheitscode ist nur für
            Sie. Wir fragen niemals per E-Mail nach Ihrer PIN oder TAN.</p></td></tr>
            <tr><td><table><tr><td>Rund um die Uhr erreichbar</td></tr><tr><td><b>116 116</b></td></tr></table></td></tr>
            <tr><td style='font-size:11px'>Nordbank AG, Ring 5, 10115 Berlin</td></tr></table></body></html>"
        )
    };
    let with_code = page("<p>Ihr Bestätigungscode lautet:</p><p><b>604718</b></p>");
    assert_eq!(in_html(&with_code).as_deref(), Some("604718"));
    assert_eq!(in_html(&page("<p>Ihr Kontoauszug ist da.</p>")), None);
}

#[test]
fn a_quoted_code_is_an_old_one() {
    let answer = "<p>Thanks, that worked!</p><div>On 12 May Bo wrote:</div>";
    let quote = "<p>Your verification code is</p><h1>482913</h1>";
    let quoted = format!("{answer}<blockquote type='cite' style='border-left:1px solid #ccc'>{quote}</blockquote>");
    assert_eq!(in_html(&quoted), None);
    assert_eq!(in_html(&format!("{answer}{quote}")).as_deref(), Some("482913"));
    // Some set the code off as if it was a quotation.
    let set_off = "<p>Your sign-in code is:</p><blockquote>482913</blockquote><p>It is valid for 10 minutes.</p>";
    assert_eq!(in_html(set_off).as_deref(), Some("482913"));
}

#[test]
fn a_forwarded_code_is_still_one() {
    let page = "<div>Anfang der weitergeleiteten Nachricht:</div><br><blockquote type='cite'><div><b>Von: </b>Kite</div>\
                <div><b>Betreff: </b>Dein Anmeldecode</div><div><b>Datum: </b>31. Dezember 2026</div><br>\
                <p>Dein Anmeldecode lautet:</p><h1>482913</h1></blockquote>";
    let code = |subject: &str| {
        let head = format!("Subject: {subject}\nMIME-Version: 1.0\nContent-Type: text/html; charset=utf-8");
        content(&mail(&head, &format!("{page}\r\n"))).envelope.code
    };
    assert_eq!(code("Fwd: Dein Anmeldecode").as_deref(), Some("482913"));
    assert_eq!(code("Re: Dein Anmeldecode"), None);
}

#[test]
fn the_page_helps_out_when_the_text_has_no_code() {
    let mail = |text: &str| {
        let html = "<p>Your verification code is</p><h2>482913</h2>";
        let body =
            format!("--b\r\nContent-Type: text/plain\r\n\r\n{text}\r\n--b\r\nContent-Type: text/html\r\n\r\n{html}\r\n--b--\r\n");
        content(&super::mail("Subject: Your code\nContent-Type: multipart/alternative; boundary=b", &body)).envelope.code
    };
    assert_eq!(mail("Open this mail in a program that shows pages.").as_deref(), Some("482913"));
    assert_eq!(mail("Your verification code is 482913.").as_deref(), Some("482913"));
}

#[test]
fn half_a_code_is_no_code() {
    let header = b"Subject: Sign in\r\n";
    let text = b"Your verification code is 482913\r\nThank you\r\n";
    assert_eq!(envelope(header, text).code.as_deref(), Some("482913"));
    // The beginning of a mail ends anywhere.
    let first = text.windows(4).position(|four| four == b"4829").unwrap();
    for end in first..=first + 6 {
        assert_eq!(envelope(header, &text[..end]).code, None, "{end}");
    }
    let header = b"Subject: Sign in\r\nContent-Type: multipart/alternative; boundary=b\r\n";
    let part = "--b\r\nContent-Type: text/html\r\n\r\n<p>Your verification code is</p><p>48291";
    assert_eq!(envelope(header, part.as_bytes()).code, None);
    assert_eq!(envelope(header, format!("{part}3</p><p>Thanks").as_bytes()).code.as_deref(), Some("482913"));
}

#[test]
fn what_is_copied_is_what_has_to_be_typed() {
    for (written, copied) in [
        ("482913", "482913"),
        ("482 913", "482913"),
        ("482\u{a0}913", "482913"),
        ("482-913", "482913"),
        ("482\u{2011}913", "482913"),
        ("4 8 2 9 1 3", "482913"),
        ("4 8 2 - 9 1 3", "482913"),
        ("48 29 13", "482913"),
        ("4829 1375", "48291375"),
        ("\u{200e}482913\u{200f}", "482913"),
        ("*482913*", "482913"),
        ("**482913**", "482913"),
        ("<482913>", "482913"),
        ("“482913”", "482913"),
        ("G-482913", "482913"),
        ("FB-48291", "48291"),
        ("(482913)", "482913"),
        ("dkfmz-gjsoe", "dkfmz-gjsoe"),
        ("ABC-DEF", "ABC-DEF"),
        ("AB12-CD34", "AB12-CD34"),
        ("X7K 2PQ", "X7K2PQ"),
        ("X7K2PQ", "X7K2PQ"),
        ("१२३४५६", "123456"),
        ("๑๒๓๔๕๖", "123456"),
    ] {
        let code = find("Nordbank", &format!("Your verification code is:\n\n{written}\n\nThank you\n"));
        assert_eq!(code.as_deref(), Some(copied), "{written}");
    }
    // Parts of something longer, amounts, dates, and what only stands in for a number.
    for written in [
        "4829137512",
        "482 913 775",
        "4829 1375 1122 3344",
        // Half of a code is worse than none.
        "4829 137",
        "X7K2 PQ9",
        "X7K2 PQ9M RT4W",
        "+49 30 482913",
        "48,29",
        "4829.13",
        "1.482.913",
        "12:30",
        "12.05.2026",
        "2026-05-12",
        "12/05/2026",
        "$4829",
        "4829 €",
        "4829%",
        "#482913",
        "**4821",
        "****4821",
        "XXXX4821",
        "•••• 4821",
        "RE-482913",
        "482913/26",
        "v4829",
        "4829px",
        "482_913",
        "ana4829@x.example",
        "x.example/482913",
        "4829.pdf",
        "CODE",
        "NORDBANK",
        "SIGN-IN",
    ] {
        let code = find("Nordbank", &format!("Your verification code is:\n\n{written}\n\nThank you\n"));
        assert_eq!(code, None, "{written}");
    }
}

#[test]
fn odd_mail_does_no_harm() {
    let pieces = [
        "Your code is ",
        "482913",
        " ",
        "\n",
        "-",
        "٤",
        "é",
        "e\u{301}",
        "\u{200f}",
        "码",
        "验证",
        "รหัส",
        "Ａ",
        "*",
        ".",
        "<",
        "G-",
        "9",
    ];
    let mut seed = 7_u64;
    for length in 0..3000 {
        let mut text = String::new();
        for _ in 0..length % 40 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
        }
        let (subject, _) = text.split_at(text.floor_char_boundary(text.len() / 3));
        if let Some(code) = find(subject, &text) {
            let letters = code.chars().filter(|c| *c != '-').count();
            assert!((4..=10).contains(&letters), "{code} in {text:?}");
        }
    }
}

#[test]
fn long_mail_is_read_quickly() {
    let article = "Security news of the week: 4821 readers logged in, 1500 EUR were saved, order 778899 came on 12.05.2026.\n\
                   Our shop has 2500 new products. Use the discount code SPRING25 until 31 March and enter it at the checkout.\n\n\
                   5521\n\nMore about codes and passwords in the next issue, with 12 pages.\n\n";
    // Without optimisation everything takes about thirty times as long.
    let slower = if cfg!(debug_assertions) { 60 } else { 1 };
    let odd = [
        "482913\n",
        "4 8 2 9 1 3 ",
        "7",
        "a",
        "code ",
        "A-",
        "482913 x ",
        "code nr. 482913 and ",
        "*4821 **",
        "输入",
        "код-",
        "n° ",
        "x nr\n482913\n",
        "x 012\n482913\n",
        "You requested a login code.\nIt expires in 10 minutes.\n",
    ];
    let odd = odd.iter().map(|piece| (piece.repeat(60_000 / piece.len()), 10));
    for (text, limit) in odd.chain([(article.repeat(400), 1)]) {
        let quickest = (0..5).map(|_| {
            let start = Instant::now();
            assert_eq!(find("Your news", &text), None);
            start.elapsed()
        });
        let quickest = quickest.min().unwrap();
        println!("{:?}… in {quickest:?}", text.get(..12));
        assert!(quickest < Duration::from_millis(limit * slower), "{quickest:?}");
    }
}
