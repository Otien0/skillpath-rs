-- Learning paths: append-only versions per profile, their ordered steps, and progress events.
-- A new plan is a new version (never an edit of an old one); only step statuses change in place.

CREATE TABLE paths (
    id              INTEGER PRIMARY KEY,
    profile_id      INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    version         INTEGER NOT NULL CHECK (version >= 1),
    advisor         TEXT    NOT NULL CHECK (advisor IN ('llm', 'rules')),
    fallback_reason TEXT CHECK (fallback_reason IS NULL OR advisor = 'rules'),
    created_at      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (profile_id, version)
) STRICT;

-- path_id is covered by the primary key, profile_id by UNIQUE (profile_id, version).
CREATE TABLE path_steps (
    path_id     INTEGER NOT NULL REFERENCES paths (id) ON DELETE CASCADE,
    position    INTEGER NOT NULL CHECK (position >= 0),
    skill_id    INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    est_minutes INTEGER NOT NULL CHECK (est_minutes BETWEEN 30 AND 6000),
    status      TEXT    NOT NULL CHECK (status IN ('todo', 'done', 'skipped')),
    rationale   TEXT    NOT NULL,
    PRIMARY KEY (path_id, position),
    UNIQUE (path_id, skill_id)
) STRICT;

CREATE INDEX path_steps_skill_id ON path_steps (skill_id);

CREATE TABLE progress_events (
    id         INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    path_id    INTEGER NOT NULL REFERENCES paths (id) ON DELETE CASCADE,
    skill_id   INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
    kind       TEXT    NOT NULL CHECK (kind IN ('done', 'undone', 'skipped', 'path_changed')),
    at         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((kind = 'path_changed') = (skill_id IS NULL))
) STRICT;

CREATE INDEX progress_events_profile_id ON progress_events (profile_id);
CREATE INDEX progress_events_path_id ON progress_events (path_id);
CREATE INDEX progress_events_skill_id ON progress_events (skill_id);
