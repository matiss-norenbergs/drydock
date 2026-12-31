//! Turning raw output chunks into clean text lines.

/// Longer lines are split, so one runaway line cannot fill the memory.
const MAX_LINE: usize = 16 * 1024;

/// Collects chunks and hands out complete lines.
#[derive(Default)]
pub struct Lines {
    partial: Vec<u8>,
    /// The last byte was a carriage return, so a newline right after it is the
    /// same line ending, even when the two arrive in different chunks.
    after_return: bool,
}

impl Lines {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        for &byte in chunk {
            let after_return = std::mem::replace(&mut self.after_return, byte == b'\r');
            match byte {
                b'\n' if after_return => {}
                // A bare carriage return redraws a progress line; treat it as a new one.
                b'\n' | b'\r' => {
                    lines.push(clean(&self.partial));
                    self.partial.clear();
                }
                _ => {
                    self.partial.push(byte);
                    if self.partial.len() >= MAX_LINE {
                        lines.push(clean(&self.partial));
                        self.partial.clear();
                    }
                }
            }
        }
        lines
    }

    /// Whatever is left without a line ending.
    pub fn finish(&mut self) -> Option<String> {
        let last = (!self.partial.is_empty()).then(|| clean(&self.partial));
        self.partial.clear();
        last
    }
}

/// Removes terminal colour and cursor sequences, which the window shows as noise.
fn clean(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if !c.is_control() || c == '\t' {
                out.push(c);
            }
            continue;
        }
        // `ESC [ parameters letter`; other escapes are two characters long.
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_chunks_into_lines() {
        let mut lines = Lines::default();
        assert!(lines.push(b"hel").is_empty());
        assert_eq!(lines.push(b"lo\r\nwor"), vec!["hello"]);
        assert_eq!(lines.finish().as_deref(), Some("wor"));
        assert_eq!(lines.finish(), None);

        assert_eq!(lines.push(b"split\r"), vec!["split"]);
        assert!(lines.push(b"\n").is_empty());
    }

    #[test]
    fn keeps_blank_lines_and_splits_progress_redraws() {
        let mut lines = Lines::default();
        assert_eq!(lines.push(b"a\n\n10%\r20%\r"), vec!["a", "", "10%", "20%"]);
    }

    #[test]
    fn strips_terminal_sequences() {
        let mut lines = Lines::default();
        assert_eq!(lines.push(b"\x1b[1;32mok\x1b[0m\x07\n"), vec!["ok"]);
    }
}
