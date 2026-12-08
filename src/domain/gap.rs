//! Gap analysis: the skills a profile still needs for its goal (decision D7).
//!
//! Starting from the goal's targets, each target pulls in its graph ancestors (a parent
//! groups its children, so it is the foundation to learn first). Skills the user knows at
//! [`Level::COMPETENT`] or above drop out; then the user's own adds and removes apply.
//! Pure and deterministic: the same inputs always give the same gap, in the same order.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    str::FromStr,
};

use serde::{Deserialize, Serialize};

use super::{
    profile::{Level, Profile, SkillName, UserSkill},
    skill::{Skill, SkillGraph, SkillId, UnknownVariant, name_key},
};

/// What the user did to one skill of the gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GapAction {
    /// Put a skill into the gap that the goal alone wouldn't need.
    Add,
    /// Take a skill out of the gap although the goal needs it.
    Remove,
}

impl GapAction {
    /// The lowercase name used in the database and in JSON.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }
}

impl fmt::Display for GapAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GapAction {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "add" => Ok(Self::Add),
            "remove" => Ok(Self::Remove),
            other => Err(UnknownVariant {
                kind: "gap action",
                value: other.to_owned(),
                expected: "add or remove",
            }),
        }
    }
}

/// A request to add a skill to a gap, by name: a graph name, an alias or a new custom skill.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewGapSkill {
    pub name: SkillName,
}

/// A user's add or remove for one skill of one profile's gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapOverride {
    pub skill: Skill,
    pub action: GapAction,
}

/// Why a skill is in the gap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GapReason {
    /// One of the goal's target skills.
    Target,
    /// A graph ancestor of these targets (in goal order): the grouping skill to learn first.
    Foundation { of: Vec<SkillId> },
    /// Added by the user.
    Added,
}

/// One skill to learn or strengthen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GapItem {
    pub skill: Skill,
    pub reason: GapReason,
    /// The user's current level, if they have the skill at all (below [`Level::COMPETENT`],
    /// unless they added it themselves). `None` means it is new to them.
    pub current: Option<Level>,
}

/// The result of [`analyze`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gap {
    /// Skills to learn: for each target in goal order, its missing foundations (root first)
    /// and then the target itself; after those, the user's adds by name. Every foundation
    /// comes before the skills it groups.
    pub missing: Vec<GapItem>,
    /// Targets and foundations the user already knows, so the gap leaves them out.
    pub known: Vec<UserSkill>,
    /// Skills the goal needs that the user took out of the gap, by name.
    pub removed: Vec<Skill>,
}

impl Gap {
    /// The skill level from which a skill counts as known: [`Level::COMPETENT`].
    pub const KNOWN_LEVEL: Level = Level::COMPETENT;

    /// Whether `skill` is in the gap only because the user added it. Removing such a skill
    /// should drop the add rather than record a remove.
    pub fn is_added(&self, skill: SkillId) -> bool {
        self.missing
            .iter()
            .any(|item| item.skill.id == skill && item.reason == GapReason::Added)
    }
}

/// Computes the gap between `profile` and its goal. `graph` supplies the ancestors (custom
/// skills have none); `overrides` are the user's adds and removes for this profile.
///
/// Overrides never make the gap inconsistent: an add for a skill the goal already needs
/// changes nothing; an add for a known skill moves it from `known` to `missing` (the user
/// asked to work on it); a remove for a skill outside the gap is ignored; and a removed
/// target brings no foundations, since nothing in the gap needs them.
pub fn analyze(graph: &SkillGraph, profile: &Profile, overrides: &[GapOverride]) -> Gap {
    let held: HashMap<SkillId, &UserSkill> =
        profile.skills.iter().map(|s| (s.skill.id, s)).collect();
    let is_known = |id: SkillId| held.get(&id).filter(|s| s.level >= Gap::KNOWN_LEVEL);
    let action_of: HashMap<SkillId, GapAction> =
        overrides.iter().map(|o| (o.skill.id, o.action)).collect();
    let is_removed = |id: SkillId| action_of.get(&id) == Some(&GapAction::Remove);

    let mut needed = Needed::default();
    let mut known = Known::default();
    for target in &profile.goal.targets {
        if let Some(user_skill) = is_known(target.id) {
            known.insert(user_skill);
            continue;
        }
        let ancestors = if is_removed(target.id) {
            Vec::new()
        } else {
            graph.ancestors(target.id)
        };
        for ancestor in ancestors {
            match is_known(ancestor.id) {
                Some(user_skill) => known.insert(user_skill),
                None => needed.foundation(ancestor, target.id),
            }
        }
        needed.target(target);
    }

    let current = |id: SkillId| held.get(&id).map(|s| s.level);

    let (removed, kept): (Vec<_>, Vec<_>) = needed
        .items
        .into_iter()
        .partition(|(skill, _)| is_removed(skill.id));

    let mut added: Vec<&Skill> = overrides
        .iter()
        .filter(|o| o.action == GapAction::Add && !needed.index.contains_key(&o.skill.id))
        .map(|o| &o.skill)
        .collect();
    added.sort_by_cached_key(|skill| name_key(&skill.name));
    let mut known = known.skills;
    known.retain(|user_skill| !added.iter().any(|skill| skill.id == user_skill.skill.id));

    let missing = kept
        .into_iter()
        .map(|(skill, reason)| GapItem {
            current: current(skill.id),
            skill,
            reason,
        })
        .chain(added.into_iter().map(|skill| GapItem {
            skill: skill.clone(),
            reason: GapReason::Added,
            current: current(skill.id),
        }))
        .collect();

    let mut removed: Vec<Skill> = removed.into_iter().map(|(skill, _)| skill).collect();
    removed.sort_by_cached_key(|skill| name_key(&skill.name));

    Gap {
        missing,
        known,
        removed,
    }
}

/// The skills the goal needs, in first-seen order, with one entry per skill.
#[derive(Default)]
struct Needed {
    items: Vec<(Skill, GapReason)>,
    index: HashMap<SkillId, usize>,
}

impl Needed {
    fn foundation(&mut self, skill: &Skill, of: SkillId) {
        match self.index.get(&skill.id) {
            Some(&at) => {
                if let Some((_, GapReason::Foundation { of: targets })) = self.items.get_mut(at) {
                    targets.push(of);
                }
            }
            None => self.push(skill, GapReason::Foundation { of: vec![of] }),
        }
    }

    /// Being a target outranks being a foundation: the user asked for it by name.
    fn target(&mut self, skill: &Skill) {
        match self.index.get(&skill.id) {
            Some(&at) => {
                if let Some((_, reason)) = self.items.get_mut(at) {
                    *reason = GapReason::Target;
                }
            }
            None => self.push(skill, GapReason::Target),
        }
    }

    fn push(&mut self, skill: &Skill, reason: GapReason) {
        self.index.insert(skill.id, self.items.len());
        self.items.push((skill.clone(), reason));
    }
}

/// Known skills the goal touches, each once, in first-seen order.
#[derive(Default)]
struct Known {
    skills: Vec<UserSkill>,
    seen: HashSet<SkillId>,
}

impl Known {
    fn insert(&mut self, user_skill: &UserSkill) {
        if self.seen.insert(user_skill.skill.id) {
            self.skills.push(user_skill.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        profile::{Goal, GoalKind, ProfileId, Years},
        skill::SkillSource,
    };

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../skills.json")).unwrap()
    }

    fn skill(graph: &SkillGraph, name: &str) -> Skill {
        graph.find_by_name(name).unwrap().clone()
    }

    fn custom(id_offset: i64, name: &str) -> Skill {
        Skill {
            id: SkillId::new(SkillId::CUSTOM_START + id_offset),
            name: name.to_owned(),
            parent: None,
            source: SkillSource::Custom,
        }
    }

    fn profile(targets: Vec<Skill>, skills: Vec<(Skill, u8)>) -> Profile {
        Profile {
            id: ProfileId::new(1),
            name: "Ada".to_owned(),
            years_experience: Years::default(),
            goal: Goal {
                kind: GoalKind::Stack,
                title: "Goal".to_owned(),
                targets,
            },
            skills: skills
                .into_iter()
                .map(|(skill, level)| UserSkill {
                    skill,
                    level: Level::try_from(level).unwrap(),
                    years: Years::default(),
                })
                .collect(),
        }
    }

    fn names(items: &[GapItem]) -> Vec<&str> {
        items.iter().map(|i| i.skill.name.as_str()).collect()
    }

    fn set(skill: Skill, action: GapAction) -> GapOverride {
        GapOverride { skill, action }
    }

    #[test]
    fn a_target_brings_its_ancestors_root_first() {
        let g = graph();
        let gap = analyze(&g, &profile(vec![skill(&g, "Next.js")], vec![]), &[]);
        assert_eq!(names(&gap.missing), ["JavaScript", "Node.js", "Next.js"]);
        let next = skill(&g, "Next.js").id;
        assert_eq!(
            gap.missing[0].reason,
            GapReason::Foundation { of: vec![next] }
        );
        assert_eq!(gap.missing[2].reason, GapReason::Target);
        assert!(gap.missing.iter().all(|i| i.current.is_none()));
    }

    #[test]
    fn a_shared_foundation_appears_once_for_every_target() {
        let g = graph();
        let targets = vec![skill(&g, "React.js"), skill(&g, "TypeScript")];
        let gap = analyze(&g, &profile(targets, vec![]), &[]);
        assert_eq!(
            names(&gap.missing),
            ["JavaScript", "React.js", "TypeScript"]
        );
        let of = vec![skill(&g, "React.js").id, skill(&g, "TypeScript").id];
        assert_eq!(gap.missing[0].reason, GapReason::Foundation { of });
    }

    #[test]
    fn a_target_that_is_also_a_foundation_counts_as_a_target() {
        let g = graph();
        let targets = vec![skill(&g, "React.js"), skill(&g, "JavaScript")];
        let gap = analyze(&g, &profile(targets, vec![]), &[]);
        assert_eq!(names(&gap.missing), ["JavaScript", "React.js"]);
        assert_eq!(gap.missing[0].reason, GapReason::Target);
    }

    #[test]
    fn competent_skills_are_known_and_weaker_ones_stay_with_their_level() {
        let g = graph();
        let targets = vec![skill(&g, "React.js"), skill(&g, "PostgreSQL")];
        let held = vec![(skill(&g, "JavaScript"), 3), (skill(&g, "SQL"), 2)];
        let gap = analyze(&g, &profile(targets, held), &[]);
        assert_eq!(names(&gap.missing), ["React.js", "SQL", "PostgreSQL"]);
        assert_eq!(gap.missing[1].current, Level::try_from(2).ok());
        let known: Vec<&str> = gap.known.iter().map(|s| s.skill.name.as_str()).collect();
        assert_eq!(known, ["JavaScript"]);
    }

    #[test]
    fn a_known_target_needs_no_foundations() {
        let g = graph();
        let held = vec![(skill(&g, "Next.js"), 4)];
        let gap = analyze(&g, &profile(vec![skill(&g, "Next.js")], held), &[]);
        assert!(gap.missing.is_empty());
        assert_eq!(gap.known[0].skill.name, "Next.js");
    }

    #[test]
    fn custom_targets_have_no_foundations() {
        let g = graph();
        let rust = custom(0, "Rust");
        let gap = analyze(&g, &profile(vec![rust.clone()], vec![]), &[]);
        assert_eq!(gap.missing.len(), 1);
        assert_eq!(gap.missing[0].skill, rust);
        assert_eq!(gap.missing[0].reason, GapReason::Target);
    }

    #[test]
    fn removes_take_needed_skills_out_and_list_them() {
        let g = graph();
        let javascript = skill(&g, "JavaScript");
        let overrides = [
            set(javascript.clone(), GapAction::Remove),
            set(skill(&g, "Docker"), GapAction::Remove),
        ];
        let gap = analyze(
            &g,
            &profile(vec![skill(&g, "React.js")], vec![]),
            &overrides,
        );
        assert_eq!(names(&gap.missing), ["React.js"]);
        assert_eq!(gap.removed, [javascript]);
    }

    #[test]
    fn adds_come_last_by_name_and_keep_the_current_level() {
        let g = graph();
        let elixir = custom(1, "Elixir");
        let docker = skill(&g, "Docker");
        let overrides = [
            set(elixir, GapAction::Add),
            set(docker.clone(), GapAction::Add),
            set(skill(&g, "React.js"), GapAction::Add),
        ];
        let held = vec![(docker, 4)];
        let gap = analyze(&g, &profile(vec![skill(&g, "React.js")], held), &overrides);
        assert_eq!(
            names(&gap.missing),
            ["JavaScript", "React.js", "Docker", "Elixir"]
        );
        assert_eq!(gap.missing[1].reason, GapReason::Target);
        assert_eq!(gap.missing[2].reason, GapReason::Added);
        assert_eq!(gap.missing[2].current, Level::try_from(4).ok());
        assert_eq!(gap.missing[3].current, None);
    }

    #[test]
    fn a_removed_target_brings_no_foundations() {
        let g = graph();
        let react = skill(&g, "React.js");
        let targets = vec![react.clone(), skill(&g, "Docker")];
        let overrides = [set(react.clone(), GapAction::Remove)];
        let gap = analyze(&g, &profile(targets, vec![]), &overrides);
        assert_eq!(names(&gap.missing), ["Docker"]);
        assert_eq!(gap.removed, [react]);
    }

    #[test]
    fn adding_a_known_skill_moves_it_out_of_known() {
        let g = graph();
        let javascript = skill(&g, "JavaScript");
        let held = vec![(javascript.clone(), 4)];
        let overrides = [set(javascript.clone(), GapAction::Add)];
        let gap = analyze(&g, &profile(vec![skill(&g, "React.js")], held), &overrides);
        assert_eq!(names(&gap.missing), ["React.js", "JavaScript"]);
        assert!(gap.known.is_empty());
        assert!(gap.is_added(javascript.id));
        assert!(!gap.is_added(skill(&g, "React.js").id));
    }

    #[test]
    fn gap_actions_round_trip_through_text() {
        for action in [GapAction::Add, GapAction::Remove] {
            assert_eq!(action.as_str().parse::<GapAction>().unwrap(), action);
        }
        let err = "drop".parse::<GapAction>().unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"unknown gap action "drop", expected add or remove"#
        );
    }

    #[test]
    fn serializes_reasons_with_a_kind_tag() {
        let reason = GapReason::Foundation {
            of: vec![SkillId::new(9)],
        };
        let json = serde_json::to_value(&reason).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "foundation", "of": [9]}));
    }
}
