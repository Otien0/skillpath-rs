-- Daily study sessions (decision D10): minutes studied on one UTC day, logged against the skill
-- that was next on the path. The app writes `day` as YYYY-MM-DD; sessions are only ever added.

CREATE TABLE study_sessions (
    id         INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    day        TEXT    NOT NULL CHECK (day GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    minutes    INTEGER NOT NULL CHECK (minutes BETWEEN 5 AND 240)
) STRICT;

CREATE INDEX study_sessions_profile_id_day ON study_sessions (profile_id, day);
CREATE INDEX study_sessions_skill_id ON study_sessions (skill_id);
