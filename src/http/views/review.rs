//! "Challenge the order" (decision D11): the button that asks for a review, and the panel
//! with the advisor's argument and, if it argues for a move, a button to accept it.

use maud::{Markup, html};

use super::path::{Work, advisor_badge};
use crate::{
    advisor::{Proposal, Review},
    domain::{path::StepMove, profile::ProfileId},
};

/// The button that asks the advisor to argue about the order.
pub(super) fn challenge_button(id: ProfileId) -> Markup {
    html! {
        form.challenge method="post" action={ "/profiles/" (id) "/path/review" } {
            button.small type="submit" title="Claude argues for one move, or defends the order" {
                "Challenge the order"
            }
        }
    }
}

/// The advisor's argument, with the proposed move (if any) as a button.
pub(super) fn panel(id: ProfileId, review: &Review) -> Markup {
    html! {
        div.review #review {
            h3 { "Challenge the order " (advisor_badge(&review.produced_by, Work::Review)) }
            p.argument { (review.argument) }
            div.review-actions {
                @if let Some(proposal) = &review.proposal { (accept_form(id, proposal)) }
                a href={ "/profiles/" (id) "#path" } {
                    @if review.proposal.is_some() { "Keep my order" } @else { "Close" }
                }
            }
        }
    }
}

fn accept_form(id: ProfileId, proposal: &Proposal) -> Markup {
    let step_move = StepMove::from(proposal);
    html! {
        form.inline method="post" action={ "/profiles/" (id) "/path/moves" } {
            input type="hidden" name="skill_id" value=(step_move.skill);
            @if let Some(before) = step_move.before {
                input type="hidden" name="before" value=(before);
            }
            button.small type="submit" {
                "Move " (proposal.skill.name)
                @match &proposal.before {
                    Some(before) => { " before " (before.name) },
                    None => " to the end",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        path::Advisor,
        skill::{Skill, SkillId, SkillSource},
    };

    fn skill(id: i64, name: &str) -> Skill {
        Skill {
            id: SkillId::new(id),
            name: name.to_owned(),
            parent: None,
            source: SkillSource::Graph,
        }
    }

    #[test]
    fn a_proposal_becomes_a_move_button_and_a_defense_does_not() {
        let id = ProfileId::new(1);
        let moving = Review {
            argument: "Redis first gives you a quick win.".to_owned(),
            proposal: Some(Proposal {
                skill: skill(19, "Redis"),
                before: Some(skill(92, "SQL")),
            }),
            produced_by: Advisor::Llm,
        };
        let html = panel(id, &moving).into_string();
        assert!(html.contains("Move Redis before SQL"));
        assert!(html.contains(r#"name="skill_id" value="19""#));
        assert!(html.contains(r#"name="before" value="92""#));
        assert!(html.contains("Keep my order"));
        assert!(
            html.contains("Argued by Claude"),
            "the badge names the review, not a plan"
        );

        let to_end = Review {
            proposal: Some(Proposal {
                skill: skill(19, "Redis"),
                before: None,
            }),
            ..moving.clone()
        };
        let html = panel(id, &to_end).into_string();
        assert!(html.contains("Move Redis to the end") && !html.contains(r#"name="before""#));

        let defense = Review {
            proposal: None,
            produced_by: Advisor::Rules {
                reason: Some("Claude timed out".to_owned()),
            },
            ..moving
        };
        let html = panel(id, &defense).into_string();
        assert!(!html.contains("/path/moves") && html.contains("Rules: Claude timed out"));
    }
}
