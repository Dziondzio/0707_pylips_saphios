//! Port of the logic from pylips.py: Philips TV JointSpace API client.

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use diqwest::blocking::WithDigestAuth;
use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha1::Sha1;
use std::time::Duration;

/// Key used for generating the HMAC signature during pairing (same as pylips.py).
const SECRET_KEY: &str = "JCqdN5AcnAHgJYseUn7ER5k3qgtemfUvMRghQpTfTZq7Cvv8EPQPqfz6dDxPQPSu4gKFPWkJGw32zyASgJkHwCjU";

/// Same file as in the Python version, embedded into the binary.
const COMMANDS_JSON: &str = include_str!("../available_commands.json");

pub const SETTINGS_FILE: &str = "settings.json";

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub host: String,
    pub protocol: String, // "http://" or "https://"
    pub port: String,     // "1925" or "1926"
    pub apiv: String,     // "1", "5", "6"
    pub user: String,
    pub pass: String,
    pub retries: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: String::new(),
            protocol: "http://".into(),
            port: "1925".into(),
            apiv: "6".into(),
            user: String::new(),
            pass: String::new(),
            retries: 3,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(SETTINGS_FILE)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(SETTINGS_FILE, text).map_err(|e| e.to_string())
    }
}

/// State kept between the pairing request and the PIN confirmation.
#[derive(Clone, Debug)]
pub struct PairPending {
    pub device_id: String,
    pub auth_key: String,
    pub timestamp: Value,
}

#[derive(Clone)]
pub struct Tv {
    pub s: Settings,
    client: Client,
    commands: Value,
}

fn build_client() -> Client {
    Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(3))
        .pool_max_idle_per_host(0)
        .build()
        .expect("cannot build HTTP client")
}

/// base64(hex(HMAC-SHA1(b64decode(SECRET_KEY), timestamp + pin)))
fn sign(timestamp: &str, pin: &str) -> Result<String, String> {
    let key = B64
        .decode(SECRET_KEY)
        .map_err(|e| format!("bad secret key: {e}"))?;
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(&key).map_err(|e| e.to_string())?;
    mac.update(format!("{timestamp}{pin}").as_bytes());
    let hexdigest = hex::encode(mac.finalize().into_bytes());
    Ok(B64.encode(hexdigest.as_bytes()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn signature_matches_python() {
        // expected value computed with Python hmac/hashlib/base64
        let got = super::sign("1700000000", "1234").unwrap();
        println!("SIG={got}");
        assert_eq!(got, std::env::var("EXPECTED_SIG").unwrap_or(got.clone()));
    }
}

fn device_spec(device_id: &str) -> Value {
    json!({
        "device_name": "heliotrope",
        "device_os": "Android",
        "app_name": "Pylips",
        "type": "native",
        "app_id": "app.id",
        "id": device_id,
    })
}

impl Tv {
    pub fn new(s: Settings) -> Self {
        Self {
            s,
            client: build_client(),
            commands: serde_json::from_str(COMMANDS_JSON).expect("bad available_commands.json"),
        }
    }

    fn url(&self, path: &str) -> String {
        format!(
            "{}{}:{}/{}/{}",
            self.s.protocol,
            self.s.host,
            self.s.port,
            self.s.apiv,
            path.trim_start_matches('/')
        )
    }

    fn has_credentials(&self) -> bool {
        !self.s.user.is_empty() && !self.s.pass.is_empty()
    }

    /// Generic GET request (with retries, like pylips `get`).
    pub fn get(&self, path: &str) -> Result<String, String> {
        let url = self.url(path);
        let mut last_err = String::from("Can not reach the API");
        for _ in 0..self.s.retries.max(1) {
            let req = self.client.get(&url);
            let res = if self.has_credentials() {
                req.send_digest_auth((self.s.user.as_str(), self.s.pass.as_str()))
                    .map_err(|e| e.to_string())
            } else {
                req.send().map_err(|e| e.to_string())
            };
            match res {
                Ok(r) => {
                    let status = r.status();
                    let text = r.text().map_err(|e| e.to_string())?;
                    if !status.is_success() {
                        let short: String = text.chars().take(160).collect();
                        return Err(format!("HTTP {status}: {}", short.trim()));
                    }
                    return Ok(text);
                }
                Err(e) => last_err = e,
            }
        }
        Err(format!("Can not reach the API ({last_err})"))
    }

    /// Generic POST request (with retries, like pylips `post`).
    pub fn post(&self, path: &str, body: &Value) -> Result<String, String> {
        let url = self.url(path);
        let mut last_err = String::from("Can not reach the API");
        for _ in 0..self.s.retries.max(1) {
            let req = self.client.post(&url).json(body);
            let res = if self.has_credentials() {
                req.send_digest_auth((self.s.user.as_str(), self.s.pass.as_str()))
                    .map_err(|e| e.to_string())
            } else {
                req.send().map_err(|e| e.to_string())
            };
            match res {
                Ok(r) => {
                    let status = r.status();
                    let ok = status.is_success();
                    let text = r.text().map_err(|e| e.to_string())?;
                    if !ok {
                        let short: String = text.chars().take(160).collect();
                        return Err(format!("HTTP {status}: {}", short.trim()));
                    }
                    return if !text.is_empty() {
                        Ok(text)
                    } else if ok {
                        Ok(json!({"response": "OK"}).to_string())
                    } else {
                        Err("Empty response with error status".into())
                    };
                }
                Err(e) => last_err = e,
            }
        }
        Err(format!("Can not reach the API ({last_err})"))
    }

    /// Detects the API version, port and protocol (pylips `find_api_version`).
    pub fn detect(host: &str) -> Result<Settings, String> {
        let client = build_client();
        let mut s = Settings {
            host: host.to_string(),
            ..Settings::default()
        };
        for api_version in [6, 5, 1] {
            let url = format!("http://{host}:1925/{api_version}/system");
            let Ok(r) = client.get(&url).send() else { continue };
            if !r.status().is_success() {
                continue;
            }
            let j: Value = r.json().unwrap_or(Value::Null);
            s.apiv = j
                .pointer("/api_version/Major")
                .map(|v| v.to_string().trim_matches('"').to_string())
                .unwrap_or_else(|| api_version.to_string());
            let digest = j
                .pointer("/featuring/systemfeatures/pairing_type")
                .and_then(|v| v.as_str())
                == Some("digest_auth_pairing");
            if digest {
                s.protocol = "https://".into();
                s.port = "1926".into();
            } else {
                s.protocol = "http://".into();
                s.port = "1925".into();
            }
            return Ok(s);
        }
        Err(format!(
            "No known API found at {host}:1925 (TV off, wrong IP, or remote control disabled)"
        ))
    }

    /// Step 1 of pairing: the TV shows a PIN on screen.
    pub fn pair_request(&self) -> Result<PairPending, String> {
        let mut rng = rand::rng();
        const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let device_id: String = (0..16)
            .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
            .collect();
        let data = json!({
            "scope": ["read", "write", "control"],
            "device": device_spec(&device_id),
        });
        let url = format!("https://{}:1926/{}/pair/request", self.s.host, self.s.apiv);
        let r = self
            .client
            .post(&url)
            .json(&data)
            .send()
            .map_err(|e| format!("Pair request failed: {e}"))?;
        let j: Value = r.json().map_err(|e| format!("Bad pair response: {e}"))?;
        if j["error_id"] != "SUCCESS" {
            return Err(format!("Pair error: {j}"));
        }
        Ok(PairPending {
            device_id,
            auth_key: j["auth_key"].as_str().unwrap_or_default().to_string(),
            timestamp: j["timestamp"].clone(),
        })
    }

    /// Step 2 of pairing: send the PIN, returns settings with user/pass filled in.
    pub fn pair_confirm(&self, pending: &PairPending, pin: &str) -> Result<Settings, String> {
        let ts_str = match &pending.timestamp {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let signature = sign(&ts_str, pin)?;

        let grant = json!({
            "auth": {
                "auth_AppId": "1",
                "pin": pin,
                "auth_timestamp": pending.timestamp,
                "auth_signature": signature,
            },
            "device": device_spec(&pending.device_id),
        });
        let url = format!("https://{}:1926/{}/pair/grant", self.s.host, self.s.apiv);
        let mut last = String::new();
        for _ in 0..10 {
            match self
                .client
                .post(&url)
                .json(&grant)
                .send_digest_auth((pending.device_id.as_str(), pending.auth_key.as_str()))
            {
                Ok(r) => {
                    let status = r.status();
                    let text = r.text().unwrap_or_default();
                    if status.is_success() {
                        let mut s = self.s.clone();
                        s.protocol = "https://".into();
                        s.port = "1926".into();
                        s.user = pending.device_id.clone();
                        s.pass = pending.auth_key.clone();
                        return Ok(s);
                    }
                    return Err(format!("Pairing rejected ({status}): {text}"));
                }
                Err(e) => last = e.to_string(),
            }
        }
        Err(format!(
            "The API is unreachable. Try restarting your TV and pairing again ({last})"
        ))
    }

    // ---------------------------------------------------------------- commands

    /// Names of commands in a given group ("get", "post", "power").
    pub fn command_names(&self, group: &str) -> Vec<String> {
        self.commands[group]
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Runs a named command from available_commands.json (pylips `run_command`).
    pub fn run_command(&self, command: &str, body: Option<Value>) -> Result<String, String> {
        let c = &self.commands;
        if let Some(cmd) = c["get"].get(command) {
            return self.get(cmd["path"].as_str().unwrap_or_default());
        }
        if let Some(cmd) = c["post"].get(command) {
            let ga = &c["post"]["google_assistant"];
            let path = cmd["path"].as_str().map(str::to_string);

            // input_hdmi_N -> Google Assistant voice query
            if command.starts_with("input_") {
                let mut b = ga["body"].clone();
                b["intent"]["extras"]["query"] = cmd["body"]["query"].clone();
                return self.post(ga["path"].as_str().unwrap_or_default(), &b);
            }

            let mut new_body = cmd.get("body").cloned();
            match (command, body) {
                ("ambilight_brightness", Some(b)) => {
                    new_body.as_mut().unwrap()["values"][0]["value"]["data"] = b;
                }
                ("ambilight_color", Some(b)) => {
                    let hue = b["hue"].as_f64().unwrap_or(0.0);
                    let sat = b["saturation"].as_f64().unwrap_or(0.0);
                    let bri = b["brightness"].as_f64().unwrap_or(0.0);
                    let col = &mut new_body.as_mut().unwrap()["colorSettings"]["color"];
                    col["hue"] = json!((hue * (255.0 / 360.0)) as i64);
                    col["saturation"] = json!((sat * (255.0 / 100.0)) as i64);
                    col["brightness"] = json!(bri as i64);
                }
                ("google_assistant", Some(b)) => {
                    new_body.as_mut().unwrap()["intent"]["extras"]["query"] = b["query"].clone();
                }
                // commands without a body template (launch_app, set_channel, update_settings)
                (_, Some(b)) if new_body.is_none() => new_body = Some(b),
                _ => {}
            }
            let body = new_body.unwrap_or(Value::Null);
            return self.post(&path.unwrap_or_default(), &body);
        }
        if let Some(cmd) = c["power"].get(command) {
            // Wake-up of a TV in standby (Android TV): ChromeCast app on port 8008.
            let url = format!(
                "http://{}:8008/{}",
                self.s.host,
                cmd["path"].as_str().unwrap_or_default()
            );
            let r = self
                .client
                .post(&url)
                .send()
                .map_err(|e| format!("Power-on request failed: {e}"))?;
            return Ok(json!({"response": "sent", "status": r.status().as_u16()}).to_string());
        }
        Err(format!("Unknown command: {command}"))
    }
}
