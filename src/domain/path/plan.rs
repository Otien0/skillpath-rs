//! The rule-based plan: the gap in prerequisite order, with time estimates and a short
//! rationale per step (decision D8). Deterministic, so it is also the LLM's fallback.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

use super::{LearningPath, Minutes, PathStep, PlannedStep};
use crate::domain::{
    gap::{Gap, GapItem, GapReason},
    profile::{Goal, Level},
    skill::{Skill, SkillGraph, SkillId},
};

/// Study time is planned in sessions of this many minutes.
pub(super) const SESSION: u32 = 30;
/// A broad skill (a graph root, or a custom skill): about 20 hours to get productive,
/// after Kaufman's "first 20 hours" of deliberate practice.
const BROAD_SKILL: u32 = 20 * 60;
/// A narrower skill grouped under a parent: about 10 hours, since it builds on the parent.
const NARROW_SKILL: u32 = 10 * 60;

/// The rule-based plan for `gap`: every missing skill once, ancestors before descendants,
/// otherwise in the order of `previous` (the path it replaces, so an order the developer
/// chose survives a replan; decision D11), then in gap order (the goal's priority) for
/// skills new to the path. Every estimate and rationale is the rules' own, so this is
/// also the baseline Claude plans against.
pub fn rule_plan(
    graph: &SkillGraph,
    goal: &Goal,
    gap: &Gap,
    previous: Option<&LearningPath>,
) -> Vec<PlannedStep> {
    let was_at: HashMap<SkillId, usize> = previous
        .into_iter()
        .flat_map(|path| path.steps.iter())
        .enumerate()
        .map(|(at, step)| (step.skill.id, at))
        .collect();
    let mut items: Vec<&GapItem> = gap.missing.iter().collect();
    // A stable sort: skills new to the path keep their gap order, after the others.
    items.sort_by_key(|item| was_at.get(&item.skill.id).copied().unwrap_or(usize::MAX));
    let skills: Vec<&Skill> = items.iter().map(|item| &item.skill).collect();
    prerequisite_order(graph, &skills)
        .into_iter()
        .filter_map(|at| items.get(at).copied())
        .map(|item| PlannedStep {
            skill: item.skill.clone(),
            est_minutes: estimate(&item.skill, item.current),
            rationale: rationale(graph, goal, item),
            skip_reason: None,
        })
        .collect()
}

/// The rules' replan of `previous`: [`rule_plan`], except that a step already on
/// `previous` keeps its estimate, rationale and skip hint. The rules know nothing new
/// about such a step, so a fallback never overwrites Claude's work with defaults, and an
/// unchanged gap gives an unchanged path. Only skills new to the path get rule estimates.
pub fn rule_replan(
    graph: &SkillGraph,
    goal: &Goal,
    gap: &Gap,
    previous: Option<&LearningPath>,
) -> Vec<PlannedStep> {
    let kept: HashMap<SkillId, &PathStep> = previous
        .into_iter()
        .flat_map(|path| path.steps.iter())
        .map(|step| (step.skill.id, step))
        .collect();
    rule_plan(graph, goal, gap, previous)
        .into_iter()
        .map(|step| {
            kept.get(&step.skill.id)
                .map_or(step, |&old| PlannedStep::from(old))
        })
        .collect()
}

/// Indices into `skills`, ordered so that every graph ancestor comes before its
/// descendants. Among the skills that are free to go next, the lowest index goes first
/// (Kahn's algorithm with a min-heap), so the result is deterministic and keeps the input
/// order wherever the graph allows.
pub fn prerequisite_order(graph: &SkillGraph, skills: &[&Skill]) -> Vec<usize> {
    let index: HashMap<_, _> = skills.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut waiting_on = vec![0_usize; skills.len()];
    let mut unlocks: Vec<Vec<usize>> = vec![Vec::new(); skills.len()];
    for (i, skill) in skills.iter().enumerate() {
        for ancestor in graph.ancestors(skill.id) {
            if let (Some(&before), Some(count)) = (index.get(&ancestor.id), waiting_on.get_mut(i)) {
                *count += 1;
                if let Some(list) = unlocks.get_mut(before) {
                    list.push(i);
                }
            }
        }
    }

    let mut ready: BinaryHeap<Reverse<usize>> = (0..skills.len())
        .filter(|&i| waiting_on.get(i) == Some(&0))
        .map(Reverse)
        .collect();
    let mut order = Vec::with_capacity(skills.len());
    while let Some(Reverse(i)) = ready.pop() {
        order.push(i);
        for &next in unlocks.get(i).into_iter().flatten() {
            if let Some(count) = waiting_on.get_mut(next) {
                *count -= 1;
                if *count == 0 {
                    ready.push(Reverse(next));
                }
            }
        }
    }
    order
}

/// Study time for `skill`: [`BROAD_SKILL`] or [`NARROW_SKILL`], cut to three quarters at
/// level 1, half at level 2 and a quarter (a refresher) from level 3, then rounded up to
/// whole sessions.
pub fn estimate(skill: &Skill, current: Option<Level>) -> Minutes {
    let base = if skill.parent.is_some() {
        NARROW_SKILL
    } else {
        BROAD_SKILL
    };
    let minutes = (base * quarters_left(current) / 4).div_ceil(SESSION) * SESSION;
    Minutes::saturating(minutes)
}

/// How many quarters of the full time are left at the user's current level.
fn quarters_left(current: Option<Level>) -> u32 {
    match current.map(Level::get) {
        None => 4,
        Some(1) => 3,
        Some(2) => 2,
        Some(_) => 1,
    }
}

fn rationale(graph: &SkillGraph, goal: &Goal, item: &GapItem) -> String {
    let why = match &item.reason {
        GapReason::Target => "A target skill of your goal.".to_owned(),
        GapReason::Foundation { of } => format!(
            "Groups {} in the skill graph, so it comes first.",
            goal.target_names(of).join(" and ")
        ),
        GapReason::Added => "You added it to the gap.".to_owned(),
    };
    let size = match item.skill.parent.and_then(|id| graph.get(id)) {
        Some(parent) => format!(
            "A narrower skill under {}: about {} hours.",
            parent.name,
            NARROW_SKILL / 60
        ),
        None => format!("A broad skill: about {} hours.", BROAD_SKILL / 60),
    };
    match item.current {
        None => format!("{why} {size}"),
        Some(level) => format!(
            "{why} {size} You are at level {}, so plan {}% of that.",
            level.get(),
            quarters_left(Some(level)) * 25
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        gap::{GapAction, GapOverride, analyze},
        path::{Advisor, Version},
        profile::{GoalKind, Profile, ProfileId, UserSkill, Years},
        skill::SkillSource,
    };

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../../skills.json")).unwrap()
    }

    fn skill(graph: &SkillGraph, name: &str) -> Skill {
        graph.find_by_name(name).unwrap().clone()
    }

    fn profile(targets: Vec<Skill>, held: Vec<(Skill, u8)>) -> Profile {
        Profile {
            id: ProfileId::new(1),
            name: "Ada".to_owned(),
            years_experience: Years::default(),
            goal: Goal {
                kind: GoalKind::Stack,
                title: "Goal".to_owned(),
                targets,
            },
            skills: held
                .into_iter()
                .map(|(skill, level)| UserSkill {
                    skill,
                    level: Level::try_from(level).unwrap(),
                    years: Years::default(),
                })
                .collect(),
        }
    }

    fn names(plan: &[PlannedStep]) -> Vec<&str> {
        plan.iter().map(|s| s.skill.name.as_str()).collect()
    }

    /// Every step's graph ancestors that are in the plan come before it.
    fn respects_ancestors(graph: &SkillGraph, plan: &[PlannedStep]) -> bool {
        plan.iter().enumerate().all(|(i, step)| {
            graph.ancestors(step.skill.id).iter().all(|ancestor| {
                plan.iter()
                    .position(|s| s.skill.id == ancestor.id)
                    .is_none_or(|at| at < i)
            })
        })
    }

    #[test]
    fn a_replan_keeps_the_previous_order_where_the_graph_allows() {
        let g = graph();
        let p = profile(
            vec![
                skill(&g, "PostgreSQL"),
                skill(&g, "Docker"),
                skill(&g, "Redis"),
            ],
            vec![],
        );
        let gap = analyze(&g, &p, &[]);
        let first = rule_plan(&g, &p.goal, &gap, None);
        assert_eq!(names(&first), ["SQL", "PostgreSQL", "Docker", "Redis"]);

        // The developer moved Redis first; a replan with Kubernetes added keeps that.
        let moved = ["Redis", "SQL", "PostgreSQL", "Docker"];
        let previous = LearningPath::next_version(
            None,
            moved
                .iter()
                .map(|name| {
                    first
                        .iter()
                        .find(|s| s.skill.name == *name)
                        .unwrap()
                        .clone()
                })
                .collect(),
            Advisor::RULES,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(previous.version, Version::FIRST);
        let more = profile(
            vec![
                skill(&g, "PostgreSQL"),
                skill(&g, "Docker"),
                skill(&g, "Redis"),
                skill(&g, "Kubernetes"),
            ],
            vec![],
        );
        let gap = analyze(&g, &more, &[]);
        let replan = rule_plan(&g, &more.goal, &gap, Some(&previous));
        let names = names(&replan);
        assert_eq!(names[..4], moved, "the chosen order holds");
        assert!(
            respects_ancestors(&g, &replan),
            "new steps still follow what groups them"
        );
    }

    #[test]
    fn a_rule_replan_keeps_each_known_steps_estimate_rationale_and_hint() {
        let g = graph();
        let p = profile(vec![skill(&g, "PostgreSQL"), skill(&g, "Redis")], vec![]);
        let gap = analyze(&g, &p, &[]);
        let claude: Vec<PlannedStep> = rule_plan(&g, &p.goal, &gap, None)
            .into_iter()
            .map(|step| PlannedStep {
                est_minutes: Minutes::try_from(45).unwrap(),
                rationale: format!("Claude on {}", step.skill.name),
                skip_reason: Some("Your Go covers it.".to_owned()),
                ..step
            })
            .collect();
        let previous =
            LearningPath::next_version(None, claude.clone(), Advisor::Llm, &HashMap::new())
                .unwrap();
        assert_eq!(
            rule_replan(&g, &p.goal, &gap, Some(&previous)),
            claude,
            "nothing new, nothing changes"
        );
        assert_ne!(
            rule_plan(&g, &p.goal, &gap, Some(&previous)),
            claude,
            "the baseline stays the rules' own"
        );

        let more = profile(
            vec![
                skill(&g, "PostgreSQL"),
                skill(&g, "Redis"),
                skill(&g, "Docker"),
            ],
            vec![],
        );
        let replan = rule_replan(&g, &more.goal, &analyze(&g, &more, &[]), Some(&previous));
        assert_eq!(replan[..claude.len()], claude[..]);
        let docker = replan.last().unwrap();
        assert_eq!(docker.skill.name, "Docker");
        assert_eq!(
            docker.est_minutes,
            estimate(&docker.skill, None),
            "a new skill gets the rules' estimate"
        );
    }

    #[test]
    fn the_plan_follows_the_gap_and_estimates_each_step() {
        let g = graph();
        let p = profile(vec![skill(&g, "Next.js"), skill(&g, "Docker")], vec![]);
        let gap = analyze(&g, &p, &[]);
        let plan = rule_plan(&g, &p.goal, &gap, None);
        assert_eq!(names(&plan), ["JavaScript", "Node.js", "Next.js", "Docker"]);
        let minutes: Vec<u32> = plan.iter().map(|s| s.est_minutes.get()).collect();
        assert_eq!(minutes, [1200, 600, 600, 1200]);
        assert!(respects_ancestors(&g, &plan));
        assert_eq!(
            plan[0].rationale,
            "Groups Next.js in the skill graph, so it comes first. A broad skill: about 20 hours."
        );
    }

    #[test]
    fn an_added_ancestor_moves_before_its_descendants() {
        let g = graph();
        let javascript = skill(&g, "JavaScript");
        let p = profile(vec![skill(&g, "React.js")], vec![(javascript.clone(), 4)]);
        let overrides = [GapOverride {
            skill: javascript,
            action: GapAction::Add,
        }];
        let gap = analyze(&g, &p, &overrides);
        assert_eq!(
            gap.missing[0].skill.name, "React.js",
            "the gap lists adds last"
        );
        let plan = rule_plan(&g, &p.goal, &gap, None);
        assert_eq!(names(&plan), ["JavaScript", "React.js"]);
        assert!(respects_ancestors(&g, &plan));
        assert_eq!(
            plan[0].est_minutes.get(),
            300,
            "a refresher: a quarter of 20 hours"
        );
    }

    #[test]
    fn estimates_shrink_with_the_current_level_in_whole_sessions() {
        let g = graph();
        let react = skill(&g, "React.js");
        let at = |level: u8| estimate(&react, Level::try_from(level).ok()).get();
        assert_eq!(estimate(&react, None).get(), 600);
        assert_eq!([at(1), at(2), at(3)], [450, 300, 150]);
        let rust = Skill {
            id: SkillId::new(SkillId::CUSTOM_START),
            name: "Rust".to_owned(),
            parent: None,
            source: SkillSource::Custom,
        };
        assert_eq!(estimate(&rust, None).get(), 1200);
        assert!(estimate(&rust, None).get().is_multiple_of(SESSION));
    }

    #[test]
    fn a_weak_skill_says_how_much_of_the_time_to_plan() {
        let g = graph();
        let p = profile(vec![skill(&g, "PostgreSQL")], vec![(skill(&g, "SQL"), 2)]);
        let plan = rule_plan(&g, &p.goal, &analyze(&g, &p, &[]), None);
        assert_eq!(names(&plan), ["SQL", "PostgreSQL"]);
        assert!(
            plan[0]
                .rationale
                .ends_with("You are at level 2, so plan 50% of that.")
        );
        assert!(plan[1].rationale.contains("under SQL: about 10 hours"));
    }

    #[test]
    fn prerequisite_order_keeps_input_order_when_the_graph_allows() {
        let g = graph();
        let skills = [
            skill(&g, "Docker"),
            skill(&g, "Next.js"),
            skill(&g, "JavaScript"),
        ];
        let refs: Vec<&Skill> = skills.iter().collect();
        assert_eq!(prerequisite_order(&g, &refs), [0, 2, 1]);
        assert!(prerequisite_order(&g, &[]).is_empty());
    }
}
