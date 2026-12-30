use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::error::{message, AppError, AppResult};
use crate::model::Ask;

const BASE: &str = "https://api.deepseek.com";
const RETRYABLE_STATUS: [u16; 5] = [429, 500, 502, 503, 504];
const MAX_RETRIES: u32 = 3;

#[derive(Clone)]
pub struct DeepSeek {
    http: reqwest::Client,
    base: String,
    api_key: String,
    model: String,
    retry_base: Duration,
}

impl DeepSeek {
    pub fn new(api_key: String, model: String) -> AppResult<Self> {
        // A queued request is kept open with keep-alive messages for up to ten minutes,
        // so time out on silence rather than on a short total.
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(90))
            .timeout(Duration::from_secs(660))
            .build()?;
        Ok(Self {
            http,
            base: BASE.into(),
            api_key,
            model,
            retry_base: Duration::from_millis(800),
        })
    }

    pub async fn list_models(&self) -> AppResult<Vec<String>> {
        let request = self
            .http
            .get(format!("{}/models", self.base))
            .timeout(Duration::from_secs(30));
        let value: Value = self.send(request).await?.json().await?;
        let mut models: Vec<String> = value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["id"].as_str().map(str::to_string))
            .collect();
        models.sort();
        models.dedup();
        if models.is_empty() {
            return message("DeepSeek did not report any models for this key.");
        }
        Ok(models)
    }

    /// Streams an answer, passing on each piece of text as it arrives.
    pub async fn stream<F>(&self, ask: &Ask<'_>, mut on_delta: F) -> AppResult<String>
    where
        F: FnMut(&str) + Send,
    {
        let mut body = self.body(ask);
        body["stream"] = true.into();
        let response = self.send(self.chat(&body)).await?;

        let mut stream = response.bytes_stream();
        let mut buffer: Vec<u8> = Vec::new();
        let mut full = String::new();
        let mut finished = false;

        while let Some(chunk) = stream.next().await {
            buffer.extend_from_slice(&chunk?);
            while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = buffer.drain(..=position).collect();
                let line = String::from_utf8_lossy(&line);
                // Anything else is a blank line or a ": keep-alive" comment.
                let Some(data) = line.trim_end().strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim_start();
                if data.is_empty() {
                    continue;
                }
                if data == "[DONE]" {
                    finished = true;
                    continue;
                }
                let value: Value = serde_json::from_str(data)?;
                let choice = check_choice(&value)?;
                finished |= choice["finish_reason"].is_string();
                if let Some(text) = choice["delta"]["content"].as_str() {
                    if !text.is_empty() {
                        full.push_str(text);
                        on_delta(text);
                    }
                }
            }
        }

        if !finished {
            return message("DeepSeek closed the connection before the answer was finished.");
        }
        if full.trim().is_empty() {
            return message("DeepSeek returned no text.");
        }
        Ok(full)
    }

    /// Returns the text of a JSON answer. It can be blank or cut off, so callers must check it.
    pub async fn json_text(&self, ask: &Ask<'_>) -> AppResult<String> {
        let mut body = self.body(ask);
        body["response_format"] = json!({ "type": "json_object" });
        let value: Value = self.send(self.chat(&body)).await?.json().await?;
        let choice = check_choice(&value)?;
        Ok(choice["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_string())
    }

    fn chat(&self, body: &Value) -> reqwest::RequestBuilder {
        self.http
            .post(format!("{}/chat/completions", self.base))
            .json(body)
    }

    fn body(&self, ask: &Ask<'_>) -> Value {
        json!({
            "model": self.model,
            "messages": [
                { "role": "system", "content": ask.system },
                { "role": "user", "content": ask.user }
            ],
            "temperature": ask.temperature,
            "max_tokens": ask.max_tokens,
            // On by default, and it makes DeepSeek ignore the temperature.
            "thinking": { "type": "disabled" }
        })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> AppResult<reqwest::Response> {
        let request = request.bearer_auth(&self.api_key);
        let mut attempt = 0;
        loop {
            let this_try = request
                .try_clone()
                .ok_or_else(|| AppError::Message("The request could not be prepared.".into()))?;
            let error = match this_try.send().await {
                Ok(response) if response.status().is_success() => return Ok(response),
                Ok(response) => {
                    let status = response.status().as_u16();
                    let text = response.text().await.unwrap_or_default();
                    let error = api_error(status, &text);
                    if !RETRYABLE_STATUS.contains(&status) {
                        return Err(error);
                    }
                    error
                }
                Err(error) => error.into(),
            };
            if attempt == MAX_RETRIES {
                return Err(error);
            }
            tokio::time::sleep(self.retry_delay(attempt)).await;
            attempt += 1;
        }
    }

    fn retry_delay(&self, attempt: u32) -> Duration {
        // Doubles each time, plus jitter so parallel councillors do not retry in lockstep.
        let jitter = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.subsec_millis() % 400)
            .unwrap_or(0);
        self.retry_base * 2u32.pow(attempt) + self.retry_base * jitter / 800
    }
}

/// The first choice of a response, or the reason it can't be used.
fn check_choice(value: &Value) -> AppResult<&Value> {
    if let Some(error) = value.get("error").filter(|error| !error.is_null()) {
        return message(format!(
            "DeepSeek error: {}",
            error["message"].as_str().unwrap_or("no details given")
        ));
    }
    let choice = &value["choices"][0];
    match choice["finish_reason"].as_str() {
        // "length" means the answer was cut off. What arrived is still worth showing.
        None | Some("stop") | Some("length") => Ok(choice),
        Some("content_filter") => message("DeepSeek's content filter stopped this answer."),
        Some(reason) => message(format!("DeepSeek stopped early ({reason}).")),
    }
}

fn api_error(status: u16, body: &str) -> AppError {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.chars().take(240).collect());

    AppError::Message(match status {
        401 => "DeepSeek rejected this API key. Check it in Settings and try again.".into(),
        402 => "Your DeepSeek balance is empty. Add balance to your DeepSeek account, then try again."
            .into(),
        429 => "DeepSeek's rate limit was reached. The app tried again several times. Wait a minute, then retry."
            .into(),
        500 | 502 | 503 | 504 => {
            "DeepSeek is busy right now. The app tried again several times. Retry in a moment."
                .into()
        }
        _ => format!("DeepSeek error ({status}): {detail}"),
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // Recorded from the real API, with ids removed.
    const STREAM: &str = include_str!("../tests/fixtures/deepseek/stream.txt");
    const JSON: &str = include_str!("../tests/fixtures/deepseek/json.json");
    const MODELS: &str = include_str!("../tests/fixtures/deepseek/models.json");
    const REJECTED_KEY: &str = include_str!("../tests/fixtures/deepseek/rejected_key.json");
    const UNKNOWN_MODEL: &str = include_str!("../tests/fixtures/deepseek/unknown_model.json");

    /// A local server that gives one canned response per request, and keeps the requests.
    pub async fn client(replies: Vec<(u16, String)>) -> (DeepSeek, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = DeepSeek::new("test-key".into(), "deepseek-flash".into()).unwrap();
        client.base = format!("http://{}", listener.local_addr().unwrap());
        client.retry_base = Duration::from_millis(1);

        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            for (status, body) in replies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut part = [0u8; 4096];
                loop {
                    let size = socket.read(&mut part).await.unwrap();
                    request.extend_from_slice(&part[..size]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    let Some((head, sent)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|line| line.to_lowercase().strip_prefix("content-length: ")?.parse().ok())
                        .unwrap_or(0);
                    if sent.len() >= length {
                        log.lock().unwrap().push(text);
                        break;
                    }
                }
                let head = format!("HTTP/1.1 {status} X\r\nconnection: close\r\n\r\n");
                socket.write_all(head.as_bytes()).await.unwrap();
                // Small uneven pieces, so characters and lines are split between reads.
                for piece in body.as_bytes().chunks(61) {
                    socket.write_all(piece).await.unwrap();
                    socket.flush().await.unwrap();
                    tokio::task::yield_now().await;
                }
            }
        });
        (client, seen)
    }

    pub fn ask() -> Ask<'static> {
        Ask {
            system: "You are Ada.",
            user: "Should I raise? Answer in json.",
            temperature: 0.7,
            max_tokens: 50,
        }
    }

    fn ok(body: &str) -> (u16, String) {
        (200, body.to_string())
    }

    #[tokio::test]
    async fn streams_text_as_it_arrives() {
        let (client, seen) = client(vec![ok(STREAM)]).await;
        let mut pieces = Vec::new();
        let full = client.stream(&ask(), |text| pieces.push(text.to_string())).await.unwrap();
        assert!(full.starts_with("A paciência"), "{full}");
        assert!(pieces.len() > 3);
        assert_eq!(pieces.concat(), full);

        let request = seen.lock().unwrap()[0].clone();
        assert!(request.starts_with("POST /chat/completions"));
        assert!(request.contains("Bearer test-key"));
        assert!(request.contains(r#""thinking":{"type":"disabled"}"#));
        assert!(request.contains(r#""model":"deepseek-flash""#));
    }

    #[tokio::test]
    async fn keep_alive_messages_are_not_part_of_the_answer() {
        let body = format!(": keep-alive\n\n: keep-alive\n\n{STREAM}");
        let (client, _) = client(vec![ok(&body)]).await;
        let full = client.stream(&ask(), |_| {}).await.unwrap();
        assert!(full.starts_with("A paciência"), "{full}");
        assert!(!full.contains("keep-alive"));

        let (client, _) = self::client(vec![ok(&format!("\n\n\n{JSON}"))]).await;
        assert_eq!(client.json_text(&ask()).await.unwrap(), r#"{"answer": "yes"}"#);
    }

    #[tokio::test]
    async fn a_dropped_connection_is_not_a_finished_answer() {
        let half: String = STREAM.lines().take(9).map(|line| format!("{line}\n")).collect();
        let (client, _) = client(vec![ok(&half)]).await;
        let error = client.stream(&ask(), |_| {}).await.unwrap_err();
        assert!(error.to_string().contains("before the answer was finished"));
    }

    #[tokio::test]
    async fn tries_again_up_to_three_times_when_busy() {
        for status in [429, 500, 503] {
            let busy = || (status, "{}".to_string());
            let (works, seen) = client(vec![busy(), busy(), busy(), ok(STREAM)]).await;
            assert!(works.stream(&ask(), |_| {}).await.is_ok());
            assert_eq!(seen.lock().unwrap().len(), 4);

            let (fails, seen) = client(vec![busy(), busy(), busy(), busy(), ok(STREAM)]).await;
            assert!(fails.stream(&ask(), |_| {}).await.is_err());
            assert_eq!(seen.lock().unwrap().len(), 4);
        }
    }

    #[tokio::test]
    async fn problems_that_retrying_cannot_fix_are_reported_at_once() {
        for (status, body, expected) in [
            (401, REJECTED_KEY, "rejected this API key"),
            (402, "{}", "balance is empty"),
            (400, UNKNOWN_MODEL, "you passed nope"),
        ] {
            let (client, seen) = client(vec![(status, body.to_string())]).await;
            let error = client.stream(&ask(), |_| {}).await.unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
            assert_eq!(seen.lock().unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn lists_models() {
        let (client, _) = client(vec![ok(MODELS)]).await;
        assert_eq!(
            client.list_models().await.unwrap(),
            ["deepseek-flash", "deepseek-v4-pro"]
        );
    }
}
