use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::error::{message, AppError, AppResult};

const BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const KEY_HEADER: &str = "x-goog-api-key";
const RETRYABLE_STATUS: [u16; 5] = [429, 500, 502, 503, 504];

fn retry_delay(attempt: u32) -> Duration {
    // 0.8s, 1.6s, plus jitter so parallel councillors do not retry in lockstep.
    let jitter = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.subsec_millis() as u64 % 400)
        .unwrap_or(0);
    Duration::from_millis(800 * 2u64.pow(attempt) + jitter)
}

#[derive(Clone)]
pub struct GeminiClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

impl GeminiClient {
    pub fn new(api_key: String, model: String) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .build()?;
        Ok(Self {
            http,
            api_key,
            model,
        })
    }

    pub async fn list_models(api_key: &str) -> AppResult<Vec<String>> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
        let response = http
            .get(format!("{BASE}/models?pageSize=200"))
            .header(KEY_HEADER, api_key)
            .send()
            .await?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(api_error(status, &body));
        }
        let value: Value = response.json().await?;
        let mut models = Vec::new();
        if let Some(items) = value.get("models").and_then(Value::as_array) {
            for item in items {
                let supports_generate = item
                    .get("supportedGenerationMethods")
                    .and_then(Value::as_array)
                    .map(|methods| methods.iter().any(|method| method.as_str() == Some("generateContent")))
                    .unwrap_or(false);
                if !supports_generate {
                    continue;
                }
                if let Some(name) = item.get("name").and_then(Value::as_str) {
                    models.push(name.trim_start_matches("models/").to_string());
                }
            }
        }
        models.sort();
        models.dedup();
        if models.is_empty() {
            return message("Gemini did not report any text models for this key.");
        }
        Ok(models)
    }

    pub async fn test_key(api_key: &str) -> AppResult<()> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
        let response = http
            .get(format!("{BASE}/models?pageSize=1"))
            .header(KEY_HEADER, api_key)
            .send()
            .await?;
        if response.status().is_success() {
            return Ok(());
        }
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        Err(api_error(status, &body))
    }

    pub async fn stream_text<F>(
        &self,
        system: &str,
        user: &str,
        temperature: f32,
        max_tokens: u32,
        mut on_delta: F,
    ) -> AppResult<String>
    where
        F: FnMut(&str) + Send,
    {
        let body = json!({
            "systemInstruction": { "parts": [{ "text": system }] },
            "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            "generationConfig": self.generation_config(temperature, max_tokens, false)
        });

        let url = format!(
            "{BASE}/models/{}:streamGenerateContent?alt=sse",
            self.model
        );
        let mut attempt = 0;
        let response = loop {
            match self
                .http
                .post(&url)
                .header(KEY_HEADER, &self.api_key)
                .json(&body)
                .send()
                .await
            {
                Ok(response) if response.status().is_success() => break response,
                Ok(response) => {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    if RETRYABLE_STATUS.contains(&status.as_u16()) && attempt < 2 {
                        tokio::time::sleep(retry_delay(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(api_error(status, &text));
                }
                Err(error) => {
                    if attempt < 2 {
                        tokio::time::sleep(retry_delay(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(error.into());
                }
            }
        };

        let mut stream = response.bytes_stream();
        let mut buffer: Vec<u8> = Vec::new();
        let mut full = String::new();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            buffer.extend_from_slice(&chunk);

            while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
                let line_bytes: Vec<u8> = buffer.drain(..=position).collect();
                let line = String::from_utf8_lossy(&line_bytes);
                let line = line.trim_end_matches(|c| c == '\r' || c == '\n');
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim_start();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }
                let value: Value = serde_json::from_str(data)?;
                if let Some(error) = stream_error(&value) {
                    return Err(error);
                }
                if let Some(text) = stream_text_part(&value) {
                    if !text.is_empty() {
                        full.push_str(&text);
                        on_delta(&text);
                    }
                }
            }
        }

        if full.trim().is_empty() {
            return message(
                "Gemini returned no text. The model may have spent its output budget thinking; try again or choose another model.",
            );
        }
        Ok(full)
    }

    fn generation_config(&self, temperature: f32, max_tokens: u32, json_mode: bool) -> Value {
        let mut config = json!({
            "temperature": temperature,
            "maxOutputTokens": max_tokens
        });
        if json_mode {
            config["responseMimeType"] = Value::String("application/json".into());
        }
        // Gemini 3.x and 4.x think by default, and thinking tokens count against
        // maxOutputTokens. We leave thinking at the model default and keep the
        // output budgets generous enough for the reasoning plus the answer.
        config
    }

    pub async fn complete_json<T: DeserializeOwned>(
        &self,
        system: &str,
        user: &str,
        max_tokens: u32,
    ) -> AppResult<T> {
        let body = json!({
            "systemInstruction": { "parts": [{ "text": system }] },
            "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            "generationConfig": self.generation_config(0.2, max_tokens, true)
        });

        let url = format!("{BASE}/models/{}:generateContent", self.model);
        let mut attempt = 0;
        let response = loop {
            match self
                .http
                .post(&url)
                .header(KEY_HEADER, &self.api_key)
                .json(&body)
                .send()
                .await
            {
                Ok(response) if response.status().is_success() => break response,
                Ok(response) => {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    if RETRYABLE_STATUS.contains(&status.as_u16()) && attempt < 2 {
                        tokio::time::sleep(retry_delay(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(api_error(status, &text));
                }
                Err(error) => {
                    if attempt < 2 {
                        tokio::time::sleep(retry_delay(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(error.into());
                }
            }
        };

        let value: Value = response.json().await?;
        if let Some(error) = stream_error(&value) {
            return Err(error);
        }
        let text = stream_text_part(&value)
            .ok_or_else(|| AppError::Message("Gemini returned no synthesis.".into()))?;
        parse_json_text(&text)
    }
}

fn parse_json_text<T: DeserializeOwned>(text: &str) -> AppResult<T> {
    let mut clean = text.trim().to_string();
    if let Some(fence) = clean.find("```") {
        clean = clean[fence + 3..].trim_start_matches("json").trim().to_string();
        if let Some(end) = clean.rfind("```") {
            clean.truncate(end);
        }
    }
    let start = clean.find('{');
    let end = clean.rfind('}');
    if let (Some(start), Some(end)) = (start, end) {
        clean = clean[start..=end].to_string();
    }
    serde_json::from_str(&clean).map_err(|error| {
        AppError::Message(format!(
            "The clerk's JSON could not be read: {error}. Response began: {}",
            clean.chars().take(180).collect::<String>()
        ))
    })
}

fn stream_text_part(value: &Value) -> Option<String> {
    let parts = value
        .get("candidates")?
        .as_array()?
        .first()?
        .get("content")?
        .get("parts")?
        .as_array()?;
    let mut text = String::new();
    for part in parts {
        if let Some(chunk) = part.get("text").and_then(Value::as_str) {
            text.push_str(chunk);
        }
    }
    Some(text)
}

fn stream_error(value: &Value) -> Option<AppError> {
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Gemini returned an error.");
        return Some(AppError::Message(message.to_string()));
    }
    if let Some(reason) = value
        .get("promptFeedback")
        .and_then(|feedback| feedback.get("blockReason"))
        .and_then(Value::as_str)
    {
        return Some(AppError::Message(format!(
            "Gemini blocked this request ({reason})."
        )));
    }
    if let Some(reason) = value
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|candidates| candidates.first())
        .and_then(|candidate| candidate.get("finishReason"))
        .and_then(Value::as_str)
    {
        if reason != "STOP" {
            match reason {
                // The text we already have is still usable; the caller can show a
                // partial answer rather than replacing it with an error card.
                "MAX_TOKENS" => return None,
                "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" => {
                    return Some(AppError::Message(format!(
                        "Gemini stopped the response ({reason})."
                    )));
                }
                _ => return Some(AppError::Message(format!("Gemini stopped early ({reason})."))),
            }
        }
    }
    None
}

fn api_error(status: reqwest::StatusCode, body: &str) -> AppError {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.chars().take(240).collect());

    match status.as_u16() {
        400 | 401 | 403 => AppError::Message(
            "Gemini rejected this API key. Check it in Settings and try again.".into(),
        ),
        404 => AppError::Message(
            "That Gemini model is not available for this key. Choose another model in Settings."
                .into(),
        ),
        429 => AppError::Message(
            "Gemini's rate limit was reached. The app retried; wait a minute, or choose a less busy Flash model in Settings.".into(),
        ),
        503 => AppError::Message(
            "Gemini is busy right now. The app retried; try again in a moment, or choose another Flash model in Settings.".into(),
        ),
        _ => AppError::Message(format!("Gemini error ({status}): {detail}")),
    }
}

pub fn mock_enabled() -> bool {
    cfg!(debug_assertions) && std::env::var("COUNCILS_MOCK").ok().as_deref() == Some("1")
}
