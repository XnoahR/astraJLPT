-- Reader progress synced from the browser (localStorage paper2:/timer2: records).
CREATE TABLE progress (
    user_id       INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    unit          TEXT    NOT NULL,
    paper_json    TEXT,             -- the reader's paper record, as JSON
    timer_json    TEXT,             -- the reader's timer record, as JSON
    updated_at    INTEGER NOT NULL, -- unix milliseconds, set by the server
    -- Summary computed from paper_json with the reader's answer keys.
    total         INTEGER NOT NULL DEFAULT 0,
    answered      INTEGER NOT NULL DEFAULT 0,
    correct       INTEGER NOT NULL DEFAULT 0,
    first_total   INTEGER NOT NULL DEFAULT 0,
    first_correct INTEGER NOT NULL DEFAULT 0,
    elapsed_ms    INTEGER,
    PRIMARY KEY (user_id, unit)
);

-- Versions that lost a conflict between devices are kept here, never deleted silently.
CREATE TABLE progress_history (
    id          INTEGER PRIMARY KEY,
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    unit        TEXT    NOT NULL,
    paper_json  TEXT,
    timer_json  TEXT,
    updated_at  INTEGER,          -- when that version was last saved (NULL = never synced before)
    archived_at INTEGER NOT NULL, -- unix milliseconds
    reason      TEXT    NOT NULL  -- 'conflict' (lost to a newer version) or 'import' (local data at first login)
);
CREATE INDEX progress_history_user ON progress_history (user_id, unit, archived_at);
