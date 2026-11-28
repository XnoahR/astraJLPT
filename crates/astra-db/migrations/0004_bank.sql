-- Question bank for the JLPT mode (imported once from LyraPhi; see docs/PRD/005-mode-jlpt.md).
-- HTML columns hold sanitized markup produced by astra-import, rendered as-is.

CREATE TABLE bank_passages (
    id           TEXT    PRIMARY KEY,
    level        TEXT    NOT NULL,           -- N1..N5
    section      TEXT    NOT NULL,           -- reading | listening
    number       INTEGER,
    title        TEXT,
    content_html TEXT    NOT NULL,
    images       TEXT    NOT NULL DEFAULT '[]', -- JSON array of paths under data/bank/
    issues       TEXT    NOT NULL DEFAULT '[]', -- JSON array of problems found while importing
    source       TEXT    NOT NULL
);

CREATE TABLE bank_questions (
    id           TEXT    PRIMARY KEY,
    level        TEXT    NOT NULL,
    section      TEXT    NOT NULL,           -- grammar | reading | listening
    kind         TEXT    NOT NULL,           -- vocab | blank | star | reading | listening | other
    prompt_html  TEXT    NOT NULL,
    context_html TEXT,
    answer       INTEGER NOT NULL,           -- option value (1-4)
    note         TEXT,                       -- answer note from the source, plain text
    passage_id   TEXT    REFERENCES bank_passages(id),
    group_key    TEXT,                       -- questions that must be asked together (shared audio)
    audio        TEXT,                       -- path under data/bank/
    images       TEXT    NOT NULL DEFAULT '[]',
    transcript   TEXT,                       -- PDF path under data/bank/, shown after the exam
    issues       TEXT    NOT NULL DEFAULT '[]',
    source       TEXT    NOT NULL
);
CREATE INDEX bank_questions_pick ON bank_questions (level, section);
CREATE INDEX bank_questions_passage ON bank_questions (passage_id);

CREATE TABLE bank_options (
    question_id TEXT    NOT NULL REFERENCES bank_questions(id) ON DELETE CASCADE,
    value       INTEGER NOT NULL,
    label_html  TEXT    NOT NULL,
    PRIMARY KEY (question_id, value)
);
