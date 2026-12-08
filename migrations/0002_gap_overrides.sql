-- The user's own changes to a profile's gap: 'add' puts a skill in, 'remove' takes one out.
-- One row per profile and skill, so a later change replaces the earlier one (upsert).

CREATE TABLE gap_overrides (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    action     TEXT    NOT NULL CHECK (action IN ('add', 'remove')),
    PRIMARY KEY (profile_id, skill_id)
) STRICT;

CREATE INDEX gap_overrides_skill_id ON gap_overrides (skill_id);
