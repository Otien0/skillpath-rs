//! Common names people type for skills that the graph spells differently ("Go" for
//! "Golang", "Postgres" for "PostgreSQL"). Without this, they would become duplicate
//! custom skills, and the gap analysis could not see that the user already knows them.

/// `(alias, graph name)` pairs. Aliases are compared ignoring ASCII case; every graph
/// name must exist in `skills.json` (checked by a test).
const ALIASES: &[(&str, &str)] = &[
    ("amazon web services", "AWS"),
    ("c sharp", "C#"),
    ("cpp", "C++"),
    ("csharp", "C#"),
    ("dotnet", ".NET"),
    ("dotnet core", ".NET Core"),
    ("express", "Express.js"),
    ("expressjs", "Express.js"),
    ("gcp", "Google Cloud"),
    ("go", "Golang"),
    ("js", "JavaScript"),
    ("k8s", "Kubernetes"),
    ("lambda", "AWS Lambda"),
    ("ml", "Machine Learning"),
    ("nest", "Nest.js"),
    ("nestjs", "Nest.js"),
    ("next", "Next.js"),
    ("nextjs", "Next.js"),
    ("node", "Node.js"),
    ("nodejs", "Node.js"),
    ("postgres", "PostgreSQL"),
    ("power bi", "Microsoft Power BI"),
    ("react", "React.js"),
    ("reactjs", "React.js"),
    ("s3", "AWS S3"),
    ("sql server", "MSSQL"),
    ("tailwindcss", "Tailwind"),
    ("ts", "TypeScript"),
    ("vue", "Vue.js"),
    ("vuejs", "Vue.js"),
];

/// The graph's spelling of `name` if it is a known alias, otherwise `name` itself (trimmed).
pub fn canonical(name: &str) -> &str {
    let name = name.trim();
    ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
        .map_or(name, |&(_, graph_name)| graph_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::skill::SkillGraph;

    #[test]
    fn maps_aliases_ignoring_case_and_keeps_other_names() {
        assert_eq!(canonical(" Go "), "Golang");
        assert_eq!(canonical("POSTGRES"), "PostgreSQL");
        assert_eq!(canonical("Rust"), "Rust");
    }

    #[test]
    fn every_alias_targets_a_graph_skill_and_shadows_none() {
        let graph = SkillGraph::from_json(include_str!("../../skills.json")).unwrap();
        for (alias, graph_name) in ALIASES {
            let target = graph.iter().find(|s| s.name == *graph_name);
            assert!(target.is_some(), "{alias} points at missing {graph_name}");
            let shadowed = graph.iter().find(|s| s.name.eq_ignore_ascii_case(alias));
            assert!(shadowed.is_none(), "{alias} is itself a graph name");
        }
    }
}
