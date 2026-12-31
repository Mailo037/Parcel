//! The tables of the mail feature.
//!
//! A row of `mails` holds two things side by side: how the person wants the mail (`role`, `unread`,
//! `starred`, `answered`) and what the server has as far as Parcel knows (`folder`, `uid`, `server`).
//! Where they differ, the mail is in `mail_queue` and the server is told. That is all there is to undo,
//! to working offline and to a sync that runs in between: nothing ever has to be taken back.
//!
//! Where a mail is at the server:
//!
//! | `folder` | `uid` | `lost` |                                                                       |
//! | -------- | ----- | ------ | --------------------------------------------------------------------- |
//! | set      | set   |        | there                                                                 |
//! | set      |       |        | in this folder, the number is not known yet                           |
//! |          |       |        | only here: a draft or sent mail that still has to be uploaded         |
//! |          |       | set    | gone since then. It may turn up in another folder, if not it is deleted |
//!
//! `role` is NULL when the mail shows nowhere: it is being erased, or it is lost.

pub const STEPS: &[&str] = &[
    "
CREATE TABLE mail_boxes (account TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;

CREATE TABLE mail_folders (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account TEXT NOT NULL,
  role TEXT NOT NULL,
  -- As the server spells it.
  name TEXT NOT NULL,
  -- 1 for the folder of Gmail that holds every mail.
  everything INTEGER NOT NULL,
  -- UIDVALIDITY. NULL until the folder was read once.
  validity INTEGER,
  -- Every mail with a smaller number is in `mails` or in `mail_rest`.
  next_uid INTEGER NOT NULL DEFAULT 1,
  -- All changes up to HIGHESTMODSEQ are here.
  modseq INTEGER,
  -- When the flags of every mail were compared last. Only for servers that do not keep track.
  checked INTEGER NOT NULL DEFAULT 0,
  UNIQUE (account, role)
) STRICT;

CREATE TABLE mails (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account TEXT NOT NULL,
  role TEXT,
  unread INTEGER NOT NULL,
  starred INTEGER NOT NULL,
  answered INTEGER NOT NULL,

  folder INTEGER REFERENCES mail_folders (id),
  uid INTEGER,
  lost INTEGER,
  -- The flags at the server, as `Flags::bits`.
  server INTEGER NOT NULL,

  -- The Message-ID. A mail without one gets a fingerprint that starts with a space.
  key TEXT NOT NULL,
  -- X-GM-MSGID, the same in every folder of Gmail.
  gmail INTEGER,
  -- What this mail answers, oldest first, with spaces between.
  refs TEXT NOT NULL,
  date INTEGER NOT NULL,
  outgoing INTEGER NOT NULL,
  from_name TEXT NOT NULL,
  from_address TEXT NOT NULL,
  -- JSON, because only the interface reads it.
  recipients TEXT NOT NULL,
  subject TEXT NOT NULL,
  snippet TEXT NOT NULL,
  has_files INTEGER NOT NULL,
  -- 0 until the beginning of the text was read. Before that there is no snippet.
  peeked INTEGER NOT NULL,
  size INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX mails_place ON mails (folder, uid);
CREATE INDEX mails_role ON mails (role, date, id);
CREATE INDEX mails_box ON mails (account, role, date, id);
CREATE INDEX mails_unread ON mails (role, date, id) WHERE unread = 1;
CREATE INDEX mails_box_unread ON mails (account, role, date, id) WHERE unread = 1;
CREATE INDEX mails_starred ON mails (date, id) WHERE starred = 1;
CREATE INDEX mails_box_starred ON mails (account, date, id) WHERE starred = 1;
CREATE INDEX mails_key ON mails (key, account);
CREATE INDEX mails_gmail ON mails (gmail, account) WHERE gmail IS NOT NULL;
CREATE INDEX mails_lost ON mails (account) WHERE lost IS NOT NULL;

-- Mail at the server that has no row of its own in `mails`, see `rest` for the states.
CREATE TABLE mail_rest (
  folder INTEGER NOT NULL REFERENCES mail_folders (id) ON DELETE CASCADE,
  uid INTEGER NOT NULL,
  state INTEGER NOT NULL,
  gmail INTEGER,
  PRIMARY KEY (folder, uid)
) STRICT, WITHOUT ROWID;
CREATE INDEX mail_rest_state ON mail_rest (folder, state, uid);
CREATE INDEX mail_rest_gmail ON mail_rest (gmail, folder) WHERE gmail IS NOT NULL;

-- Mails whose server does not have the state of `mails` yet, in the order of the changes.
CREATE TABLE mail_queue (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  mail INTEGER NOT NULL UNIQUE REFERENCES mails (id) ON DELETE CASCADE,
  account TEXT NOT NULL,
  -- Not before this time.
  due INTEGER NOT NULL DEFAULT 0,
  -- How often the server refused.
  tries INTEGER NOT NULL DEFAULT 0,
  -- 1 while a command is on its way. It stays 1 when the connection is lost, then nobody knows whether it worked.
  sent INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX mail_queue_order ON mail_queue (account, seq);

-- Whole mails for reading without a connection.
CREATE TABLE mail_texts (
  mail INTEGER PRIMARY KEY REFERENCES mails (id) ON DELETE CASCADE,
  raw BLOB NOT NULL,
  size INTEGER NOT NULL,
  -- 1 when large files were left out, see `load`.
  cut INTEGER NOT NULL,
  used INTEGER NOT NULL
) STRICT;

-- Which mails answer a Message-ID. Hashes, because the ids are long and there are many.
CREATE TABLE mail_refs (
  ref INTEGER NOT NULL,
  mail INTEGER NOT NULL REFERENCES mails (id) ON DELETE CASCADE,
  PRIMARY KEY (ref, mail)
) STRICT, WITHOUT ROWID;
CREATE INDEX mail_refs_mail ON mail_refs (mail);

CREATE TABLE mail_people (
  id INTEGER PRIMARY KEY,
  account TEXT NOT NULL,
  address TEXT NOT NULL COLLATE NOCASE,
  name TEXT NOT NULL,
  uses INTEGER NOT NULL,
  -- Date of the newest mail with this person.
  last INTEGER NOT NULL,
  UNIQUE (account, address)
) STRICT;
CREATE TABLE mail_words (
  word TEXT NOT NULL,
  person INTEGER NOT NULL REFERENCES mail_people (id) ON DELETE CASCADE,
  PRIMARY KEY (word, person)
) STRICT, WITHOUT ROWID;
CREATE INDEX mail_words_person ON mail_words (person);
",
    "
-- What the server refuses is tried again later. `since` is the time of the first refusal, `due` the time of the
-- next try. Both are 0 when there is no trouble. The `tries` of the queue are only the refusals that were meant.
ALTER TABLE mail_queue ADD COLUMN since INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mail_rest ADD COLUMN since INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mail_rest ADD COLUMN due INTEGER NOT NULL DEFAULT 0;
-- When the newest mail came in, by the clock of the server. Much older mail that turns up later is no news.
ALTER TABLE mail_folders ADD COLUMN newest INTEGER NOT NULL DEFAULT 0;
-- Until now a header that the server refused once counted as deleted. Loading them again tells which ones really are.
UPDATE mail_rest SET state = 0 WHERE state = 2;
-- What had to wait comes after what did not.
DROP INDEX mail_queue_order;
CREATE INDEX mail_queue_order ON mail_queue (account, due, seq);
",
    // What has to be typed in somewhere else, see `content::code`. NULL when there is none, and for own mail.
    "ALTER TABLE mails ADD COLUMN code TEXT;",
    // What `search` looks through, see there. `mail_find` follows `mails` by itself, `mail_find_text` is written
    // when the text of a mail was read. Pieces of three letters find words in every script, in their middle too.
    "
CREATE VIRTUAL TABLE mail_find USING fts5 (head, content = '', contentless_delete = 1, tokenize = 'trigram remove_diacritics 1');
CREATE VIRTUAL TABLE mail_find_text USING fts5 (body, content = '', contentless_delete = 1, tokenize = 'trigram remove_diacritics 1');
CREATE TRIGGER mail_find_new AFTER INSERT ON mails BEGIN
  INSERT INTO mail_find (rowid, head) VALUES (new.id, concat_ws(' ', new.from_name, new.from_address, new.subject, new.snippet,
    CASE WHEN json_valid(new.recipients) THEN (SELECT group_concat(concat_ws(' ', value ->> 'name', value ->> 'address'), ' ')
                                               FROM json_each(new.recipients)) END));
END;
CREATE TRIGGER mail_find_change AFTER UPDATE OF from_name, from_address, recipients, subject, snippet ON mails BEGIN
  INSERT OR REPLACE INTO mail_find (rowid, head) VALUES (new.id, concat_ws(' ', new.from_name, new.from_address, new.subject,
    new.snippet, CASE WHEN json_valid(new.recipients) THEN (SELECT group_concat(concat_ws(' ', value ->> 'name', value ->> 'address'), ' ')
                                                           FROM json_each(new.recipients)) END));
END;
CREATE TRIGGER mail_find_gone AFTER DELETE ON mails BEGIN
  DELETE FROM mail_find WHERE rowid = old.id;
  DELETE FROM mail_find_text WHERE rowid = old.id;
END;
INSERT INTO mail_find (rowid, head)
SELECT m.id, concat_ws(' ', m.from_name, m.from_address, m.subject, m.snippet,
  CASE WHEN json_valid(m.recipients) THEN (SELECT group_concat(concat_ws(' ', value ->> 'name', value ->> 'address'), ' ')
                                           FROM json_each(m.recipients)) END)
FROM mails m;
",
    // Snoozing, see `snooze`. And what is on its way to the server, see `queue::next`.
    "
-- When the mail comes back to the inbox. Until then it is missing in the list of its folder, and `role` still is the
-- folder that it is in, so that the server has nothing to do.
ALTER TABLE mails ADD COLUMN snoozed INTEGER;
-- That folder. `role` alone cannot tell where a lost mail was.
ALTER TABLE mails ADD COLUMN waits_in TEXT;
-- When it came back. The inbox sorts by this time instead of `date`.
ALTER TABLE mails ADD COLUMN back INTEGER;
CREATE INDEX mails_snoozed ON mails (snoozed, id) WHERE snoozed IS NOT NULL;
CREATE INDEX mails_back ON mails (role, back, id) WHERE back IS NOT NULL;
-- Whoever moves it, here or on another device, is done with waiting. A lost mail has no role and waits on when it turns
-- up in the same folder again.
CREATE TRIGGER mails_awake AFTER UPDATE OF role ON mails WHEN new.snoozed IS NOT NULL AND new.role <> new.waits_in
BEGIN
  UPDATE mails SET snoozed = NULL WHERE id = new.id;
END;
-- While `sent` is 1: the folder that a command moves the mail to, or '' for several, and the marks that it changes.
ALTER TABLE mail_queue ADD COLUMN aim TEXT;
ALTER TABLE mail_queue ADD COLUMN marks INTEGER NOT NULL DEFAULT 0;
",
];
