//! HTML views rendered with maud (decision D4). Interpolated text is escaped by maud.

use maud::{DOCTYPE, Markup, PreEscaped, html};

mod gap;
mod path;
mod review;
mod today;

use super::{
    flow::ProfilePage,
    form::{ProfileForm, SKILL_ROWS},
};
use crate::{
    advisor::Review,
    domain::{
        profile::{GoalKind, Level, ProfileSummary, UserSkill},
        skill::{Skill, SkillSource},
    },
};

const STYLE: &str = r"
:root { --ink: #1d2330; --muted: #5b6475; --line: #e3e6ec; --bg: #f6f7f9; --accent: #4b47d6; --warn: #b42318; }
* { box-sizing: border-box; }
body { margin: 0; font: 16px/1.5 system-ui, sans-serif; color: var(--ink); background: var(--bg); }
header { background: #fff; border-bottom: 1px solid var(--line); padding: .8rem 1.5rem; display: flex; gap: 1rem; align-items: baseline; }
header a { font-weight: 700; color: var(--accent); text-decoration: none; font-size: 1.2rem; }
header span { color: var(--muted); }
main { max-width: 860px; margin: 1.5rem auto; padding: 0 1rem; }
section { background: #fff; border: 1px solid var(--line); border-radius: 10px; padding: 1rem 1.25rem; margin-bottom: 1.25rem; }
h1, h2 { margin: .2rem 0 .8rem; }
label { display: block; font-weight: 600; margin: .6rem 0 .2rem; }
input, select { font: inherit; padding: .35rem .5rem; border: 1px solid var(--line); border-radius: 6px; width: 100%; }
.grid { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: .5rem; }
.row2 { display: grid; grid-template-columns: 1fr 1fr; gap: .75rem; }
button { font: inherit; font-weight: 600; background: var(--accent); color: #fff; border: 0; border-radius: 6px; padding: .5rem 1.1rem; margin-top: 1rem; cursor: pointer; }
.error { border-color: var(--warn); color: var(--warn); }
.badge { font-size: .75rem; padding: .05rem .45rem; border-radius: 999px; border: 1px solid var(--line); color: var(--muted); }
.badge.custom { border-color: var(--accent); color: var(--accent); }
.chips { display: flex; flex-wrap: wrap; gap: .4rem; padding: 0; list-style: none; }
.chips li { background: var(--bg); border: 1px solid var(--line); border-radius: 999px; padding: .15rem .7rem; }
table { width: 100%; border-collapse: collapse; }
td, th { text-align: left; padding: .4rem .3rem; border-bottom: 1px solid var(--line); }
.dots { color: var(--accent); letter-spacing: .1em; }
.muted { color: var(--muted); }
ul.plain { padding-left: 1.1rem; }
h3 { margin: 1rem 0 .4rem; font-size: 1rem; }
form.inline { display: inline; }
button.link { background: none; color: var(--warn); padding: 0; margin: 0; font-weight: 500; text-decoration: underline; }
.inline-field { display: flex; gap: .5rem; }
.inline-field button { margin-top: 0; }
.badge.warn { border-color: var(--warn); color: var(--warn); }
.bar { height: .6rem; background: var(--line); border-radius: 999px; overflow: hidden; margin: .4rem 0; }
.fill { height: 100%; background: var(--accent); }
.next { background: #eef0ff; border-radius: 8px; padding: .6rem .8rem; }
.changes { border-left: 3px solid var(--accent); padding: .1rem .9rem; margin: .8rem 0; }
ol.steps { padding-left: 1.4rem; }
ol.steps li { padding: .5rem 0; border-bottom: 1px solid var(--line); }
ol.steps li.done .name, ol.steps li.skipped .name { text-decoration: line-through; color: var(--muted); }
.step-head { display: flex; gap: .5rem; align-items: baseline; flex-wrap: wrap; }
.name { font-weight: 600; }
.actions { margin-left: auto; }
.status { color: var(--muted); font-size: .85rem; }
.rationale { margin: .2rem 0 0; color: var(--muted); font-size: .9rem; }
.skip-hint { margin: .2rem 0 0; font-size: .9rem; color: #7a5200; }
button.small { margin: 0 0 0 .3rem; padding: .15rem .6rem; font-size: .85rem; }
.rhythm { font-size: 1.05rem; margin: .2rem 0 .6rem; }
.streak { font-weight: 700; color: var(--accent); }
.minutes { width: 6rem; }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.review { border: 1px solid var(--accent); border-radius: 8px; padding: .6rem .9rem; margin: .8rem 0; background: #fafaff; }
.review .argument { margin: .3rem 0 .5rem; }
.review-actions { display: flex; gap: 1rem; align-items: center; flex-wrap: wrap; }
.review-actions button, .challenge button { margin-top: 0; }
details summary { cursor: pointer; font-weight: 600; margin-top: .8rem; }
";

/// The page frame shared by every view.
pub(crate) fn layout(title: &str, body: &Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " · skillpath" }
                style { (PreEscaped(STYLE)) }
            }
            body {
                header { a href="/" { "skillpath" } span { "your skills, your goal, your path" } }
                main { (body) }
            }
        }
    }
}

/// Home: existing profiles and the form for a new one.
pub(crate) fn index(
    profiles: &[ProfileSummary],
    skills: &[Skill],
    form: &ProfileForm,
    error: Option<&str>,
) -> Markup {
    let body = html! {
        @if let Some(message) = error {
            section.error role="alert" { strong { "Could not save the profile: " } (message) }
        }
        (profile_list(profiles))
        (profile_form(skills, form))
    };
    layout("Profiles", &body)
}

fn profile_list(profiles: &[ProfileSummary]) -> Markup {
    html! {
        section {
            h2 { "Profiles" }
            @if profiles.is_empty() {
                p.muted { "No profiles yet. Create the first one below." }
            } @else {
                ul.plain {
                    @for profile in profiles {
                        li {
                            a href={ "/profiles/" (profile.id) } { (profile.name) }
                            " " span.badge { (profile.goal_kind) } " " (profile.goal_title)
                        }
                    }
                }
            }
        }
    }
}

fn profile_form(skills: &[Skill], form: &ProfileForm) -> Markup {
    html! {
        section {
            h2 { "New skill profile" }
            form method="post" action="/profiles" {
                div.row2 {
                    div { label for="name" { "Name" } input #name name="name" required value=(form.name); }
                    div {
                        label for="years_experience" { "Years of experience" }
                        input #years_experience name="years_experience" type="number" min="0" max="60"
                            value=(form.years_experience);
                    }
                }
                (goal_fields(form))
                (skill_rows(form))
                datalist #skill-names { @for skill in skills { option value=(skill.name) {} } }
                button type="submit" { "Save profile" }
            }
        }
    }
}

fn goal_fields(form: &ProfileForm) -> Markup {
    html! {
        div.row2 {
            div {
                label for="goal_kind" { "Goal type" }
                select #goal_kind name="goal_kind" {
                    @for kind in GoalKind::ALL {
                        option value=(kind) selected[form.goal_kind == kind.as_str()] { (kind) }
                    }
                }
            }
            div {
                label for="goal_title" { "Goal" }
                input #goal_title name="goal_title" required placeholder="Backend engineer in Rust"
                    value=(form.goal_title);
            }
        }
        label for="targets" { "Target skills (comma-separated; anything not in the graph becomes a custom skill)" }
        input #targets name="targets" required placeholder="Rust, PostgreSQL, Docker" value=(form.targets);
    }
}

fn skill_rows(form: &ProfileForm) -> Markup {
    html! {
        label { "Skills you have (name, level 1 to 5, years)" }
        @for row in 0..SKILL_ROWS {
            div.grid {
                input name="skill" list="skill-names" placeholder="Skill" aria-label="Skill"
                    value=(form.skill.get(row).map_or("", String::as_str));
                input name="level" type="number" min=(Level::MIN) max=(Level::MAX) placeholder="Level"
                    aria-label="Level" value=(form.level.get(row).map_or("", String::as_str));
                input name="years" type="number" min="0" max="60" placeholder="Years" aria-label="Years"
                    value=(form.years.get(row).map_or("", String::as_str));
            }
        }
    }
}

/// One profile: experience, goal with target skills, the skills the user has, the gap, and
/// the learning path (`report`, if built). `skills` feeds the gap form's name suggestions.
pub(crate) fn profile(page: &ProfilePage, review: Option<&Review>) -> Markup {
    let ProfilePage {
        profile,
        gap,
        report,
        today,
        skills,
        fallback,
    } = page;
    let body = html! {
        section {
            h1 { (profile.name) }
            p.muted { (profile.years_experience.get()) " years of experience" }
            h2 { "Goal " span.badge { (profile.goal.kind) } }
            p { (profile.goal.title) }
            ul.chips { @for target in &profile.goal.targets { li { (target.name) " " (source_badge(target)) } } }
        }
        section {
            h2 { "Skills" }
            @if profile.skills.is_empty() {
                p.muted { "No skills listed yet." }
            } @else {
                table {
                    tr { th { "Skill" } th { "Level" } th { "Years" } }
                    @for user_skill in &profile.skills { (skill_row(user_skill)) }
                }
            }
        }
        (gap::section(profile, gap))
        @if let Some(today) = today { (today::section(profile.id, today)) }
        (path::section(profile.id, report.as_ref(), review, fallback.as_deref()))
        datalist #skill-names { @for skill in skills { option value=(skill.name) {} } }
        p {
            a href="/" { "All profiles" } " · "
            a href={ "/api/profiles/" (profile.id) } { "Profile JSON" } " · "
            a href={ "/api/profiles/" (profile.id) "/gap" } { "Gap JSON" }
        }
    };
    layout(&profile.name, &body)
}

fn skill_row(user_skill: &UserSkill) -> Markup {
    let level = user_skill.level.get();
    html! {
        tr {
            td { (user_skill.skill.name) " " (source_badge(&user_skill.skill)) }
            td.dots aria-label={ "level " (level) " of " (Level::MAX) } { (level_dots(level)) }
            td { (user_skill.years.get()) }
        }
    }
}

fn source_badge(skill: &Skill) -> Markup {
    html! {
        @match skill.source {
            SkillSource::Graph => span.badge title="From the skill graph" { "graph" },
            SkillSource::Custom => span.badge.custom title="Not in the skill graph; added by a user" { "custom" },
        }
    }
}

fn level_dots(level: u8) -> String {
    (1..=Level::MAX)
        .map(|i| if i <= level { '●' } else { '○' })
        .collect()
}

/// A full-page error with its status code's meaning.
pub(crate) fn error(title: &str, message: &str) -> Markup {
    let body = html! {
        section.error { h1 { (title) } p { (message) } p { a href="/" { "Back to profiles" } } }
    };
    layout(title, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_dots_fill_up_to_the_level() {
        assert_eq!(level_dots(3), "●●●○○");
        assert_eq!(level_dots(5), "●●●●●");
    }

    #[test]
    fn layout_escapes_interpolated_text() {
        let page = error("<script>", "x").into_string();
        assert!(page.contains("&lt;script&gt;"));
        assert!(!page.contains("<script>"));
    }
}
