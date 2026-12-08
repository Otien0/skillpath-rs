//! What changed between two versions of a path.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{LearningPath, Minutes, PathStep, Version};
use crate::domain::skill::{Skill, SkillId};

/// A step whose estimate changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reestimate {
    pub skill: Skill,
    pub from: Minutes,
    pub to: Minutes,
}

/// The changes from one path version to the next, each list in the new version's order
/// (`removed` in the old version's order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathDiff {
    pub from_version: Version,
    pub to_version: Version,
    pub added: Vec<Skill>,
    pub removed: Vec<Skill>,
    /// Steps in both versions that changed place relative to the others. The steps that
    /// stay form the largest set kept in the same relative order, so a single step moved
    /// to the front counts as one move, not as every other step shifting.
    pub moved: Vec<Skill>,
    pub re_estimated: Vec<Reestimate>,
}

impl PathDiff {
    /// The changes that turn `old` into `new`.
    pub fn between(old: &LearningPath, new: &LearningPath) -> Self {
        let old_at: HashMap<SkillId, usize> = old
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| (s.skill.id, i))
            .collect();
        let new_ids: HashSet<SkillId> = new.steps.iter().map(|s| s.skill.id).collect();

        let added = new
            .steps
            .iter()
            .filter(|s| !old_at.contains_key(&s.skill.id))
            .map(|s| s.skill.clone())
            .collect();
        let removed = old
            .steps
            .iter()
            .filter(|s| !new_ids.contains(&s.skill.id))
            .map(|s| s.skill.clone())
            .collect();

        // Steps in both versions, in the new order, each with its old position.
        let common: Vec<(&PathStep, usize)> = new
            .steps
            .iter()
            .filter_map(|s| old_at.get(&s.skill.id).map(|&at| (s, at)))
            .collect();
        let old_positions: Vec<usize> = common.iter().map(|&(_, at)| at).collect();
        let stayed = longest_increasing(&old_positions);
        let moved = common
            .iter()
            .enumerate()
            .filter(|(i, _)| !stayed.contains(i))
            .map(|(_, (step, _))| step.skill.clone())
            .collect();

        let re_estimated = common
            .iter()
            .filter_map(|&(step, at)| {
                let before = old.steps.get(at)?;
                (before.est_minutes != step.est_minutes).then(|| Reestimate {
                    skill: step.skill.clone(),
                    from: before.est_minutes,
                    to: step.est_minutes,
                })
            })
            .collect();

        Self {
            from_version: old.version,
            to_version: new.version,
            added,
            removed,
            moved,
            re_estimated,
        }
    }

    /// No step was added, removed, moved or re-estimated (only rationales changed).
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.moved.is_empty()
            && self.re_estimated.is_empty()
    }
}

/// Positions in `seq` of one longest strictly increasing subsequence (patience sorting,
/// O(n log n)). For distinct values this is the longest common subsequence of the two
/// orders, so it is the largest set of steps that kept their relative order.
fn longest_increasing(seq: &[usize]) -> HashSet<usize> {
    // `tails[k]`: the position of the smallest last value of an increasing run of length k + 1.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = Vec::with_capacity(seq.len());
    for (i, &value) in seq.iter().enumerate() {
        let k = tails.partition_point(|&t| seq.get(t).is_some_and(|&v| v < value));
        previous.push(k.checked_sub(1).and_then(|k| tails.get(k).copied()));
        match tails.get_mut(k) {
            Some(tail) => *tail = i,
            None => tails.push(i),
        }
    }
    let mut kept = HashSet::new();
    let mut at = tails.last().copied();
    while let Some(i) = at {
        kept.insert(i);
        at = previous.get(i).copied().flatten();
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::path::{
        Advisor,
        tests::{planned, skill},
    };

    fn path(steps: &[(i64, &str, u32)]) -> LearningPath {
        let plan = steps
            .iter()
            .map(|&(id, name, minutes)| planned(id, name, minutes))
            .collect();
        LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap()
    }

    fn names(skills: &[Skill]) -> Vec<&str> {
        skills.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn lists_added_removed_and_re_estimated_steps() {
        let old = path(&[(1, "SQL", 600), (2, "PostgreSQL", 600), (3, "Rust", 1200)]);
        let new = path(&[
            (2, "PostgreSQL", 300),
            (3, "Rust", 1200),
            (4, "Docker", 1200),
        ]);
        let diff = PathDiff::between(&old, &new);
        assert_eq!(names(&diff.added), ["Docker"]);
        assert_eq!(names(&diff.removed), ["SQL"]);
        assert!(
            diff.moved.is_empty(),
            "removing a step shifts the rest but moves none"
        );
        let expected = Reestimate {
            skill: skill(2, "PostgreSQL"),
            from: Minutes::try_from(600).unwrap(),
            to: Minutes::try_from(300).unwrap(),
        };
        assert_eq!(diff.re_estimated, [expected]);
        assert!(!diff.is_empty());
    }

    #[test]
    fn one_step_moved_to_the_front_is_one_move() {
        let old = path(&[(1, "A", 60), (2, "B", 60), (3, "C", 60), (4, "D", 60)]);
        let new = path(&[(4, "D", 60), (1, "A", 60), (2, "B", 60), (3, "C", 60)]);
        assert_eq!(names(&PathDiff::between(&old, &new).moved), ["D"]);
    }

    #[test]
    fn identical_orders_have_an_empty_diff() {
        let old = path(&[(1, "A", 60), (2, "B", 60)]);
        assert!(PathDiff::between(&old, &old).is_empty());
    }

    #[test]
    fn longest_increasing_finds_the_largest_kept_set() {
        assert_eq!(longest_increasing(&[]), HashSet::new());
        let kept = longest_increasing(&[3, 0, 1, 2]);
        assert_eq!(kept, HashSet::from([1, 2, 3]));
    }
}
