CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    discord_id    TEXT    NOT NULL UNIQUE, -- Discord snowflake, or "dev:<name>" for local dev login
    username      TEXT    NOT NULL,
    avatar_url    TEXT,
    created_at    INTEGER NOT NULL,
    last_login_at INTEGER NOT NULL
);

CREATE TABLE sessions (
    token_hash TEXT    PRIMARY KEY, -- sha256 of the cookie token; the token itself is never stored
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE attempts (
    id          INTEGER PRIMARY KEY,
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    unit        TEXT    NOT NULL,
    level       TEXT    NOT NULL,
    started_at  INTEGER NOT NULL,
    finished_at INTEGER,
    duration_s  INTEGER,
    score       INTEGER,
    total       INTEGER,
    ranked      INTEGER NOT NULL DEFAULT 0 -- 1 = the user's first finished attempt on this unit
);
CREATE INDEX attempts_rank ON attempts (unit, ranked, score DESC, duration_s);
CREATE INDEX attempts_user ON attempts (user_id, unit);

CREATE TABLE answers (
    attempt_id  INTEGER NOT NULL REFERENCES attempts(id) ON DELETE CASCADE,
    question_id TEXT    NOT NULL,
    part        TEXT    NOT NULL,
    choice      INTEGER,
    correct     INTEGER NOT NULL,
    PRIMARY KEY (attempt_id, question_id)
);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE llm_explanations (
    id            INTEGER PRIMARY KEY,
    user_id       INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    parent_id     INTEGER REFERENCES llm_explanations(id) ON DELETE CASCADE,
    unit          TEXT    NOT NULL,
    question_id   TEXT    NOT NULL,
    choice        INTEGER,
    provider      TEXT    NOT NULL,
    model         TEXT    NOT NULL,
    followup      TEXT,    -- NULL for the first explanation, the user's question otherwise
    response      TEXT    NOT NULL,
    input_tokens  INTEGER,
    output_tokens INTEGER,
    created_at    INTEGER NOT NULL
);
CREATE INDEX llm_cache ON llm_explanations (unit, question_id, choice, provider, model);
CREATE INDEX llm_user_day ON llm_explanations (user_id, created_at);
