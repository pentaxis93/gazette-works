//! The page-one meeting run on prepared pitches with the desk's compiled skills.

use crate::bindings::Bindings;
use crate::craft::Skill;
use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::handover::{self, MeetingDecision};
use crate::roles::{Role, Round};
use crate::tasks::{self, Filing, Inputs};
use std::fs;
use std::path::Path;

pub fn run(exercise: &Path, output: &Path, bindings: &Bindings, gazette: &Path) -> Result<u8> {
    let exercise = fs::canonicalize(exercise)
        .context(|| format!("cannot read exercise {}", exercise.display()))?;
    let pitches = exercise.join("pitches");
    let recommendation = exercise.join("recommendation.md");
    handover::prose(&recommendation, "recommendation.md").map_err(Error::new)?;
    let mut names = Vec::new();
    for entry in
        fs::read_dir(&pitches).context(|| format!("cannot read pitches {}", pitches.display()))?
    {
        let entry = entry.context(|| "cannot read a pitch entry".to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::new("a pitch file name is not UTF-8"))?;
        if name.ends_with(".md") {
            handover::prose(&entry.path(), &name).map_err(Error::new)?;
            names.push(name);
        }
    }
    if names.is_empty() {
        return Err(Error::new("pitches/ holds no .md pitch"));
    }
    names.sort();

    fs::create_dir_all(output).context(|| format!("cannot create {}", output.display()))?;
    let output =
        fs::canonicalize(output).context(|| format!("cannot resolve {}", output.display()))?;
    let dir = output.join("tasks/editor-meeting-exercise/attempt-1");
    fs::create_dir_all(&dir).context(|| format!("cannot create {}", dir.display()))?;
    let handover = dir.join("output");
    fs::create_dir(&handover).context(|| format!("cannot create {}", handover.display()))?;
    let beats = output.join("beats");
    fs::create_dir_all(&beats).context(|| "cannot create exercise beat notes".to_string())?;
    let coverage = output.join("coverage.json");
    fs::write(&coverage, b"{\"stories\":[]}")
        .context(|| "cannot write exercise coverage".to_string())?;
    let skills: Vec<Skill> = doctrine::SKILLS
        .iter()
        .filter(|(role, _, _)| *role == Role::Desk)
        .map(|(_, name, text)| Skill {
            name: name.to_string(),
            description: doctrine::skill_description(text).to_string(),
            path: Path::new("skills/desk").join(name).join("SKILL.md"),
            text: text.to_string(),
        })
        .collect();
    let inputs = Inputs::default()
        .path("pitches", &pitches)
        .path("recommendation", &recommendation)
        .path("pitch reporting", &pitches)
        .path("beat notes", &beats)
        .path("delivered coverage", &coverage);
    let prompt = tasks::prompt(
        doctrine::CHARTER,
        doctrine::READER,
        &skills,
        None,
        &inputs,
        &handover,
        &Filing {
            write: "meeting.md, decision.json",
            shapes: &[],
        },
        None,
    );
    let binding = bindings.for_role(Role::Desk);
    let facts = tasks::launch_standalone(
        gazette,
        binding,
        &prompt,
        &dir,
        &output,
        serde_json::json!({"task": "editor-meeting-exercise", "role": "desk", "harness": binding.harness}),
    )?;
    match (facts.code, facts.signal) {
        (Some(0), _) => {}
        (Some(code), _) => {
            return Err(Error::new(format!(
                "the exercise editor exited with status {code}"
            )));
        }
        (None, Some(signal)) => {
            return Err(Error::new(format!(
                "the exercise editor was killed by signal {signal}"
            )));
        }
        (None, None) => return Err(Error::new("the exercise editor's exit status is unknown")),
    }
    handover::prose(&handover.join("meeting.md"), "meeting.md").map_err(Error::new)?;
    let decision = fs::read(handover.join("decision.json"))
        .context(|| "cannot read decision.json".to_string())?;
    MeetingDecision::parse(&decision, &names, Round::First).map_err(Error::new)?;
    for name in ["meeting.md", "decision.json"] {
        fs::copy(handover.join(name), output.join(name))
            .context(|| format!("cannot keep exercise {name}"))?;
    }
    Ok(0)
}
