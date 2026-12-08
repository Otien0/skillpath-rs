-- Skills (graph and custom), profiles, the skills a profile has, and the goal's target skills.
-- Foreign keys are enforced by sqlx; each foreign-key column has an index (SQLite adds none).
-- Graph skills keep their ids from skills.json; custom skills get ids from 1000000 up, so the two
-- never collide. ON UPDATE CASCADE lets a custom skill be promoted to a graph id later.

CREATE TABLE skills (
    id        INTEGER PRIMARY KEY,
    name      TEXT    NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
    source    TEXT    NOT NULL CHECK (source IN ('graph', 'custom'))
) STRICT;

CREATE INDEX skills_parent_id ON skills (parent_id);

CREATE TABLE profiles (
    id               INTEGER PRIMARY KEY,
    name             TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    years_experience INTEGER NOT NULL CHECK (years_experience BETWEEN 0 AND 60),
    goal_kind        TEXT    NOT NULL CHECK (goal_kind IN ('role', 'project', 'stack')),
    goal_title       TEXT    NOT NULL CHECK (length(trim(goal_title)) > 0),
    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE profile_skills (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    level      INTEGER NOT NULL CHECK (level BETWEEN 1 AND 5),
    years      INTEGER NOT NULL CHECK (years BETWEEN 0 AND 60),
    PRIMARY KEY (profile_id, skill_id)
) STRICT;

CREATE INDEX profile_skills_skill_id ON profile_skills (skill_id);

CREATE TABLE goal_targets (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    position   INTEGER NOT NULL CHECK (position >= 0),
    PRIMARY KEY (profile_id, skill_id),
    UNIQUE (profile_id, position)
) STRICT;

CREATE INDEX goal_targets_skill_id ON goal_targets (skill_id);
