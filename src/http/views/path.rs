//! The learning-path section of a profile page: progress, the next step, the steps with
//! their controls, what changed since the previous version, and recent history.

use maud::{Markup, html};

use super::{review, source_badge};
use crate::{
    advisor::{Review, worth_reviewing},
    domain::{
        path::{Advisor, PathDiff, PathStep, StepStatus},
        profile::ProfileId,
        progress::{PathReport, ProgressEvent, ProgressKind},
        skill::Skill,
    },
};

/// The path for profile `id`, or a button to build it when there is none yet.
/// With `review`, the advisor's argument about the order shows above the steps; with
/// `fallback`, why Claude failed on a rebuild that left the path unchanged.
pub(super) fn section(
    id: ProfileId,
    report: Option<&PathReport>,
    review: Option<&Review>,
    fallback: Option<&str>,
) -> Markup {
    html! {
        section #path {
            @match report {
                None => {
                    h2 { "Learning path" }
                    p.muted { "Turn the gap into ordered steps with time estimates, then track your progress." }
                    form method="post" action={ "/profiles/" (id) "/path" } {
                        button type="submit" { "Build my learning path" }
                    }
                },
                Some(report) => {
                    @if let Some(reason) = fallback {
                        p.fallback role="status" {
                            span.badge.warn { "Rules: " (reason) }
                            " Claude's rebuild failed, so the rules checked your path: nothing changed."
                        }
                    }
                    (path(id, report, review))
                },
            }
        }
    }
}

fn path(id: ProfileId, report: &PathReport, review: Option<&Review>) -> Markup {
    let progress = &report.progress;
    html! {
        h2 {
            "Learning path " span.badge { "v" (report.path.version) } " "
            (advisor_badge(&report.path.produced_by, Work::Plan))
        }
        div.bar role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=(progress.percent) {
            div.fill style={ "width: " (progress.percent) "%" } {}
        }
        p.muted {
            (progress.done_steps) " of " (progress.steps) " steps done · "
            (duration(progress.done_minutes)) " of " (duration(progress.total_minutes)) " · "
            strong { (duration(progress.remaining_minutes)) " left" }
            @if progress.skipped_steps > 0 { " · " (progress.skipped_steps) " skipped" }
        }
        @match (&report.next, report.path.steps.is_empty()) {
            (Some(next), _) => p.next {
                strong { "Next up: " } (next.skill.name) " (" (duration(next.est_minutes.get())) ")"
            },
            (None, true) => p.next { "Nothing to learn: the gap is empty." },
            (None, false) => p.next { strong { "All done." } " Every step is done or skipped." },
        }
        @if let Some(diff) = &report.changes { (changes(diff)) }
        @if let Some(review) = review {
            (review::panel(id, review))
        } @else if worth_reviewing(&report.path) {
            (review::challenge_button(id))
        }
        ol.steps {
            @for step in &report.path.steps { (step_item(id, step)) }
        }
        @if !report.history.is_empty() {
            details {
                summary { "History" }
                ul.plain { @for event in &report.history { li { (event_line(event)) } } }
            }
        }
    }
}

/// What an advisor produced, which decides the badge's tooltip.
#[derive(Debug, Clone, Copy)]
pub(super) enum Work {
    Plan,
    Review,
}

impl Work {
    /// The tooltips for Claude, for the rules, and for the rules after Claude failed.
    const fn titles(self) -> [&'static str; 3] {
        match self {
            Self::Plan => [
                "Planned by Claude, checked against the gap",
                "Planned by the deterministic rules",
                "Claude's plan was not used, so the rules planned this path",
            ],
            Self::Review => [
                "Argued by Claude; a move it proposes is checked against your path",
                "Reviewed by the deterministic rules, which keep your order",
                "Claude's review was not used, so the rules reviewed the order",
            ],
        }
    }
}

/// Which advisor produced `work`, with the fallback reason if Claude failed.
pub(super) fn advisor_badge(advisor: &Advisor, work: Work) -> Markup {
    let [by_claude, by_rules, after_failure] = work.titles();
    html! {
        @match advisor {
            Advisor::Llm => span.badge.custom title=(by_claude) { "Claude" },
            Advisor::Rules { reason: None } => span.badge title=(by_rules) { "Rules" },
            Advisor::Rules { reason: Some(reason) } => span.badge.warn title=(after_failure) {
                "Rules: " (reason)
            },
        }
    }
}

fn step_item(id: ProfileId, step: &PathStep) -> Markup {
    let action = format!("/profiles/{id}/path/steps/{}", step.skill.id);
    html! {
        li class=(step.status.as_str()) {
            div.step-head {
                span.name { (step.skill.name) } " " (source_badge(&step.skill)) " "
                span.muted { (duration(step.est_minutes.get())) }
                span.actions {
                    @match step.status {
                        StepStatus::Todo => {
                            (status_button(&action, StepStatus::Done, "Done"))
                            (status_button(&action, StepStatus::Skipped, "Skip"))
                        },
                        StepStatus::Done | StepStatus::Skipped => {
                            span.status { (step.status) } " "
                            (status_button(&action, StepStatus::Todo, "Undo"))
                        },
                    }
                }
            }
            p.rationale { (step.rationale) }
            @if let Some(reason) = &step.skip_reason {
                @if step.status == StepStatus::Todo {
                    p.skip-hint { strong { "You may be able to skip this: " } (reason) }
                }
            }
        }
    }
}

fn status_button(action: &str, status: StepStatus, label: &str) -> Markup {
    html! {
        form.inline method="post" action=(action) {
            input type="hidden" name="status" value=(status);
            button.small type="submit" { (label) }
        }
    }
}

fn changes(diff: &PathDiff) -> Markup {
    html! {
        div.changes {
            h3 { "What changed since v" (diff.from_version) }
            @if diff.is_empty() {
                p.muted { "Only the explanations changed." }
            } @else {
                ul.plain {
                    @if !diff.added.is_empty() { li { strong { "Added: " } (names(&diff.added)) } }
                    @if !diff.removed.is_empty() { li { strong { "Removed: " } (names(&diff.removed)) } }
                    @if !diff.moved.is_empty() { li { strong { "Moved: " } (names(&diff.moved)) } }
                    @for change in &diff.re_estimated {
                        li {
                            strong { "Re-estimated: " } (change.skill.name) ", "
                            (duration(change.from.get())) " to " (duration(change.to.get()))
                        }
                    }
                }
            }
        }
    }
}

fn event_line(event: &ProgressEvent) -> Markup {
    let skill = event.skill.as_ref().map_or("a step", |s| s.name.as_str());
    html! {
        span.badge { "v" (event.version) } " "
        @match event.kind {
            ProgressKind::Done => { "Done: " (skill) },
            ProgressKind::Undone => { "Back to do: " (skill) },
            ProgressKind::Skipped => { "Skipped: " (skill) },
            ProgressKind::PathChanged if event.version.get() == 1 => "Path created",
            ProgressKind::PathChanged => "New version: the path changed",
        }
        " " span.muted { (event.at) }
    }
}

fn names(skills: &[Skill]) -> String {
    skills
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Minutes as "45 min", "10 h" or "7 h 30 min".
pub(super) fn duration(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(0), "0 min");
        assert_eq!(duration(45), "45 min");
        assert_eq!(duration(600), "10 h");
        assert_eq!(duration(450), "7 h 30 min");
    }

    #[test]
    fn a_fallback_badge_shows_the_reason() {
        let advisor = Advisor::Rules {
            reason: Some("timeout".to_owned()),
        };
        assert!(
            advisor_badge(&advisor, Work::Plan)
                .into_string()
                .contains("Rules: timeout")
        );
    }
}
