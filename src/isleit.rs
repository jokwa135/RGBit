//! Optional non-blocking ISLEit companion integration (local JSON-RPC 2.0 + plugin manifest).
//! Uses pure `std::net::TcpStream` + `serde_json` with a strict 250ms timeout so ISLEit
//! being absent, busy, or stopped can never stall RGBit's UI or hardware loops.

use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

const RPC_TIMEOUT: Duration = Duration::from_millis(250);
const PLUGIN_ID: &str = "rgbit";
const PLUGIN_NAME: &str = "RGBit";

#[derive(Debug, Deserialize)]
struct RpcConfig {
    port: u16,
    token: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetState {
    pub value: String,
    pub sub: String,
    pub accent: String,
    pub pulse: bool,
}

enum Msg {
    Register { accent: String },
    Push(WidgetState),
    Toast { title: String, value: String, accent: String },
    Shutdown,
}

/// Non-blocking ISLEit client running on a single background thread.
pub struct IsleItBridge {
    tx: Option<Sender<Msg>>,
    handle: Option<JoinHandle<()>>,
    last_widget: Option<WidgetState>,
    data_dir: PathBuf,
}

impl IsleItBridge {
    /// Start the bridge using `%LOCALAPPDATA%\ISLEit`.
    /// Writes `%LOCALAPPDATA%\ISLEit\plugins\rgbit.json` and registers via RPC when ISLEit is live.
    pub fn start(initial_accent: String) -> Option<Self> {
        let local_app = std::env::var_os("LOCALAPPDATA")?;
        let data_dir = PathBuf::from(local_app).join("ISLEit");
        let command = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "rgbit.exe".into());
        Some(Self::start_in_dir(data_dir, command, initial_accent))
    }

    pub(crate) fn start_in_dir(data_dir: PathBuf, command: String, initial_accent: String) -> Self {
        let _ = write_plugin_manifest(&data_dir, &command, &initial_accent);
        let (tx, rx) = mpsc::channel::<Msg>();
        let worker_dir = data_dir.clone();
        let worker_cmd = command;
        let handle = std::thread::Builder::new()
            .name("rgbit-isleit".into())
            .spawn(move || worker_loop(worker_dir, worker_cmd, rx))
            .ok();
        let _ = tx.send(Msg::Register {
            accent: initial_accent,
        });
        Self {
            tx: Some(tx),
            handle,
            last_widget: None,
            data_dir,
        }
    }

    /// Push a live dashboard card to ISLEit (deduplicated to avoid redundant network traffic).
    pub fn push_widget(&mut self, state: WidgetState) {
        if self.last_widget.as_ref() == Some(&state) {
            return;
        }
        self.last_widget = Some(state.clone());
        if let Some(ref tx) = self.tx {
            let _ = tx.send(Msg::Push(state));
        }
    }

    /// Re-register plugin metadata (for example when accent color changes).
    pub fn update_accent(&self, accent: String) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(Msg::Register { accent });
        }
    }

    /// Send a transient Dynamic Island toast banner.
    pub fn toast(&self, title: impl Into<String>, value: impl Into<String>, accent: impl Into<String>) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(Msg::Toast {
                title: title.into(),
                value: value.into(),
                accent: accent.into(),
            });
        }
    }

    /// Cleanly remove RGBit's live widget from ISLEit and join the worker thread.
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Msg::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        } else {
            let _ = send_remove_widget(&self.data_dir);
        }
    }
}

impl Drop for IsleItBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn worker_loop(data_dir: PathBuf, command: String, rx: Receiver<Msg>) {
    let mut seq: u64 = 1;
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Register { accent } => {
                let _ = write_plugin_manifest(&data_dir, &command, &accent);
                let _ = send_rpc(
                    &data_dir,
                    seq,
                    "isleit.registerPlugin",
                    json!({
                        "id": PLUGIN_ID,
                        "name": PLUGIN_NAME,
                        "accent": accent,
                        "command": command,
                    }),
                );
                seq = seq.wrapping_add(1);
            }
            Msg::Push(state) => {
                let _ = send_rpc(
                    &data_dir,
                    seq,
                    "isleit.pushWidget",
                    json!({
                        "id": PLUGIN_ID,
                        "title": PLUGIN_NAME,
                        "value": state.value,
                        "sub": state.sub,
                        "accent": state.accent,
                        "pulse": state.pulse,
                        "command": command,
                    }),
                );
                seq = seq.wrapping_add(1);
            }
            Msg::Toast { title, value, accent } => {
                let _ = send_rpc(
                    &data_dir,
                    seq,
                    "isleit.toast",
                    json!({
                        "title": title,
                        "value": value,
                        "accent": accent,
                        "duration_ms": 2400,
                    }),
                );
                seq = seq.wrapping_add(1);
            }
            Msg::Shutdown => {
                let _ = send_remove_widget(&data_dir);
                break;
            }
        }
    }
}

fn send_remove_widget(data_dir: &Path) -> Result<(), String> {
    send_rpc(
        data_dir,
        999_999,
        "isleit.removeWidget",
        json!({ "id": PLUGIN_ID }),
    )
}

pub(crate) fn write_plugin_manifest(data_dir: &Path, command: &str, accent: &str) -> std::io::Result<PathBuf> {
    let plugins_dir = data_dir.join("plugins");
    std::fs::create_dir_all(&plugins_dir)?;
    let path = plugins_dir.join("rgbit.json");
    let manifest = json!({
        "id": PLUGIN_ID,
        "name": PLUGIN_NAME,
        "command": command,
        "accent": accent,
        "enabled": true,
    });
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(&path, bytes)?;
    Ok(path)
}

fn read_rpc_config(data_dir: &Path) -> Option<RpcConfig> {
    let raw = std::fs::read_to_string(data_dir.join("rpc.json")).ok()?;
    let cfg: RpcConfig = serde_json::from_str(&raw).ok()?;
    if cfg.port == 0 || cfg.token.is_empty() {
        return None;
    }
    Some(cfg)
}

pub(crate) fn send_rpc(data_dir: &Path, id: u64, method: &str, mut params: Value) -> Result<(), String> {
    let cfg = read_rpc_config(data_dir).ok_or_else(|| "ISLEit rpc.json unavailable".to_string())?;
    if let Some(obj) = params.as_object_mut() {
        obj.insert("token".into(), Value::String(cfg.token));
    }
    let payload = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    });
    let body = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    let req = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        cfg.port,
        body.len(),
        body
    );
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), cfg.port);
    let mut stream = TcpStream::connect_timeout(&addr, RPC_TIMEOUT).map_err(|e| e.to_string())?;
    let _ = stream.set_write_timeout(Some(RPC_TIMEOUT));
    let _ = stream.set_read_timeout(Some(RPC_TIMEOUT));
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let _ = stream.flush();
    let mut sink = [0u8; 512];
    let _ = stream.read(&mut sink);
    Ok(())
}

/// Format an RGB color as an uppercase `#RRGGBB` accent string.
pub fn hex_accent(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn read_http_json_request(listener: &TcpListener) -> Value {
        let (mut stream, _) = listener.accept().expect("accept mock ISLEit connection");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut content_length = 0usize;
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line).unwrap();
            if n == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    content_length = v.trim().parse().unwrap_or(0);
                }
            }
        }
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body).unwrap();
        let resp = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"ok\":true}}";
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            resp.len(),
            resp
        );
        let _ = stream.write_all(http.as_bytes());
        serde_json::from_slice(&body).expect("valid JSON-RPC request")
    }

    #[test]
    fn bridge_registers_pushes_toasts_and_removes_against_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let port = listener.local_addr().unwrap().port();
        let temp_dir = std::env::temp_dir().join(format!(
            "rgbit-isleit-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::fs::write(
            temp_dir.join("rpc.json"),
            serde_json::to_string(&json!({ "port": port, "token": "test-secret-token", "pid": 1234 })).unwrap(),
        )
        .unwrap();

        let server_thread = std::thread::spawn(move || {
            let mut received = Vec::new();
            for _ in 0..4 {
                received.push(read_http_json_request(&listener));
            }
            received
        });

        let mut bridge = IsleItBridge::start_in_dir(
            temp_dir.clone(),
            r"D:\RGBit\rgbit.exe".into(),
            "#E6002E".into(),
        );
        bridge.push_widget(WidgetState {
            value: "Wave · Default".into(),
            sub: "CPU 48°C · GPU 41°C".into(),
            accent: "#E6002E".into(),
            pulse: true,
        });
        // Identical push is deduplicated and should not emit an extra RPC request.
        bridge.push_widget(WidgetState {
            value: "Wave · Default".into(),
            sub: "CPU 48°C · GPU 41°C".into(),
            accent: "#E6002E".into(),
            pulse: true,
        });
        bridge.toast("RGBit", "Profile: Gaming", "#E6002E");
        bridge.shutdown();

        let received = server_thread.join().expect("mock server thread");
        assert_eq!(received.len(), 4);

        assert_eq!(received[0]["jsonrpc"], "2.0");
        assert_eq!(received[0]["method"], "isleit.registerPlugin");
        assert_eq!(received[0]["params"]["token"], "test-secret-token");
        assert_eq!(received[0]["params"]["id"], "rgbit");
        assert_eq!(received[0]["params"]["name"], "RGBit");
        assert_eq!(received[0]["params"]["accent"], "#E6002E");
        assert_eq!(received[0]["params"]["command"], r"D:\RGBit\rgbit.exe");

        assert_eq!(received[1]["method"], "isleit.pushWidget");
        assert_eq!(received[1]["params"]["id"], "rgbit");
        assert_eq!(received[1]["params"]["value"], "Wave · Default");
        assert_eq!(received[1]["params"]["sub"], "CPU 48°C · GPU 41°C");
        assert_eq!(received[1]["params"]["pulse"], true);

        assert_eq!(received[2]["method"], "isleit.toast");
        assert_eq!(received[2]["params"]["title"], "RGBit");
        assert_eq!(received[2]["params"]["value"], "Profile: Gaming");

        assert_eq!(received[3]["method"], "isleit.removeWidget");
        assert_eq!(received[3]["params"]["id"], "rgbit");

        let manifest_raw = std::fs::read_to_string(temp_dir.join("plugins").join("rgbit.json")).unwrap();
        let manifest: Value = serde_json::from_str(&manifest_raw).unwrap();
        assert_eq!(manifest["id"], "rgbit");
        assert_eq!(manifest["name"], "RGBit");
        assert_eq!(manifest["enabled"], true);
        assert_eq!(manifest["accent"], "#E6002E");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn hex_accent_formats_uppercase_rgb() {
        assert_eq!(hex_accent(230, 0, 46), "#E6002E");
        assert_eq!(hex_accent(0, 210, 255), "#00D2FF");
    }
}
