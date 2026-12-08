//! The gap section of a profile page: what to learn, what is known, and what was removed.

use maud::{Markup, html};

use super::{level_dots, source_badge};
use crate::domain::{
    gap::{Gap, GapItem, GapReason},
    profile::{Goal, Level, Profile},
};

/// The gap for `profile`, with a remove button per skill, a restore button per removed
/// skill, and a form to add any skill (`#skill-names` suggests names from the graph).
pub(super) fn section(profile: &Profile, gap: &Gap) -> Markup {
    let base = format!("/profiles/{}/gap/skills", profile.id);
    html! {
        section #gap {
            h2 { "Gap analysis" }
            p.muted {
                "Your goal's target skills, plus the skills that group them in the graph (learn those first). "
                "Skills you know at level " (Gap::KNOWN_LEVEL.get()) " or above are left out."
            }
            @if gap.missing.is_empty() {
                p { strong { "Nothing missing." } " You know every skill this goal needs." }
            } @else {
                p { strong { (gap.missing.len()) " skills to learn" } }
                table {
                    tr { th { "Skill" } th { "Why" } th { "You now" } th {} }
                    @for item in &gap.missing { (missing_row(item, &profile.goal, &base)) }
                }
            }
            @if !gap.known.is_empty() {
                h3 { "Already known" }
                ul.chips {
                    @for user_skill in &gap.known {
                        li { (user_skill.skill.name) " " span.dots { (level_dots(user_skill.level.get())) } }
                    }
                }
            }
            @if !gap.removed.is_empty() {
                h3 { "Removed by you" }
                ul.chips {
                    @for skill in &gap.removed {
                        li {
                            s { (skill.name) } " "
                            form.inline method="post" action=(base) {
                                input type="hidden" name="name" value=(skill.name);
                                button.link type="submit" { "restore" }
                            }
                        }
                    }
                }
            }
            form.add method="post" action=(base) {
                label for="gap-name" { "Add a skill to the gap (a name not in the graph becomes a custom skill)" }
                div.inline-field {
                    input #gap-name name="name" list="skill-names" required placeholder="Docker";
                    button type="submit" { "Add" }
                }
            }
        }
    }
}

fn missing_row(item: &GapItem, goal: &Goal, base: &str) -> Markup {
    html! {
        tr {
            td { (item.skill.name) " " (source_badge(&item.skill)) }
            td { (reason(&item.reason, goal)) }
            td {
                @match item.current {
                    Some(level) => span.dots aria-label={ "level " (level.get()) " of " (Level::MAX) } {
                        (level_dots(level.get()))
                    },
                    None => span.muted { "new" },
                }
            }
            td {
                form.inline method="post" action={ (base) "/" (item.skill.id) "/remove" } {
                    button.link type="submit" title="Take this skill out of the gap" { "remove" }
                }
            }
        }
    }
}

fn reason(reason: &GapReason, goal: &Goal) -> Markup {
    html! {
        @match reason {
            GapReason::Target => span.badge { "goal target" },
            GapReason::Added => span.badge.custom { "added by you" },
            GapReason::Foundation { of } => {
                span.badge { "foundation" } " for " (goal.target_names(of).join(", "))
            },
        }
    }
}
