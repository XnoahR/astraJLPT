-- JLPT mode exam sessions (docs/PRD/005-mode-jlpt.md).
CREATE TABLE exam_sessions (
    id           INTEGER PRIMARY KEY,
    user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    level        TEXT    NOT NULL,           -- N1..N5
    template     TEXT    NOT NULL,           -- jlpt | quick
    question_ids TEXT    NOT NULL,           -- JSON array, in display order
    answers      TEXT    NOT NULL DEFAULT '{}', -- JSON { question_id: choice }
    started_at   INTEGER NOT NULL,           -- unix ms
    duration_s   INTEGER,                    -- chosen by the user; NULL = no time limit
    status       TEXT    NOT NULL DEFAULT 'active', -- active | completed | abandoned
    finished_at  INTEGER,
    correct      INTEGER,
    total        INTEGER,
    sections     TEXT                        -- JSON [{ section, correct, total }]
);
CREATE INDEX exam_sessions_user ON exam_sessions (user_id, status, started_at);
