//! Skills and the skill graph loaded from `skills.json`.

use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::alias;

/// Identifier of a skill: taken from `skills.json` for graph skills, assigned by the store for custom ones.
///
/// The two never collide: graph ids must be below [`SkillId::CUSTOM_START`], and custom ids start there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SkillId(i64);

impl SkillId {
    /// The first id given to a custom skill. Graph ids must be positive and below it.
    pub const CUSTOM_START: i64 = 1_000_000;

    pub const fn new(raw: i64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for SkillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Where a skill comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillSource {
    /// Listed in `skills.json`.
    Graph,
    /// Added by a user because the graph doesn't have it (Rust and Elixir, for example).
    Custom,
}

impl SkillSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Graph => "graph",
            Self::Custom => "custom",
        }
    }
}

impl fmt::Display for SkillSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A string that names none of an enum's variants.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown {kind} {value:?}, expected {expected}")]
pub struct UnknownVariant {
    pub kind: &'static str,
    pub value: String,
    pub expected: &'static str,
}

impl FromStr for SkillSource {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "graph" => Ok(Self::Graph),
            "custom" => Ok(Self::Custom),
            other => Err(UnknownVariant {
                kind: "skill source",
                value: other.to_owned(),
                expected: "graph or custom",
            }),
        }
    }
}

/// A skill, from the graph or custom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    /// The skill this one is grouped under (not a strict prerequisite).
    pub parent: Option<SkillId>,
    pub source: SkillSource,
}

/// The key two skill names share when they differ only in ASCII case.
///
/// ASCII folding matches SQLite's `COLLATE NOCASE`, which the store uses for the same purpose.
pub fn name_key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

/// Why `skills.json` could not be turned into a [`SkillGraph`].
#[derive(Debug, Error)]
pub enum GraphError {
    #[error("skills.json is not valid JSON for a skill list")]
    Json(#[from] serde_json::Error),
    #[error("skill id {0} is outside the graph range 1 to {max}", max = SkillId::CUSTOM_START - 1)]
    ReservedId(SkillId),
    #[error("skill {0} has an empty name")]
    EmptyName(SkillId),
    #[error("skill id {0} appears more than once")]
    DuplicateId(SkillId),
    #[error("skill name {0:?} appears more than once")]
    DuplicateName(String),
    #[error("skill {child} has unknown parent {parent}")]
    UnknownParent { child: SkillId, parent: SkillId },
    #[error("skill {0} is part of a parent cycle")]
    Cycle(SkillId),
}

/// One entry of `skills.json`.
#[derive(Deserialize)]
struct RawSkill {
    id: i64,
    name: String,
    parent_id: Option<i64>,
}

/// The skill graph: every skill indexed by id and by case-insensitive name.
#[derive(Debug, Clone)]
pub struct SkillGraph {
    skills: BTreeMap<SkillId, Skill>,
    by_name: HashMap<String, SkillId>,
    /// Ids ordered so that every parent comes before its children.
    parent_first: Vec<SkillId>,
}

impl SkillGraph {
    /// Parses the contents of `skills.json`.
    ///
    /// # Errors
    /// Returns a [`GraphError`] for invalid JSON, empty or duplicate names, duplicate ids,
    /// parents that don't exist, and parent cycles.
    pub fn from_json(json: &str) -> Result<Self, GraphError> {
        let raw: Vec<RawSkill> = serde_json::from_str(json)?;
        Self::from_raw(raw)
    }

    /// Builds the graph in two passes, because the file lists some children before their parents:
    /// index every skill, then check each parent link.
    fn from_raw(raw: Vec<RawSkill>) -> Result<Self, GraphError> {
        let mut skills = BTreeMap::new();
        let mut by_name = HashMap::new();
        for entry in raw {
            let id = SkillId(entry.id);
            if !(1..SkillId::CUSTOM_START).contains(&id.0) {
                return Err(GraphError::ReservedId(id));
            }
            let name = entry.name.trim().to_owned();
            if name.is_empty() {
                return Err(GraphError::EmptyName(id));
            }
            if by_name.insert(name_key(&name), id).is_some() {
                return Err(GraphError::DuplicateName(name));
            }
            let skill = Skill {
                id,
                name,
                parent: entry.parent_id.map(SkillId),
                source: SkillSource::Graph,
            };
            if skills.insert(id, skill).is_some() {
                return Err(GraphError::DuplicateId(id));
            }
        }

        for skill in skills.values() {
            if let Some(parent) = skill.parent.filter(|p| !skills.contains_key(p)) {
                return Err(GraphError::UnknownParent {
                    child: skill.id,
                    parent,
                });
            }
        }

        let parent_first = parent_first_order(&skills)?;
        Ok(Self {
            skills,
            by_name,
            parent_first,
        })
    }

    pub fn get(&self, id: SkillId) -> Option<&Skill> {
        self.skills.get(&id)
    }

    /// Looks a skill up by name, ignoring ASCII case and surrounding whitespace, and
    /// mapping common aliases ("Go", "Postgres") to the graph's spelling.
    pub fn find_by_name(&self, name: &str) -> Option<&Skill> {
        self.by_name
            .get(&name_key(alias::canonical(name)))
            .and_then(|id| self.skills.get(id))
    }

    /// The graph ancestors of `id`, root first (empty for a root, or for a skill the graph
    /// doesn't have, such as a custom one). Terminates because `from_raw` rejects cycles.
    pub fn ancestors(&self, id: SkillId) -> Vec<&Skill> {
        let mut chain: Vec<&Skill> = std::iter::successors(
            self.get(id)
                .and_then(|s| s.parent)
                .and_then(|p| self.get(p)),
            |s| s.parent.and_then(|p| self.get(p)),
        )
        .collect();
        chain.reverse();
        chain
    }

    pub fn len(&self) -> usize {
        self.skills.len()
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// All skills, ordered by id.
    pub fn iter(&self) -> impl Iterator<Item = &Skill> {
        self.skills.values()
    }

    /// All skills, each parent before its children: a safe insertion order for a table
    /// whose `parent_id` is a foreign key.
    pub fn parent_first(&self) -> impl Iterator<Item = &Skill> {
        self.parent_first
            .iter()
            .filter_map(|id| self.skills.get(id))
    }
}

/// Orders ids by depth (roots first), then by id. Fails on a cycle, which would never reach a root.
fn parent_first_order(skills: &BTreeMap<SkillId, Skill>) -> Result<Vec<SkillId>, GraphError> {
    let mut by_depth = Vec::with_capacity(skills.len());
    for &id in skills.keys() {
        let mut depth = 0_usize;
        let mut current = skills.get(&id).and_then(|s| s.parent);
        while let Some(parent) = current {
            depth += 1;
            if depth > skills.len() {
                return Err(GraphError::Cycle(id));
            }
            current = skills.get(&parent).and_then(|s| s.parent);
        }
        by_depth.push((depth, id));
    }
    by_depth.sort_unstable();
    Ok(by_depth.into_iter().map(|(_, id)| id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_GRAPH: &str = include_str!("../../skills.json");

    fn graph(json: &str) -> Result<SkillGraph, GraphError> {
        SkillGraph::from_json(json)
    }

    #[test]
    fn loads_the_real_skill_graph() {
        let graph = graph(REAL_GRAPH).unwrap();
        assert_eq!(graph.len(), 100);
        assert_eq!(graph.iter().filter(|s| s.parent.is_none()).count(), 40);
        assert!(graph.iter().all(|s| s.source == SkillSource::Graph));
    }

    #[test]
    fn rust_and_elixir_are_not_in_the_graph() {
        let graph = graph(REAL_GRAPH).unwrap();
        assert!(graph.find_by_name("Rust").is_none());
        assert!(graph.find_by_name("Elixir").is_none());
    }

    #[test]
    fn links_children_listed_before_their_parents() {
        let json = r#"[
            {"id": 3, "name": "Next.js", "parent_id": 2},
            {"id": 2, "name": "Node.js", "parent_id": 1},
            {"id": 1, "name": "JavaScript", "parent_id": null}
        ]"#;
        let graph = graph(json).unwrap();
        let order: Vec<i64> = graph.parent_first().map(|s| s.id.get()).collect();
        assert_eq!(order, [1, 2, 3]);
        assert_eq!(
            graph.get(SkillId::new(3)).unwrap().parent,
            Some(SkillId::new(2))
        );
    }

    #[test]
    fn parent_first_holds_for_the_real_graph() {
        let graph = graph(REAL_GRAPH).unwrap();
        let mut seen = std::collections::HashSet::new();
        for skill in graph.parent_first() {
            if let Some(parent) = skill.parent {
                assert!(
                    seen.contains(&parent),
                    "{} came before its parent",
                    skill.name
                );
            }
            seen.insert(skill.id);
        }
        assert_eq!(seen.len(), graph.len());
    }

    #[test]
    fn finds_names_ignoring_case_and_whitespace() {
        let graph = graph(REAL_GRAPH).unwrap();
        let sql = graph.find_by_name("  sql ").unwrap();
        assert_eq!(sql.name, "SQL");
    }

    #[test]
    fn rejects_an_unknown_parent() {
        let err = graph(r#"[{"id": 1, "name": "A", "parent_id": 9}]"#).unwrap_err();
        assert!(matches!(err, GraphError::UnknownParent { parent, .. } if parent.get() == 9));
    }

    #[test]
    fn rejects_duplicate_ids_and_names() {
        let ids = r#"[{"id": 1, "name": "A", "parent_id": null}, {"id": 1, "name": "B", "parent_id": null}]"#;
        assert!(matches!(graph(ids), Err(GraphError::DuplicateId(_))));
        let names = r#"[{"id": 1, "name": "Go", "parent_id": null}, {"id": 2, "name": "GO", "parent_id": null}]"#;
        assert!(matches!(graph(names), Err(GraphError::DuplicateName(_))));
    }

    #[test]
    fn rejects_cycles_and_empty_names() {
        let cycle =
            r#"[{"id": 1, "name": "A", "parent_id": 2}, {"id": 2, "name": "B", "parent_id": 1}]"#;
        assert!(matches!(graph(cycle), Err(GraphError::Cycle(_))));
        let empty = r#"[{"id": 1, "name": "  ", "parent_id": null}]"#;
        assert!(matches!(graph(empty), Err(GraphError::EmptyName(_))));
    }

    #[test]
    fn rejects_ids_in_the_custom_range() {
        let json = r#"[{"id": 1000000, "name": "A", "parent_id": null}]"#;
        assert!(matches!(graph(json), Err(GraphError::ReservedId(_))));
        let zero = r#"[{"id": 0, "name": "A", "parent_id": null}]"#;
        assert!(matches!(graph(zero), Err(GraphError::ReservedId(_))));
    }

    #[test]
    fn rejects_invalid_json() {
        assert!(matches!(graph("{}"), Err(GraphError::Json(_))));
    }

    #[test]
    fn skill_source_round_trips_through_strings() {
        for source in [SkillSource::Graph, SkillSource::Custom] {
            assert_eq!(source.as_str().parse::<SkillSource>(), Ok(source));
        }
        assert!("other".parse::<SkillSource>().is_err());
    }
}
