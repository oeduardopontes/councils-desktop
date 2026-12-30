//! The only way the council talks to a model. To add a provider, add a version here.

use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::db::DEFAULT_MODEL;
use crate::deepseek::DeepSeek;
use crate::error::{AppError, AppResult};

pub struct Ask<'a> {
    pub system: &'a str,
    pub user: &'a str,
    pub temperature: f32,
    pub max_tokens: u32,
}

#[derive(Clone)]
pub enum Model {
    DeepSeek(DeepSeek),
    /// Says what the caller supplies. Debug builds only, and needs no key.
    Mock,
}

pub fn mock_enabled() -> bool {
    cfg!(debug_assertions) && std::env::var("COUNCILS_MOCK").ok().as_deref() == Some("1")
}

impl Model {
    pub fn new(mock: bool, api_key: String, model: String) -> AppResult<Self> {
        Ok(if mock {
            Self::Mock
        } else {
            Self::DeepSeek(DeepSeek::new(api_key, model)?)
        })
    }

    pub async fn list_models(&self) -> AppResult<Vec<String>> {
        match self {
            Self::DeepSeek(client) => client.list_models().await,
            Self::Mock => Ok(vec![DEFAULT_MODEL.to_string()]),
        }
    }

    /// Listing models is free, so it doubles as a check that the key works.
    pub async fn check_key(&self) -> AppResult<()> {
        self.list_models().await.map(|_| ())
    }

    /// An answer in plain text, passed on piece by piece as it is written.
    pub async fn speak<F>(
        &self,
        ask: &Ask<'_>,
        mock: impl FnOnce() -> String,
        mut on_delta: F,
    ) -> AppResult<String>
    where
        F: FnMut(&str) + Send,
    {
        match self {
            Self::DeepSeek(client) => client.stream(ask, on_delta).await,
            Self::Mock => {
                let text = mock();
                for word in text.split_inclusive(' ') {
                    on_delta(word);
                    tokio::time::sleep(Duration::from_millis(16)).await;
                }
                Ok(text)
            }
        }
    }

    /// A structured answer. If it can't be read or fails the check, asks once more.
    pub async fn structured<T: DeserializeOwned>(
        &self,
        ask: &Ask<'_>,
        mock: impl FnOnce() -> T,
        is_usable: impl Fn(&T) -> bool,
    ) -> AppResult<T> {
        let client = match self {
            Self::DeepSeek(client) => client,
            Self::Mock => return Ok(mock()),
        };
        let read = |text: String| parse_json_text(&text, &is_usable);

        if let Ok(value) = read(client.json_text(ask).await?) {
            return Ok(value);
        }
        let user = format!(
            "{}\n\nReturn the JSON object only. Every field must be present.",
            ask.user
        );
        read(client.json_text(&Ask { user: &user, ..*ask }).await?)
    }
}

fn parse_json_text<T: DeserializeOwned>(
    text: &str,
    is_usable: impl Fn(&T) -> bool,
) -> AppResult<T> {
    let json = match (text.find('{'), text.rfind('}')) {
        (Some(start), Some(end)) if start < end => &text[start..=end],
        _ => return Err(AppError::Message("The clerk's answer came back blank.".into())),
    };
    let value = serde_json::from_str(json).map_err(|error| {
        AppError::Message(format!("The clerk's answer could not be read: {error}."))
    })?;
    if !is_usable(&value) {
        return Err(AppError::Message("The clerk's answer was incomplete.".into()));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deepseek::tests::{ask, client};
    use crate::models::Synthesis;

    const GOOD: &str = r#"{"recommendation":"Raise.","confidence":"high"}"#;

    fn reply(content: &str) -> (u16, String) {
        let body = serde_json::json!({
            "choices": [{ "message": { "content": content }, "finish_reason": "stop" }]
        });
        (200, body.to_string())
    }

    async fn clerk(replies: Vec<(u16, String)>) -> (AppResult<Synthesis>, usize) {
        let (client, seen) = client(replies).await;
        let result = Model::DeepSeek(client)
            .structured(&ask(), || unreachable!(), Synthesis::is_usable)
            .await;
        let requests = seen.lock().unwrap().len();
        (result, requests)
    }

    #[tokio::test]
    async fn asks_the_clerk_once_more_when_the_answer_is_unusable() {
        let cut_off = &GOOD[..20];
        let wrong_type = r#"{"recommendation":["Raise."]}"#;
        for bad in ["   ", "{}", "Sorry, no.", cut_off, wrong_type] {
            let (result, requests) = clerk(vec![reply(bad), reply(GOOD)]).await;
            assert_eq!(result.unwrap().recommendation, "Raise.", "{bad}");
            assert_eq!(requests, 2);

            let (result, requests) = clerk(vec![reply(bad), reply(bad), reply(GOOD)]).await;
            assert!(result.unwrap_err().to_string().starts_with("The clerk's answer"));
            assert_eq!(requests, 2);
        }
    }

    #[tokio::test]
    async fn a_good_answer_is_used_the_first_time() {
        let (result, requests) = clerk(vec![reply(&format!("```json\n{GOOD}\n```"))]).await;
        assert_eq!(result.unwrap().confidence, "high");
        assert_eq!(requests, 1);
    }

    #[tokio::test]
    async fn a_rejected_key_is_not_asked_again() {
        let (result, requests) = clerk(vec![(401, "{}".into()), reply(GOOD)]).await;
        assert!(result.unwrap_err().to_string().contains("rejected this API key"));
        assert_eq!(requests, 1);
    }

    #[tokio::test]
    async fn the_mock_needs_no_key() {
        let model = Model::new(true, String::new(), String::new()).unwrap();
        let mut heard = String::new();
        let said = model.speak(&ask(), || "One two.".into(), |text| heard.push_str(text)).await;
        assert_eq!(said.unwrap(), "One two.");
        assert_eq!(heard, "One two.");
        model.check_key().await.unwrap();
    }
}
