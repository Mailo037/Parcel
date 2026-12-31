# How a mail leaves

Two features share the work. `compose` knows what is in a mail: drafts, files, answers, and the finished message. `schedule` knows when it leaves. `schedule` asks `compose`, never the other way round.

Every mail goes through the outbox (`features/schedule`), also one that is sent right away. That one waits 22 seconds first, and "Undo" is offered for 20 of them, so that "Undo" really undoes it. When Parcel closes, it leaves at once, and Parcel waits up to 15 seconds for that (`Feature::farewell`).

## Exactly once

A mail that leaves twice is embarrassing, a mail that never leaves is worse. So the outbox writes down every step before it takes it:

| Step      | Meaning                                             | After a crash                                     |
| --------- | --------------------------------------------------- | ------------------------------------------------- |
| `waiting` | It waits for its time, or for the next try          | Goes on                                           |
| `sending` | Parcel talks to the server                          | Starts again, because nothing is final yet        |
| `leaving` | The last line of the mail may be on the wire        | Fails with `send_unclear`, the person has to look |
| `sent`    | The provider has it, the own copy is not stored yet | Stores the copy, never sends again                |
| `paused`  | Somebody is changing it                             | Stays, until the person decides                   |
| `failed`  | Trying again does not help                          | Stays, until the person decides                   |

`smtp::hand_over` does everything except the last line and returns a `Parting`. Only `Parting::finish` is final, and `leaving` is in the database before that call.

A draft and its place in the outbox change together: `Compose::plan(id, put)` writes both in one transaction, so a mail is never in neither of them. `Db::run_synced` waits until that transaction, `leaving`, `sent` and the way out of the outbox ("Undo", changing or deleting a planned mail) are really on the disk. Everything else may be lost in a power cut without harm, these four may not.

- When one recipient is refused, the mail leaves for nobody, and the person sees which one it was.
- Without a connection it tries again after 1, 2, 5, 15 and 30 minutes, then every hour for about two days. When its mailbox was offline and is back, it does not wait for that. A mailbox that could be read all the time does not count: some networks only block sending.
- When the disk is full, a mail that is on its way notes its result as soon as there is room again.
- A mail keeps its Message-ID through all tries and gets a new one with every change, because a provider may drop another mail with the same ID as a repetition. The draft in the drafts folder has another one, so that no provider takes both for the same mail.
- Outlook gives a mail a new Message-ID and names it in its last answer. The own copy and the reminder use that one, because replies refer to it.
- When the clock of the device is set back, a mail in its undo time or between two tries leaves at once instead of waiting for the old time.
- While a mail is on its way, `wake_at` asks for a look 10 minutes later. A phone that ends the app in the middle of a big mail goes on then.
- Bcc is in the draft and in the own copy, but not in the message that leaves over SMTP.

## Microsoft

Outlook.com can switch off SMTP for a mailbox. If the sign-in allows it, `net/graph.rs` hands the mail to Microsoft Graph then. Microsoft only confirms that it took the mail, not that it was delivered, and the interface says so once. It stores the own copy by itself.

One request to Graph may have about 4 MB. A mail with larger files fails with `too_large` there. Larger ones need an upload session and the permission `Mail.ReadWrite`, which Parcel does not ask for.

## Files

The interface sends files in pieces, because one large call would hold up everything else. They lie in the database until the mail has left or its draft was put into the drafts folder, and may have 25 MB together. `compose.rename` gives one another name, and `compose.read` gives back what one holds, so that a file of a draft from earlier can be looked at before it leaves.
