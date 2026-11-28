-- Study cards from the Philia Space Anki decks (Kotoba, Bunpou), imported by
-- `astra-import philia`. One row per Anki note; re-imports replace a deck.
CREATE TABLE deck_notes (
    id              TEXT    PRIMARY KEY,  -- Anki note guid (stable across exports)
    deck            TEXT    NOT NULL,     -- 'kotoba' | 'bunpou'
    level           TEXT    NOT NULL,     -- 'N5' … 'N1'
    lesson_key      TEXT    NOT NULL,     -- unique within deck + level, used in URLs
    lesson_label    TEXT    NOT NULL,     -- '第1課', '外食', '第一週', …
    lesson_sub      TEXT,                 -- Indonesian subtitle ('Makan di luar')
    lesson_order    INTEGER NOT NULL,
    position        INTEGER NOT NULL,     -- order inside the lesson (Anki new-card order)
    head            TEXT    NOT NULL,     -- word or pattern, plain text
    card            TEXT    NOT NULL,     -- astra_core::deck::Card as JSON
    source          TEXT    NOT NULL      -- the .apkg file it came from
);
CREATE INDEX deck_notes_lessons ON deck_notes (deck, level, lesson_order, position);

-- What each user knows: counts of quiz answers per card.
CREATE TABLE deck_progress (
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    note_id     TEXT    NOT NULL,
    correct     INTEGER NOT NULL DEFAULT 0,
    wrong       INTEGER NOT NULL DEFAULT 0,
    last_ok     INTEGER NOT NULL,         -- 1 when the last answer was right
    updated_at  INTEGER NOT NULL,         -- unix milliseconds
    PRIMARY KEY (user_id, note_id)
);
