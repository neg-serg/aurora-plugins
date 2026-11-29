//! `remaining`: how much music is left in the queue, said on the status bar.
//!
//! The plugin is the old in-tree `remaining` moved across the wire: the player hands it the
//! queue's two numbers, and it answers one line. It draws nothing and asks for no command; the
//! `status` permission is the right to speak in the bar, and the slot `queue` is the fact — two
//! plugins that count the same thing cannot both appear.
//!
//! An empty text is not "no answer": it is the answer "there is nothing to say", and the player
//! drops the line. That is what makes a cleared queue clear the bar instead of freezing the last
//! number on it.

use aurora_protocol::{Hello, Sidecar, Sink, State};

/// The fact this line fills. `queue-stats` asks the same question in the same words, so the two
/// can never both appear in the bar.
const SLOT: &str = "queue";

#[derive(Default)]
struct Remaining {
    /// The last line sent, so a state that did not move the number costs no output.
    last: String,
    /// The interface's language, as the handshake named it: this program has English and Russian
    /// words, and every other language gets the source.
    russian: bool,
}

impl Sidecar for Remaining {
    fn hello(&mut self, hello: &Hello, _sink: &Sink) -> Result<(), String> {
        if let Some((key, _)) = hello.config.first() {
            return Err(format!("`remaining` does not know the key `{key}`"));
        }
        // A status program is told the language once, in the handshake: it is never sent a frame,
        // so a `:lang` switch reaches it at its next start.
        self.russian = hello.lang == "ru";
        Ok(())
    }

    fn state(&mut self, state: &State, sink: &Sink) {
        let text = if state.uri.is_empty() {
            String::new()
        } else {
            let left = human(state.queue_left, self.russian);
            let tracks = match state.queue_len {
                0 | 1 => String::new(),
                n => format!(" · {}", tracks(n, self.russian)),
            };
            format!("{left}{tracks}")
        };
        if text == self.last {
            return;
        }
        sink.status(SLOT, text.clone());
        self.last = text;
    }
}

/// `1 track`, `2 tracks`, `5 tracks`; `1 трек`, `2 трека`, `5 треков` in Russian.
fn tracks(n: usize, russian: bool) -> String {
    if russian {
        let form = match (n % 10, n % 100) {
            (1, rest) if rest != 11 => "трек",
            (2..=4, rest) if !(12..=14).contains(&rest) => "трека",
            _ => "треков",
        };
        format!("{n} {form}")
    } else if n == 1 {
        "1 track".to_string()
    } else {
        format!("{n} tracks")
    }
}

/// `1 h 02 min`, `42 min`, `38 s`, and `—` for nothing left; `ч`/`мин`/`с` in Russian.
///
/// Seconds below a minute are the difference between "one more track" and "a coffee", so they
/// are kept; above an hour the minutes are padded so the string does not change width while the
/// counter runs.
fn human(seconds: f64, russian: bool) -> String {
    if !(seconds >= 1.0) {
        return "—".to_string();
    }
    let total = seconds.round() as i64;
    let (hours, minutes, secs) = (total / 3600, (total % 3600) / 60, total % 60);
    let (hours_unit, minutes_unit, seconds_unit) = if russian {
        ("ч", "мин", "с")
    } else {
        ("h", "min", "s")
    };
    if hours > 0 {
        format!("{hours} {hours_unit} {minutes:02} {minutes_unit}")
    } else if minutes > 0 {
        format!("{minutes} {minutes_unit}")
    } else {
        format!("{secs} {seconds_unit}")
    }
}

fn main() {
    aurora_protocol::serve(Remaining::default())
}

#[cfg(test)]
mod tests {
    use super::{human, tracks};
    use aurora_protocol::{Engine, Output, Sidecar, Sink};
    use std::sync::{Arc, Mutex};

    fn run(plugin: impl Sidecar, lines: &[&str]) -> Vec<Output> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink_for_plugin = seen.clone();
        let sink = Sink::new(move |output| sink_for_plugin.lock().unwrap().push(output));
        let mut engine = Engine::new(plugin);
        for line in lines {
            engine.line(line, &sink).expect("a line the plugin can read");
        }
        let outputs = seen.lock().unwrap().clone();
        outputs
    }

    fn state(uri: &str, left: f64, len: usize) -> String {
        format!(
            r#"{{"type":"state","state":{{"uri":"{uri}","queue_left":{left},"queue_len":{len}}}}}"#
        )
    }

    #[test]
    fn the_track_count_says_one_track_or_n_tracks() {
        assert_eq!(tracks(0, false), "0 tracks");
        assert_eq!(tracks(1, false), "1 track");
        assert_eq!(tracks(2, false), "2 tracks");
        assert_eq!(tracks(5, false), "5 tracks");
        assert_eq!(tracks(11, false), "11 tracks");
        assert_eq!(tracks(14, false), "14 tracks");
        assert_eq!(tracks(21, false), "21 tracks");
        assert_eq!(tracks(22, false), "22 tracks");
        assert_eq!(tracks(25, false), "25 tracks");
        assert_eq!(tracks(111, false), "111 tracks");
    }

    #[test]
    fn the_left_time_keeps_seconds_below_a_minute_and_pads_minutes_above_an_hour() {
        assert_eq!(human(0.0, false), "—");
        assert_eq!(human(0.9, false), "—");
        assert_eq!(human(-5.0, false), "—");
        assert_eq!(human(f64::NAN, false), "—");
        assert_eq!(human(1.0, false), "1 s");
        assert_eq!(human(59.4, false), "59 s");
        assert_eq!(human(59.6, false), "1 min");
        assert_eq!(human(60.0, false), "1 min");
        assert_eq!(human(3599.0, false), "59 min");
        assert_eq!(human(3600.0, false), "1 h 00 min");
        assert_eq!(human(3661.0, false), "1 h 01 min");
    }

    #[test]
    fn the_russian_count_uses_the_three_forms() {
        assert_eq!(tracks(0, true), "0 треков");
        assert_eq!(tracks(1, true), "1 трек");
        assert_eq!(tracks(2, true), "2 трека");
        assert_eq!(tracks(5, true), "5 треков");
        assert_eq!(tracks(11, true), "11 треков");
        assert_eq!(tracks(14, true), "14 треков");
        assert_eq!(tracks(21, true), "21 трек");
        assert_eq!(tracks(22, true), "22 трека");
        assert_eq!(tracks(25, true), "25 треков");
        assert_eq!(tracks(111, true), "111 треков");
    }

    #[test]
    fn the_russian_time_uses_its_units() {
        assert_eq!(human(0.0, true), "—");
        assert_eq!(human(1.0, true), "1 с");
        assert_eq!(human(59.6, true), "1 мин");
        assert_eq!(human(3660.0, true), "1 ч 01 мин");
    }

    #[test]
    fn a_state_says_the_line_once_per_change() {
        let outputs = run(
            super::Remaining::default(),
            &[
                r#"{"type":"hello","protocol":1,"plugin":"remaining","version":"0.1","dry_run":false,"config":{}}"#,
                &state("u1", 1234.0, 5),
                &state("u1", 1234.0, 5),
                &state("u1", 60.0, 2),
            ],
        );
        let statuses: Vec<&Output> = outputs
            .iter()
            .filter(|output| matches!(output, Output::Status { .. }))
            .collect();
        assert_eq!(statuses.len(), 2);
        assert_eq!(
            statuses[0],
            &Output::Status {
                slot: "queue".to_string(),
                text: "20 min · 5 tracks".to_string()
            }
        );
        assert_eq!(
            statuses[1],
            &Output::Status {
                slot: "queue".to_string(),
                text: "1 min · 2 tracks".to_string()
            }
        );
    }

    #[test]
    fn the_interface_language_picks_the_words() {
        let outputs = run(
            super::Remaining::default(),
            &[
                r#"{"type":"hello","protocol":1,"plugin":"remaining","version":"0.1","dry_run":false,"lang":"ru","config":{}}"#,
                &state("u1", 1234.0, 5),
            ],
        );
        let statuses: Vec<&Output> = outputs
            .iter()
            .filter(|output| matches!(output, Output::Status { .. }))
            .collect();
        assert_eq!(statuses.len(), 1);
        assert_eq!(
            statuses[0],
            &Output::Status {
                slot: "queue".to_string(),
                text: "20 мин · 5 треков".to_string()
            }
        );
    }

    #[test]
    fn an_empty_queue_clears_the_line() {
        let outputs = run(
            super::Remaining::default(),
            &[
                r#"{"type":"hello","protocol":1,"plugin":"remaining","version":"0.1","dry_run":false,"config":{}}"#,
                &state("u1", 300.0, 3),
                r#"{"type":"state","state":{"uri":""}}"#,
            ],
        );
        let statuses: Vec<&Output> = outputs
            .iter()
            .filter(|output| matches!(output, Output::Status { .. }))
            .collect();
        assert_eq!(statuses.len(), 2);
        assert_eq!(
            statuses[1],
            &Output::Status {
                slot: "queue".to_string(),
                text: String::new()
            }
        );
    }

    #[test]
    fn an_unknown_key_is_a_configuration_error() {
        let outputs = run(
            super::Remaining::default(),
            &[
                r#"{"type":"hello","protocol":1,"plugin":"remaining","version":"0.1","dry_run":false,"config":{"nope":"1"}}"#,
            ],
        );
        assert!(matches!(
            &outputs[0],
            Output::Log { level, .. } if level == "error"
        ));
    }
}
