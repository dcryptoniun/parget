//! Live local IPC transport (JSON-line over loopback `127.0.0.1` with shared session nonce).
//!
//! Enables `parget` CLI commands to control a running `parget-hub` / daemon instance
//! on Windows, Linux, and macOS with `#![forbid(unsafe_code)]` and zero extra deps.

use crate::error::{PargetError, Result};
use crate::ipc::{IpcCommand, IpcResponse, decode_line, encode_line};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Default loopback IPC port for Parget (`com.mayank.parget`).
pub const DEFAULT_IPC_PORT: u16 = 47_291;

/// Authenticated wire envelope sent from client to server.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IpcEnvelope {
    /// Session token matching the running daemon's token file.
    pub token: String,
    /// Command payload.
    pub command: IpcCommand,
}

/// Returns the default local session descriptor path storing `host:port` + token.
#[must_use]
pub fn default_ipc_state_path() -> PathBuf {
    crate::config::PargetConfig::default_data_dir().join("ipc-session.json")
}

/// Persisted IPC session descriptor written by a running server.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IpcSession {
    /// Bound socket address (e.g., `127.0.0.1:47291`).
    pub addr: String,
    /// Random session nonce preventing unauthorized local commands.
    pub token: String,
    /// Process ID of the running host.
    pub pid: u32,
}

/// Running background IPC server handle; stops cleanly on `Drop`.
pub struct IpcServer {
    addr: SocketAddr,
    state_path: PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for IpcServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IpcServer")
            .field("addr", &self.addr)
            .field("state_path", &self.state_path)
            .finish()
    }
}

impl IpcServer {
    /// Binds a loopback IPC listener (pass port `0` for an ephemeral test port),
    /// writes the session file, and spawns a lightweight listener thread.
    pub fn start<F>(port: u16, state_path: PathBuf, handler: F) -> Result<Self>
    where
        F: Fn(IpcCommand) -> IpcResponse + Send + Sync + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let token = generate_session_token();

        if let Some(parent) = state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let session = IpcSession {
            addr: addr.to_string(),
            token: token.clone(),
            pid: std::process::id(),
        };
        fs::write(&state_path, serde_json::to_string_pretty(&session)?)?;

        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handler = Arc::new(handler);

        let thread = thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                        handle_client(stream, &token, &*handler);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        // Event-friendly sleep keeping idle CPU near 0%.
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        });

        Ok(Self {
            addr,
            state_path,
            stop,
            thread: Some(thread),
        })
    }

    /// Actual bound loopback address.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops the listener thread and removes the session descriptor.
    pub fn shutdown(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.thread.take() {
            let _ = join.join();
        }
        let _ = fs::remove_file(&self.state_path);
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn handle_client(
    stream: TcpStream,
    expected_token: &str,
    handler: &(dyn Fn(IpcCommand) -> IpcResponse + Send + Sync),
) {
    let mut reader = match stream.try_clone() {
        Ok(s) => BufReader::new(s),
        Err(_) => return,
    };
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }

    let resp = match decode_line::<IpcEnvelope>(&line) {
        Ok(env) if constant_time_eq(env.token.as_bytes(), expected_token.as_bytes()) => {
            handler(env.command)
        }
        Ok(_) => IpcResponse::Error {
            message: "unauthorized IPC session token".to_string(),
        },
        Err(err) => IpcResponse::Error {
            message: format!("malformed IPC request: {err}"),
        },
    };

    if let Ok(encoded) = encode_line(&resp) {
        let mut writer = stream;
        let _ = writer.write_all(encoded.as_bytes());
        let _ = writer.flush();
    }
}

/// Sends a command to the running Parget host described by `state_path`.
pub fn send_ipc_command(state_path: &Path, command: IpcCommand) -> Result<IpcResponse> {
    if !state_path.exists() {
        return Err(PargetError::NotFound(
            "no running Parget IPC session".to_string(),
        ));
    }
    let raw = fs::read_to_string(state_path)?;
    let session: IpcSession = serde_json::from_str(&raw)?;
    let addr: SocketAddr = session
        .addr
        .parse()
        .map_err(|e| PargetError::InvalidConfig(format!("invalid IPC addr: {e}")))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;

    let envelope = IpcEnvelope {
        token: session.token,
        command,
    };
    let encoded = encode_line(&envelope)?;
    stream.write_all(encoded.as_bytes())?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    decode_line::<IpcResponse>(&line)
}

/// Attempts to send an IPC command to the default session file, returning `None` if no daemon runs.
#[must_use]
pub fn try_send_default(command: IpcCommand) -> Option<IpcResponse> {
    send_ipc_command(&default_ipc_state_path(), command).ok()
}

fn generate_session_token() -> String {
    use sha2::{Digest, Sha256};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seed = format!(
        "{}:{}:{nanos}",
        std::process::id(),
        crate::branding::PACKAGE_ID
    );
    hex::encode(Sha256::digest(seed.as_bytes()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_server_round_trips_authenticated_commands() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state_path = dir.path().join("ipc-session.json");
        let server = IpcServer::start(0, state_path.clone(), |cmd| match cmd {
            IpcCommand::Ping => IpcResponse::Ok {
                message: "pong".to_string(),
                data: Some(serde_json::json!({ "package_id": crate::branding::PACKAGE_ID })),
            },
            other => IpcResponse::Ok {
                message: format!("handled {other:?}"),
                data: None,
            },
        })
        .expect("start server");

        let resp = send_ipc_command(&state_path, IpcCommand::Ping).expect("ping");
        assert!(matches!(resp, IpcResponse::Ok { message, .. } if message == "pong"));

        // Tampered token must be rejected.
        let mut session: IpcSession =
            serde_json::from_str(&fs::read_to_string(&state_path).expect("read")).expect("json");
        session.token = "bad-token".to_string();
        let bad_path = dir.path().join("bad-session.json");
        fs::write(&bad_path, serde_json::to_string(&session).expect("ser")).expect("write");
        let bad_resp = send_ipc_command(&bad_path, IpcCommand::Ping).expect("bad ping");
        assert!(matches!(bad_resp, IpcResponse::Error { .. }));

        server.shutdown();
        assert!(!state_path.exists());
    }
}
