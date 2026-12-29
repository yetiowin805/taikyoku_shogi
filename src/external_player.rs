//! Persistent `think-loop` child for pinned historical binaries.

use crate::board_position::BoardPosition;
use crate::game_state::{GameState, Move};
use crate::notation::{move_decode, tsfen_encode};
use crate::player::{MoveAnnotation, Player};
use crate::training::record::AgentSpec;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long to wait for a reply to a search limited to `time_ms`. Old engines
/// overrun their limit, more so on a busy machine; this only catches a hang.
fn reply_limit(time_ms: u64) -> Duration {
    Duration::from_millis(time_ms) * 10 + Duration::from_secs(60)
}

struct ThinkChild {
    child: Child,
    stdin: ChildStdin,
    /// Read on a separate thread, because a pipe read has no timeout.
    replies: Receiver<io::Result<String>>,
}

pub struct ExternalAbPlayer {
    inner: Mutex<ThinkChild>,
    depth: Option<u32>,
    max_time_ms: Option<u64>,
    model: Option<String>,
    /// `None` for searches limited only by depth, which may take any time.
    reply_limit: Option<Duration>,
}

impl ExternalAbPlayer {
    pub fn spawn(engine: &str, spec: &AgentSpec) -> Result<Self, String> {
        let mut command = Command::new(engine);
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::process::CommandExt;
            let parent = unsafe { libc::getpid() };
            unsafe {
                command.pre_exec(move || {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if libc::getppid() != parent {
                        return Err(std::io::Error::other("game worker exited"));
                    }
                    Ok(())
                });
            }
        }
        let mut child = command
            .arg("think-loop")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("spawn {engine} think-loop: {e}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| format!("{engine}: no stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("{engine}: no stdout"))?;
        let (sender, replies) = mpsc::sync_channel(16);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            inner: Mutex::new(ThinkChild {
                child,
                stdin,
                replies,
            }),
            depth: spec.depth,
            max_time_ms: spec.max_time_ms,
            model: spec.model.clone(),
            reply_limit: spec.max_time_ms.map(reply_limit),
        })
    }

    fn ask_locked(child: &mut ThinkChild, state: &GameState, spec: &Self) -> Result<Move, String> {
        let fen = tsfen_encode(&BoardPosition::from_state(state));
        writeln!(child.stdin, "position fen {fen}")
            .map_err(|e| format!("think-loop write position: {e}"))?;
        let mut go = String::from("go");
        if let Some(d) = spec.depth {
            go.push_str(&format!(" depth {d}"));
        }
        if let Some(t) = spec.max_time_ms {
            go.push_str(&format!(" time_ms {t}"));
        }
        if let Some(m) = &spec.model {
            go.push_str(&format!(" model {m}"));
        }
        writeln!(child.stdin, "{go}").map_err(|e| format!("think-loop write go: {e}"))?;
        child
            .stdin
            .flush()
            .map_err(|e| format!("think-loop flush: {e}"))?;

        let deadline = spec.reply_limit.map(|limit| Instant::now() + limit);
        loop {
            let reply = match deadline {
                Some(deadline) => child
                    .replies
                    .recv_timeout(deadline.saturating_duration_since(Instant::now())),
                None => child
                    .replies
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            let line = match reply {
                Ok(line) => line.map_err(|e| format!("think-loop read: {e}"))?,
                Err(RecvTimeoutError::Disconnected) => return Err("think-loop EOF".into()),
                Err(RecvTimeoutError::Timeout) => {
                    // A late reply would answer the wrong question.
                    let _ = child.child.kill();
                    return Err("think-loop stopped answering; killed it".into());
                }
            };
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("bestmove ") {
                if rest == "(none)" {
                    return Err("think-loop returned no move".into());
                }
                return move_decode(rest);
            }
        }
    }
}

impl Player for ExternalAbPlayer {
    fn name(&self) -> &'static str {
        "ab-ext"
    }

    fn choose_move(&self, state: &GameState) -> Option<Move> {
        self.choose_move_annotated(state).map(|(mv, _)| mv)
    }

    fn choose_move_annotated(&self, state: &GameState) -> Option<(Move, MoveAnnotation)> {
        let mut guard = self.inner.lock().ok()?;
        match Self::ask_locked(&mut guard, state, self) {
            Ok(mv) => Some((mv, MoveAnnotation::default())),
            Err(e) => {
                eprintln!("external engine: {e}");
                None
            }
        }
    }
}

impl Drop for ExternalAbPlayer {
    fn drop(&mut self) {
        if let Ok(mut g) = self.inner.lock() {
            let _ = writeln!(g.stdin, "quit");
            let _ = g.child.kill();
            let _ = g.child.wait();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn an_engine_that_never_answers_is_stopped() {
        // `yes think-loop` keeps printing lines that are not a move.
        let mut player = ExternalAbPlayer::spawn("yes", &AgentSpec::new("ab")).unwrap();
        player.reply_limit = Some(Duration::from_millis(50));
        let mut state = GameState::new();
        state.setup_initial_position();
        assert!(player.choose_move(&state).is_none());
        let exited = player.inner.lock().unwrap().child.wait().unwrap();
        assert!(!exited.success());
    }
}
