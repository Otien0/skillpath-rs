-- An advisor's hint that a step can be skipped or skimmed (for example, a skill that transfers
-- from one the developer already knows), with the reason. NULL means no hint. Skipping stays
-- the developer's call: the hint never sets the step's status.

ALTER TABLE path_steps
    ADD COLUMN skip_reason TEXT CHECK (skip_reason IS NULL OR length(skip_reason) > 0);
