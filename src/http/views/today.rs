//! The "Today" section of a profile page (decision D10): the step to study now, a button
//! to log the session, the daily rhythm in plain words, and how long the rest will take.

use maud::{Markup, html};

use super::path::duration;
use crate::domain::{
    practice::{Rhythm, StudyMinutes, Today},
    profile::ProfileId,
};

pub(super) fn section(id: ProfileId, today: &Today) -> Markup {
    let daily = today.daily_minutes.get();
    html! {
        section #today {
            h2 { "Today " span.badge { (today.day) } }
            p.rhythm { (rhythm_line(today)) }
            @match &today.focus {
                None => p.muted { "Every step is done or skipped: nothing left to study on this path." },
                Some(focus) => {
                    p.next {
                        strong { "Focus: " } (focus.skill.name) " · "
                        (duration(focus.logged_minutes)) " of " (duration(focus.est_minutes.get())) " logged"
                    }
                    @if focus.reached_estimate {
                        p.skip-hint {
                            "You have put in the estimated time. Mark the step done below when it feels solid."
                        }
                    }
                    form.inline-field method="post" action={ "/profiles/" (id) "/sessions" } {
                        label.sr-only for="minutes" { "Minutes studied" }
                        input #minutes .minutes name="minutes" type="number"
                            min=(StudyMinutes::MIN) max=(StudyMinutes::MAX)
                            value=(if today.left_today > 0 { today.left_today.max(StudyMinutes::MIN) } else { daily });
                        button type="submit" { "Log minutes" }
                    }
                    p.muted {
                        "At " (daily) " minutes a day, the steps left take about "
                        (today.days_to_finish) " study " (if today.days_to_finish == 1 { "day" } else { "days" }) "."
                    }
                }
            }
        }
    }
}

/// One line on where the developer stands, in the voice of a coach, not a scoreboard.
fn rhythm_line(today: &Today) -> Markup {
    let daily = today.daily_minutes.get();
    html! {
        @match today.rhythm {
            Rhythm::FirstDay => {
                "Day one. " (daily) " minutes on the step below is a real start."
            },
            Rhythm::OnTrack if today.left_today == 0 => {
                (streak(today.streak))
                "Today's " (daily) " minutes are done. Stopping here is part of the plan."
            },
            Rhythm::OnTrack => {
                (streak(today.streak))
                (today.left_today) " minutes keep it going today."
            },
            Rhythm::MissedOne => {
                "You missed yesterday, and that is fine: one missed day does not break a habit. "
                "Today's " (daily) " minutes are the ones that count."
            },
            Rhythm::WelcomeBack { days_away } => {
                "Welcome back after " (days_away) " days. Nothing to catch up on: start with "
                (daily) " minutes today."
            },
        }
    }
}

/// "3-day streak. ", or nothing when there is no streak (sessions dated after today).
fn streak(days: u32) -> Markup {
    html! { @if days > 0 { span.streak { (days) "-day streak. " } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::practice::Day;

    fn today(rhythm: Rhythm, streak: u32, left_today: u32) -> Today {
        Today {
            day: Day::from_unix_days(0),
            daily_minutes: StudyMinutes::DAILY,
            focus: None,
            logged_today: 20 - left_today,
            left_today,
            rhythm,
            streak,
            days_to_finish: 0,
        }
    }

    #[test]
    fn each_rhythm_reads_as_encouragement() {
        let line = |t: Today| rhythm_line(&t).into_string();
        assert!(line(today(Rhythm::FirstDay, 0, 20)).contains("Day one"));
        assert!(line(today(Rhythm::OnTrack, 3, 0)).contains("3-day streak"));
        assert!(line(today(Rhythm::OnTrack, 3, 0)).contains("are done"));
        assert!(line(today(Rhythm::OnTrack, 3, 15)).contains("15 minutes keep it going"));
        assert!(!line(today(Rhythm::OnTrack, 0, 15)).contains("streak"));
        assert!(line(today(Rhythm::MissedOne, 0, 20)).contains("does not break a habit"));
        let back = line(today(Rhythm::WelcomeBack { days_away: 6 }, 0, 20));
        assert!(back.contains("after 6 days") && back.contains("Nothing to catch up on"));
    }
}
