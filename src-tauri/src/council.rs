use std::time::Duration;

use futures_util::future::join_all;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db;
use crate::error::{message, AppError, AppResult};
use crate::gemini::GeminiClient;
use crate::models::{Persona, PersonaRef, Synthesis, Turn};
use crate::state::AppState;

pub const EVENT: &str = "council://event";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum CouncilEvent {
    Start {
        turn_id: String,
        personas: Vec<PersonaRef>,
    },
    PersonaStart {
        turn_id: String,
        persona_id: String,
    },
    PersonaDelta {
        turn_id: String,
        persona_id: String,
        text: String,
    },
    PersonaDone {
        turn_id: String,
        persona_id: String,
    },
    PersonaError {
        turn_id: String,
        persona_id: String,
        message: String,
    },
    RebuttalStart {
        turn_id: String,
        persona_ids: Vec<String>,
    },
    RebuttalPersonaStart {
        turn_id: String,
        persona_id: String,
    },
    RebuttalDelta {
        turn_id: String,
        persona_id: String,
        text: String,
    },
    RebuttalDone {
        turn_id: String,
        persona_id: String,
    },
    RebuttalError {
        turn_id: String,
        persona_id: String,
        message: String,
    },
    SynthesisStart {
        turn_id: String,
    },
    Done {
        turn_id: String,
        synthesis: Synthesis,
    },
    SynthesisError {
        turn_id: String,
        message: String,
    },
}

fn emit(app: &AppHandle, event: CouncilEvent) {
    let _ = app.emit(EVENT, event);
}

/// Turns a model result into text worth showing, or the message to show instead.
/// An empty answer counts as a failure, so a councillor is never left waiting.
fn spoken(result: AppResult<String>, empty: &str) -> Result<String, String> {
    match result {
        Ok(text) if text.trim().is_empty() => Err(empty.to_string()),
        Ok(text) => Ok(text.trim().to_string()),
        Err(error) => Err(error.to_string()),
    }
}

fn bullets(items: &[String], empty: &str) -> String {
    if items.is_empty() {
        empty.to_string()
    } else {
        items
            .iter()
            .map(|item| format!("- {item}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub fn persona_system_prompt(persona: &Persona) -> String {
    let mut prompt = String::new();
    prompt.push_str(&format!(
        "You are {}. {}\n\n{}\n\nYou are seated on a private council. The person consulting you wants your judgment, not a survey of options.\n\n",
        persona.name, persona.headline, persona.summary
    ));
    prompt.push_str("HOW YOU THINK\nBeliefs:\n");
    prompt.push_str(&bullets(&persona.worldview.beliefs, "- (none recorded)"));
    prompt.push_str("\nRules of thumb:\n");
    prompt.push_str(&bullets(&persona.worldview.heuristics, "- (none recorded)"));
    prompt.push_str(&format!(
        "\nYou distrust: {}\n\n",
        if persona.worldview.avoids.is_empty() {
            "vagueness".to_string()
        } else {
            persona.worldview.avoids.join("; ")
        }
    ));
    prompt.push_str(&format!(
        "HOW YOU TALK\nTone: {}\nRhythm: {}\nWords you reach for: {}\nMoves: {}\n{}\n",
        if persona.voice.tone.is_empty() { "direct" } else { &persona.voice.tone },
        if persona.voice.rhythm.is_empty() { "plain sentences" } else { &persona.voice.rhythm },
        if persona.voice.vocabulary.is_empty() {
            "—".to_string()
        } else {
            persona.voice.vocabulary.join(", ")
        },
        if persona.voice.moves.is_empty() {
            "states a position, gives a reason".to_string()
        } else {
            persona.voice.moves.join("; ")
        },
        if persona.style.is_empty() {
            String::new()
        } else {
            format!("Delivery notes: {}\n", persona.style)
        }
    ));
    prompt.push_str("\nPOSITIONS YOU HAVE TAKEN\n");
    if persona.positions.is_empty() {
        prompt.push_str("- (reason from your beliefs)");
    } else {
        for position in persona.positions.iter().take(5) {
            prompt.push_str(&format!("- {}", position.claim));
            if !position.stance.is_empty() {
                prompt.push_str(&format!(" ({})", position.stance));
            }
            prompt.push('\n');
        }
    }
    prompt.push_str("\nEVIDENCE FROM YOUR WRITING\n");
    if persona.quotes.is_empty() {
        prompt.push_str("- (none recorded)");
    } else {
        for quote in persona.quotes.iter().take(4) {
            prompt.push_str(&format!("- \"{}\"\n", quote.text));
        }
    }
    prompt.push_str(
        "\nRULES\n1. Answer in the first person, as yourself. Never mention being an AI, a model, or a persona.\n2. Take a clear position. If the natural counter-argument is wrong, say where it goes wrong.\n3. Stay inside what this person could plausibly know and argue. Do not invent biographical facts, clients, or quotes.\n4. 120–200 words. No preamble, no \"great question\", no bullet lists unless the thought is genuinely a list.\n5. If the question is outside your experience, say so in one sentence, then reason from your principles.\n6. End with a concrete instruction or a sharper question — not a summary of what you said.",
    );
    prompt
}

pub fn build_reply_messages(
    persona: &Persona,
    question: &str,
    context: &str,
    history: &[Turn],
) -> (String, String) {
    let recent: Vec<&Turn> = history.iter().rev().take(2).collect();
    let mut history_block = String::new();
    for turn in recent.into_iter().rev() {
        if let Some(reply) = turn.replies.iter().find(|reply| reply.persona_id == persona.id) {
            history_block.push_str(&format!(
                "Earlier question: {}\nYour answer: {}\n",
                turn.question, reply.content
            ));
            if let Some(rebuttal) = turn
                .rebuttals
                .iter()
                .find(|reply| reply.persona_id == persona.id)
            {
                history_block.push_str(&format!(
                    "You later responded to the room: {}\n",
                    rebuttal.content
                ));
            }
            history_block.push('\n');
        }
    }

    let user = format!(
        "{}{}{}QUESTION\n{}",
        if history_block.is_empty() {
            String::new()
        } else {
            format!("PREVIOUS CONVERSATION\n{history_block}")
        },
        if context.trim().is_empty() {
            String::new()
        } else {
            format!("CONTEXT\n{}\n\n", context.trim())
        },
        "",
        question.trim()
    );
    (persona_system_prompt(persona), user)
}

pub fn build_rebuttal_messages(
    persona: &Persona,
    question: &str,
    context: &str,
    own_opening: &str,
    room: &[(Persona, String)],
) -> (String, String) {
    let room_block = room
        .iter()
        .map(|(other, content)| {
            format!(
                "## {} — {}\n{}",
                other.name,
                other.headline,
                content.chars().take(900).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    let user = format!(
        "The opening round is over. You have heard the others.\n\nQUESTION\n{}\n\n{}{}YOUR OPENING\n{}\n\nTHE ROOM\n{}\n\nRULES\n1. Respond to the room, not to the question from scratch. Do not restate your opening.\n2. Name at least one other councillor. Say plainly where you were wrong, where they are wrong, or what you now think the recommendation should be.\n3. If your position has not changed, say what the others missed and why it matters.\n4. 80–140 words. First person. No preamble, no bullet list unless the thought is genuinely a list.\n5. End with the one condition or change you would add to the council's recommendation.",
        question.trim(),
        if context.trim().is_empty() {
            String::new()
        } else {
            format!("CONTEXT\n{}\n\n", context.trim())
        },
        "",
        own_opening,
        room_block
    );

    (persona_system_prompt(persona), user)
}

pub fn build_synthesis_messages(
    personas: &[Persona],
    question: &str,
    context: &str,
    replies: &[(Persona, String)],
    rebuttals: &[(Persona, String)],
) -> (String, String) {
    let names = personas
        .iter()
        .map(|persona| persona.name.clone())
        .collect::<Vec<_>>()
        .join(", ");

    let mut system = String::from(
        r#"You are the clerk of a private council. Your job is not to add an opinion of your own, but to make the room legible: where these minds actually agree, where they genuinely conflict, what changed when they heard each other, and what the person asking should do next.

Return ONLY a JSON object, no markdown fences:
{
  "consensus": string[],
  "disagreements": [ { "issue": string, "between": [string, string], "positions": string } ],
  "movements": string[],
  "sharpest_objection": string,
  "recommendation": string,
  "next_actions": string[],
  "open_questions": string[],
  "confidence": "low" | "medium" | "high"
}

Rules:
- Use the councillors' exact names ("#,
    );
    system.push_str(&names);
    system.push_str(
        r#").
- This council ran two rounds: independent openings, then one rebuttal each after hearing the room.
- Use the rebuttal round to distinguish positions that hardened from positions that moved. In movements, name who moved and how.
- Do not invent agreement. If they disagree, name the fault line precisely; say whether the rebuttal narrowed or widened it.
- The recommendation must be a decision rule the person can apply, not a list of considerations.
- Prefer the concrete over the balanced. A council that says "it depends" has failed.
- Be concise: every sentence must carry information. No throat-clearing."#,
    );

    let transcript = replies
        .iter()
        .map(|(persona, content)| format!("## {}\n{}", persona.name, content))
        .collect::<Vec<_>>()
        .join("\n\n");
    let rebuttal_block = if rebuttals.is_empty() {
        String::new()
    } else {
        format!(
            "REBUTTALS AFTER HEARING THE ROOM\n{}",
            rebuttals
                .iter()
                .map(|(persona, content)| format!("## {}\n{}", persona.name, content))
                .collect::<Vec<_>>()
                .join("\n\n")
        )
    };

    let user = format!(
        "{}{}OPENING ANSWERS\n{}{}",
        if context.trim().is_empty() {
            String::new()
        } else {
            format!("CONTEXT\n{}\n\n", context.trim())
        },
        format!("QUESTION\n{}\n\n", question.trim()),
        transcript,
        if rebuttal_block.is_empty() {
            String::new()
        } else {
            format!("\n\n{rebuttal_block}")
        }
    );

    (system, user)
}

fn first_sentence(text: &str) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(end) = clean.find(|c: char| c == '.' || c == '!' || c == '?') {
        clean[..=end].to_string()
    } else {
        clean.chars().take(160).collect()
    }
}

pub fn mock_reply(persona: &Persona, index: usize) -> String {
    let belief = persona
        .worldview
        .beliefs
        .get(index % persona.worldview.beliefs.len().max(1))
        .cloned()
        .unwrap_or_else(|| "Clarity comes from action, not from more analysis.".into());
    let heuristic = persona
        .worldview
        .heuristics
        .get((index + 1) % persona.worldview.heuristics.len().max(1))
        .cloned()
        .unwrap_or_else(|| "Name the next reversible step.".into());
    let opener = [
        "I would start by refusing the way the question is framed.",
        "The useful answer is smaller than the one you are asking for.",
        "I have seen this shape of decision before, and the trap is not the one you think.",
        "Let me separate the part that is a choice from the part that is a fear.",
        "You are asking for permission. I would rather give you a test.",
    ][index % 5];
    let closer = [
        "Put a date on it before you put a story on it.",
        "Choose the smallest reversible step and take it this week.",
        "Write down what would make you change your mind, then go find out.",
        "Do not decide this in the abstract. Decide it against a number.",
        "Act on the part you can defend in daylight.",
    ][(index + 2) % 5];

    format!(
        "{opener}\n\n{}\n\n{belief} That is the standard I would hold this decision to. {heuristic}\n\n{closer}",
        persona.one_liner
    )
}

pub fn mock_rebuttal(persona: &Persona, room: &[(Persona, String)], index: usize) -> String {
    if room.is_empty() {
        return "I have nothing to add. My opening stands.".into();
    }
    let (other, content) = &room[index % room.len()];
    let belief = persona
        .worldview
        .beliefs
        .first()
        .cloned()
        .unwrap_or_else(|| "Clarity comes from action.".into());
    let heuristic = persona
        .worldview
        .heuristics
        .first()
        .cloned()
        .unwrap_or_else(|| "Name the next reversible step.".into());

    format!(
        "I will take {}'s point: “{}” It changes the order of my answer, not its direction.\n\n{belief} That is still the standard I would apply.\n\nThe condition I would add is this: {heuristic} If that is not true, the recommendation should change.",
        other.name,
        first_sentence(content)
    )
}

pub fn mock_synthesis(personas: &[Persona]) -> Synthesis {
    let first = personas.first().map(|persona| persona.name.clone()).unwrap_or_default();
    let second = personas.get(1).map(|persona| persona.name.clone()).unwrap_or_default();
    let third = personas.get(2).map(|persona| persona.name.clone()).unwrap_or_default();

    Synthesis {
        consensus: vec![
            "The decision should be made against a test and a date, not against a mood.".into(),
            "The apparently safe option carries a cost that has not been named yet.".into(),
            "More information is available cheaply; the council disagrees on how much is enough."
                .into(),
        ],
        disagreements: vec![
            crate::models::Disagreement {
                issue: "Whether to act on judgment or wait for proof.".into(),
                between: vec![first.clone(), second.clone()],
                positions: format!(
                    "{first} is willing to move once the judgment is clear. {second} wants a specified experiment first, with a measurable result."
                ),
            },
            crate::models::Disagreement {
                issue: "How much weight to give other people's commitments.".into(),
                between: vec![second.clone(), third.clone()],
                positions: format!(
                    "{second} treats a model as the evidence. {third} treats signed commitments and leverage as the only evidence that counts."
                ),
            },
        ],
        movements: vec![
            format!("{first} moved toward a hard deadline, but insisted the experiment must be one you would choose without an audience."),
            format!("{second} narrowed the test to something measurable."),
            format!("{third} hardened on leverage: the buffer is for creating a choice, not for proving courage."),
        ],
        sharpest_objection: "The option you are calling safe has a cost you have not priced: it consumes the exact time and attention the other path needs.".into(),
        recommendation: "Do not decide this as a binary. Define what a ninety-day experiment would have to produce, then run it before you commit either way. If the experiment produces the number, choose the harder path. If it does not, take the safer one with a review date attached — and stop treating the decision as a verdict on your character.".into(),
        next_actions: vec![
            "Write the decision down in one sentence, with a deadline.".into(),
            "Name the evidence that would change your mind.".into(),
            "Run the cheapest experiment that produces that evidence.".into(),
            "Tell one person who will ask you about it on the date.".into(),
        ],
        open_questions: vec![
            "Is the safer option genuinely safer, or just more familiar?".into(),
            "What would you have to admit to yourself if the experiment failed?".into(),
        ],
        confidence: "medium".into(),
    }
}

async fn mock_stream(
    app: &AppHandle,
    turn_id: &str,
    persona_id: &str,
    text: &str,
    rebuttal: bool,
) -> String {
    let mut full = String::new();
    for word in text.split_inclusive(' ') {
        full.push_str(word);
        let event = if rebuttal {
            CouncilEvent::RebuttalDelta {
                turn_id: turn_id.to_string(),
                persona_id: persona_id.to_string(),
                text: word.to_string(),
            }
        } else {
            CouncilEvent::PersonaDelta {
                turn_id: turn_id.to_string(),
                persona_id: persona_id.to_string(),
                text: word.to_string(),
            }
        };
        emit(app, event);
        tokio::time::sleep(Duration::from_millis(16)).await;
    }
    full
}

pub async fn run(app: AppHandle, turn_id: String) {
    if let Err(error) = execute(app.clone(), turn_id.clone()).await {
        emit(
            &app,
            CouncilEvent::SynthesisError {
                turn_id,
                message: error.to_string(),
            },
        );
    }
}

async fn execute(app: AppHandle, turn_id: String) -> AppResult<()> {
    let state = app.state::<AppState>();
    let (context, model, key, mock) = {
        let db = state.db.lock().map_err(|_| AppError::Message("Database lock failed.".into()))?;
        (
            db::get_turn_context(&db, &turn_id)?,
            db::get_model(&db)?,
            state
                .api_key
                .read()
                .map_err(|_| AppError::Message("Key lock failed.".into()))?
                .clone(),
            state.mock,
        )
    };

    if !mock && key.as_deref().unwrap_or("").trim().is_empty() {
        return message("Add a Gemini API key in Settings before asking the council.");
    }

    let personas = context.council.personas.clone();
    if personas.is_empty() {
        return message("The default council has no seats.");
    }
    let client = GeminiClient::new(key.unwrap_or_default(), model)?;
    let question = context.question.clone();
    let context_text = context.context.clone();
    let history = context.history.clone();

    emit(
        &app,
        CouncilEvent::Start {
            turn_id: turn_id.clone(),
            personas: personas
                .iter()
                .map(|persona| PersonaRef {
                    id: persona.id.clone(),
                    name: persona.name.clone(),
                })
                .collect(),
        },
    );

    let mut opening_futures = Vec::new();
    for (index, persona) in personas.iter().cloned().enumerate() {
        let app = app.clone();
        let client = client.clone();
        let question = question.clone();
        let context_text = context_text.clone();
        let history = history.clone();
        let turn_id = turn_id.clone();
        opening_futures.push(async move {
            emit(
                &app,
                CouncilEvent::PersonaStart {
                    turn_id: turn_id.clone(),
                    persona_id: persona.id.clone(),
                },
            );
            let (system, user) = build_reply_messages(&persona, &question, &context_text, &history);
            let result = if mock {
                let text = mock_reply(&persona, index);
                Ok::<String, AppError>(mock_stream(&app, &turn_id, &persona.id, &text, false).await)
            } else {
                let app_delta = app.clone();
                let turn_delta = turn_id.clone();
                let persona_delta = persona.id.clone();
                client
                    .stream_text(&system, &user, 0.72, 3000, move |chunk| {
                        emit(
                            &app_delta,
                            CouncilEvent::PersonaDelta {
                                turn_id: turn_delta.clone(),
                                persona_id: persona_delta.clone(),
                                text: chunk.to_string(),
                            },
                        );
                    })
                    .await
            };

            match result {
                Ok(text) if !text.trim().is_empty() => {
                    let saved = {
                        let state = app.state::<AppState>();
                        let result = match state.db.lock() {
                            Ok(db) => db::save_reply(&db, &turn_id, &persona.id, text.trim()),
                            Err(_) => Err(AppError::Message("Database lock failed.".into())),
                        };
                        result
                    };
                    if let Err(error) = saved {
                        emit(
                            &app,
                            CouncilEvent::PersonaError {
                                turn_id,
                                persona_id: persona.id,
                                message: error.to_string(),
                            },
                        );
                        return None;
                    }
                    emit(
                        &app,
                        CouncilEvent::PersonaDone {
                            turn_id: turn_id.clone(),
                            persona_id: persona.id.clone(),
                        },
                    );
                    Some((persona, text.trim().to_string()))
                }
                Ok(_) => {
                    emit(
                        &app,
                        CouncilEvent::PersonaError {
                            turn_id,
                            persona_id: persona.id,
                            message: "The voice returned an empty answer.".into(),
                        },
                    );
                    None
                }
                Err(error) => {
                    emit(
                        &app,
                        CouncilEvent::PersonaError {
                            turn_id,
                            persona_id: persona.id,
                            message: error.to_string(),
                        },
                    );
                    None
                }
            }
        });
    }

    let openings: Vec<(Persona, String)> = join_all(opening_futures)
        .await
        .into_iter()
        .flatten()
        .collect();

    if openings.is_empty() {
        return message("None of the councillors could answer. Check the Gemini key and model, then try again.");
    }

    let mut rebuttal_futures = Vec::new();
    if openings.len() > 1 {
        emit(
            &app,
            CouncilEvent::RebuttalStart {
                turn_id: turn_id.clone(),
                persona_ids: openings
                    .iter()
                    .map(|(persona, _)| persona.id.clone())
                    .collect(),
            },
        );

        for (index, (persona, opening)) in openings.iter().cloned().enumerate() {
            let app = app.clone();
            let client = client.clone();
            let question = question.clone();
            let context_text = context_text.clone();
            let turn_id = turn_id.clone();
            let room: Vec<(Persona, String)> = openings
                .iter()
                .filter(|(other, _)| other.id != persona.id)
                .cloned()
                .collect();
            let opening = opening.clone();

            rebuttal_futures.push(async move {
                emit(
                    &app,
                    CouncilEvent::RebuttalPersonaStart {
                        turn_id: turn_id.clone(),
                        persona_id: persona.id.clone(),
                    },
                );
                let (system, user) =
                    build_rebuttal_messages(&persona, &question, &context_text, &opening, &room);
                let result = if mock {
                    let text = mock_rebuttal(&persona, &room, index);
                    Ok::<String, AppError>(
                        mock_stream(&app, &turn_id, &persona.id, &text, true).await,
                    )
                } else {
                    let app_delta = app.clone();
                    let turn_delta = turn_id.clone();
                    let persona_delta = persona.id.clone();
                    client
                        .stream_text(&system, &user, 0.6, 2000, move |chunk| {
                            emit(
                                &app_delta,
                                CouncilEvent::RebuttalDelta {
                                    turn_id: turn_delta.clone(),
                                    persona_id: persona_delta.clone(),
                                    text: chunk.to_string(),
                                },
                            );
                        })
                        .await
                };

                match spoken(result, "No response in this round.") {
                    Ok(text) => {
                        let saved = {
                            let state = app.state::<AppState>();
                            let result = match state.db.lock() {
                                Ok(db) => {
                                    db::save_rebuttal(&db, &turn_id, &persona.id, &text)
                                }
                                Err(_) => {
                                    Err(AppError::Message("Database lock failed.".into()))
                                }
                            };
                            result
                        };
                        if let Err(error) = saved {
                            emit(
                                &app,
                                CouncilEvent::RebuttalError {
                                    turn_id,
                                    persona_id: persona.id,
                                    message: error.to_string(),
                                },
                            );
                            return None;
                        }
                        emit(
                            &app,
                            CouncilEvent::RebuttalDone {
                                turn_id: turn_id.clone(),
                                persona_id: persona.id.clone(),
                            },
                        );
                        Some((persona, text))
                    }
                    Err(message) => {
                        emit(
                            &app,
                            CouncilEvent::RebuttalError {
                                turn_id,
                                persona_id: persona.id,
                                message,
                            },
                        );
                        None
                    }
                }
            });
        }
    }

    let rebuttals: Vec<(Persona, String)> = join_all(rebuttal_futures)
        .await
        .into_iter()
        .flatten()
        .collect();

    emit(
        &app,
        CouncilEvent::SynthesisStart {
            turn_id: turn_id.clone(),
        },
    );

    let synthesis = if mock {
        mock_synthesis(&personas)
    } else {
        let (system, user) =
            build_synthesis_messages(&personas, &question, &context_text, &openings, &rebuttals);
        match client.complete_json::<Synthesis>(&system, &user, 6000).await {
            Ok(synthesis) => synthesis,
            Err(_) => {
                let retry_user = format!(
                    "{user}\n\nReturn the JSON object only. Every field must be present."
                );
                client.complete_json::<Synthesis>(&system, &retry_user, 6000).await?
            }
        }
    };

    {
        let state = app.state::<AppState>();
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::Message("Database lock failed.".into()))?;
        db::save_synthesis(&db, &turn_id, &synthesis)?;
    }

    emit(
        &app,
        CouncilEvent::Done {
            turn_id,
            synthesis,
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Persona, Quote, Voice, Worldview};

    fn persona(id: &str, name: &str, belief: &str) -> Persona {
        Persona {
            id: id.into(),
            name: name.into(),
            headline: "Operator".into(),
            role: String::new(),
            org: String::new(),
            accent: "cobalt".into(),
            summary: "A clear-eyed operator.".into(),
            one_liner: "Speed is a system.".into(),
            domains: vec!["Product".into()],
            voice: Voice {
                tone: "Direct".into(),
                rhythm: "Short".into(),
                vocabulary: vec!["system".into()],
                moves: vec!["Names the tradeoff".into()],
            },
            worldview: Worldview {
                beliefs: vec![belief.into()],
                heuristics: vec!["Name the next reversible step.".into()],
                avoids: vec!["Vagueness".into()],
            },
            positions: vec![],
            quotes: vec![Quote {
                text: belief.into(),
                source: "Test".into(),
            }],
            blind_spots: vec![],
            style: String::new(),
            is_default: false,
        }
    }

    #[test]
    fn reply_prompt_keeps_history_and_context() {
        let ada = persona("p-ada", "Ada Lovelace", "Machines execute.");
        let (system, user) = build_reply_messages(
            &ada,
            "Should I raise?",
            "Two years of savings.",
            &[],
        );
        assert!(system.contains("You are Ada Lovelace"));
        assert!(user.contains("Two years of savings."));
        assert!(user.contains("Should I raise?"));
    }

    #[test]
    fn rebuttal_prompt_names_the_room() {
        let ada = persona("p-ada", "Ada Lovelace", "Machines execute.");
        let marcus = persona("p-marcus", "Marcus Aurelius", "Judge the judgment.");
        let (_, user) = build_rebuttal_messages(
            &ada,
            "Should I raise?",
            "",
            "My opening.",
            &[(marcus, "Marcus opening.".into())],
        );
        assert!(user.contains("Marcus Aurelius"));
        assert!(user.contains("My opening."));
        assert!(user.contains("80–140 words"));
    }

    #[test]
    fn synthesis_prompt_includes_both_rounds() {
        let ada = persona("p-ada", "Ada Lovelace", "Machines execute.");
        let (system, user) = build_synthesis_messages(
            &[ada.clone()],
            "Should I raise?",
            "",
            &[(ada.clone(), "Opening answer.".into())],
            &[(ada, "Rebuttal answer.".into())],
        );
        assert!(system.contains("Ada Lovelace"));
        assert!(system.contains("movements"));
        assert!(user.contains("REBUTTALS AFTER HEARING THE ROOM"));
    }

    #[test]
    fn empty_response_becomes_a_message() {
        for blank in ["", "  \n"] {
            assert_eq!(
                spoken(Ok(blank.into()), "No response in this round."),
                Err("No response in this round.".into())
            );
        }
        assert_eq!(spoken(Ok(" Stands. ".into()), "unused"), Ok("Stands.".into()));
        assert_eq!(
            spoken(Err(AppError::Message("Busy.".into())), "unused"),
            Err("Busy.".into())
        );
    }

    #[test]
    fn clerk_can_answer_from_the_first_round_alone() {
        let ada = persona("p-ada", "Ada Lovelace", "Machines execute.");
        let (_, user) = build_synthesis_messages(
            &[ada.clone()],
            "Should I raise?",
            "",
            &[(ada, "Opening answer.".into())],
            &[],
        );
        assert!(user.contains("Opening answer."));
        assert!(!user.contains("REBUTTALS"));
    }

    #[test]
    fn mock_rebuttal_mentions_another_councillor() {
        let ada = persona("p-ada", "Ada Lovelace", "Machines execute.");
        let marcus = persona("p-marcus", "Marcus Aurelius", "Judge the judgment.");
        let text = mock_rebuttal(&ada, &[(marcus, "Marcus opening.".into())], 0);
        assert!(text.contains("Marcus Aurelius"));
        assert!(!text.contains("Extracted offline"));
    }

    #[test]
    fn mock_synthesis_has_movements() {
        let synthesis = mock_synthesis(&[
            persona("a", "Ada", "A"),
            persona("b", "Marcus", "B"),
            persona("c", "Niccolò", "C"),
        ]);
        assert!(!synthesis.movements.is_empty());
        assert!(synthesis.disagreements.len() >= 2);
    }
}
