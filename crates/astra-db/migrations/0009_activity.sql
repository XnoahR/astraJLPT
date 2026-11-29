-- Activity log (PRD 011): what users did, shown in the superadmin console.
-- Repeats of the same kind+ref within 30 minutes are merged into one row
-- (`times` grows, `at` moves on), so a long study session stays one line.
CREATE TABLE activity (
    id         INTEGER PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind       TEXT    NOT NULL, -- study | quiz | paper | exam_start | exam_finish | exam_review
    ref        TEXT    NOT NULL, -- deck/level/lesson, paper unit, or exam id
    label      TEXT,             -- readable name at the time (lesson, paper title, exam title)
    detail     TEXT,             -- small JSON (paper counts, exam score)
    times      INTEGER NOT NULL DEFAULT 1,
    right      INTEGER NOT NULL DEFAULT 0, -- answers right / wrong in this row (quiz)
    wrong      INTEGER NOT NULL DEFAULT 0,
    started_at INTEGER NOT NULL, -- unix seconds
    at         INTEGER NOT NULL
);
CREATE INDEX activity_user ON activity (user_id, at DESC);

-- Questions answered per user and day (Asia/Jakarta), for the weekly
-- leaderboard (PRD 012). Counted from this migration on.
CREATE TABLE answer_counts (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    day     TEXT    NOT NULL, -- YYYY-MM-DD, UTC+7
    source  TEXT    NOT NULL, -- paper | exam | latihan
    n       INTEGER NOT NULL,
    PRIMARY KEY (user_id, day, source)
);

-- A user may keep themselves off the leaderboard.
ALTER TABLE users ADD COLUMN leaderboard_hidden INTEGER NOT NULL DEFAULT 0;
