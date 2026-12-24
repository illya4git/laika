//! Client for any OpenAI-style `/audio/transcriptions` endpoint, local or cloud.

use std::{io::Cursor, time::Duration};

use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};

/// All audio is sent as mono 16-bit PCM at this rate.
pub const SAMPLE_RATE: u32 = 16_000;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Generous, because a server may load the model on the first request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttConfig {
    /// Either a base such as `https://api.openai.com/v1`, or a full endpoint
    /// ending in `/audio/transcriptions`, with any query, as Azure shows it.
    pub base_url: String,
    pub model: String,
    /// Empty for servers without authentication.
    #[serde(default)]
    pub api_key: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// Let the model detect it.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "uk")]
    Ukrainian,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "en")]
    English,
}

impl Language {
    /// The value to send, or `None` for auto-detection.
    pub fn code(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Ukrainian => Some("uk"),
            Self::Russian => Some("ru"),
            Self::English => Some("en"),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SttError {
    #[error("can't reach the speech-to-text server: {0}")]
    Network(#[from] reqwest::Error),
    #[error("the speech-to-text server returned {status}: {message}")]
    Server { status: u16, message: String },
    #[error("can't encode audio: {0}")]
    Audio(#[from] hound::Error),
}

/// Only the text is relied on: other fields vary between servers and models.
#[derive(Deserialize)]
struct Response {
    text: String,
}

#[derive(Clone)]
pub struct SttClient {
    http: reqwest::Client,
    config: SttConfig,
}

impl SttClient {
    pub fn new(config: SttConfig) -> Result<Self, SttError> {
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self { http, config })
    }

    /// Transcribes mono samples recorded at [`SAMPLE_RATE`].
    pub async fn transcribe(
        &self,
        samples: &[i16],
        language: Language,
    ) -> Result<String, SttError> {
        let file = Part::bytes(encode_wav(samples)?)
            .file_name("audio.wav")
            .mime_str("audio/wav")?;
        let mut form = Form::new()
            .part("file", file)
            .text("model", self.config.model.clone())
            .text("response_format", "json");
        if let Some(code) = language.code() {
            form = form.text("language", code);
        }

        let url = endpoint(&self.config.base_url);
        let mut request = self.http.post(url).multipart(form);
        if !self.config.api_key.is_empty() {
            request = request.bearer_auth(&self.config.api_key);
        }

        let response = request.send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(SttError::Server {
                status: status.as_u16(),
                message: error_message(&body),
            });
        }
        Ok(response.json::<Response>().await?.text.trim().to_owned())
    }
}

fn endpoint(url: &str) -> String {
    const PATH: &str = "/audio/transcriptions";
    let (base, query) = match url.split_once('?') {
        Some((base, query)) => (base, format!("?{query}")),
        None => (url, String::new()),
    };
    let base = base.trim_end_matches('/');
    let base = base.strip_suffix(PATH).unwrap_or(base);
    format!("{base}{PATH}{query}")
}

fn encode_wav(samples: &[i16]) -> Result<Vec<u8>, hound::Error> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::with_capacity(44 + samples.len() * 2));
    let mut writer = hound::WavWriter::new(&mut bytes, spec)?;
    for &sample in samples {
        writer.write_sample(sample)?;
    }
    writer.finalize()?;
    Ok(bytes.into_inner())
}

/// Pulls the message out of the usual JSON error shapes, or shortens the raw body.
fn error_message(body: &str) -> String {
    let json: Option<serde_json::Value> = serde_json::from_str(body).ok();
    json.as_ref()
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("detail")))
        .and_then(|m| m.as_str())
        .unwrap_or(body)
        .chars()
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    /// Answers one request and returns what it received.
    async fn server(status: &'static str, body: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1/", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let n = socket.read(&mut chunk).await.unwrap();
                received.extend_from_slice(&chunk[..n]);
                // The closing multipart boundary ends the request.
                if n == 0 || received.ends_with(b"--\r\n") {
                    break;
                }
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&received).into_owned()
        });
        (url, handle)
    }

    fn client(base_url: String, api_key: &str) -> SttClient {
        SttClient::new(SttConfig {
            base_url,
            model: "some-model".into(),
            api_key: api_key.into(),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn sends_an_openai_style_request() {
        let (url, received) = server("200 OK", r#"{"text":" Привіт. ","extra":1}"#).await;
        let text = client(url, "secret")
            .transcribe(&[0; 160], Language::Ukrainian)
            .await
            .unwrap();
        assert_eq!(text, "Привіт.");

        let request = received.await.unwrap();
        assert!(request.starts_with("POST /v1/audio/transcriptions "));
        assert!(request.contains("authorization: Bearer secret"));
        assert!(request.contains("name=\"model\"\r\n\r\nsome-model\r\n"));
        assert!(request.contains("name=\"language\"\r\n\r\nuk\r\n"));
        assert!(request.contains("RIFF"));
    }

    #[tokio::test]
    async fn leaves_out_language_and_key_when_not_set() {
        let (url, received) = server("200 OK", r#"{"text":""}"#).await;
        client(url, "")
            .transcribe(&[0; 160], Language::Auto)
            .await
            .unwrap();
        let request = received.await.unwrap();
        assert!(!request.contains("name=\"language\""));
        assert!(!request.contains("authorization"));
    }

    #[tokio::test]
    async fn reports_the_servers_own_error_message() {
        let (url, _received) = server(
            "401 Unauthorized",
            r#"{"error":{"message":"Incorrect API key"}}"#,
        )
        .await;
        let error = client(url, "bad")
            .transcribe(&[0; 160], Language::Auto)
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "the speech-to-text server returned 401: Incorrect API key"
        );
    }

    #[test]
    fn accepts_base_addresses_and_full_endpoints() {
        let openai = "https://api.openai.com/v1/audio/transcriptions";
        assert_eq!(endpoint("https://api.openai.com/v1"), openai);
        assert_eq!(endpoint("https://api.openai.com/v1/"), openai);
        assert_eq!(endpoint(openai), openai);
        let azure =
            "https://x.openai.azure.com/openai/deployments/d/audio/transcriptions?api-version=1";
        assert_eq!(endpoint(azure), azure);
    }

    #[test]
    fn encodes_mono_16_khz_wav() {
        let bytes = encode_wav(&[1, -2, 3]).unwrap();
        let mut reader = hound::WavReader::new(Cursor::new(bytes)).unwrap();
        assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
        assert_eq!(reader.spec().channels, 1);
        let samples: Vec<i16> = reader.samples().map(Result::unwrap).collect();
        assert_eq!(samples, [1, -2, 3]);
    }
}
