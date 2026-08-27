use crate::{FileRecord, Manifest, Result, SentinelError};

pub fn to_json(manifest: &Manifest) -> String {
    let mut output = format!(
        "{{\n  \"format\": {},\n  \"algorithm\": \"{}\",\n  \"files\": [",
        manifest.format,
        escape(&manifest.algorithm)
    );
    for (index, file) in manifest.files.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        output.push_str(&format!(
            "\n    {{\"path\":\"{}\",\"bytes\":{},\"sha256\":\"{}\"}}",
            escape(&file.path),
            file.bytes,
            escape(&file.sha256)
        ));
    }
    output.push_str("\n  ]\n}\n");
    output
}

pub fn from_json(input: &str) -> Result<Manifest> {
    let mut cursor = Cursor::new(input);
    cursor.expect(b'{')?;
    cursor.field("format")?;
    let format = cursor.number()? as u8;
    cursor.expect(b',')?;
    cursor.field("algorithm")?;
    let algorithm = cursor.string()?;
    cursor.expect(b',')?;
    cursor.field("files")?;
    cursor.expect(b'[')?;
    let mut files = Vec::new();
    if !cursor.consume(b']') {
        loop {
            cursor.expect(b'{')?;
            cursor.field("path")?;
            let path = cursor.string()?;
            cursor.expect(b',')?;
            cursor.field("bytes")?;
            let bytes = cursor.number()?;
            cursor.expect(b',')?;
            cursor.field("sha256")?;
            let sha256 = cursor.string()?;
            cursor.expect(b'}')?;
            files.push(FileRecord {
                path,
                bytes,
                sha256,
            });
            if cursor.consume(b']') {
                break;
            }
            cursor.expect(b',')?;
        }
    }
    cursor.expect(b'}')?;
    cursor.skip_whitespace();
    if !cursor.is_finished() {
        return Err(SentinelError::Manifest(
            "unexpected text after root object".to_owned(),
        ));
    }
    Ok(Manifest {
        format,
        algorithm,
        files,
    })
}

fn escape(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character.is_control() => {
                output.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => output.push(character),
        }
    }
    output
}

struct Cursor<'a> {
    input: &'a [u8],
    position: usize,
}

impl<'a> Cursor<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            position: 0,
        }
    }

    fn field(&mut self, expected: &str) -> Result<()> {
        let actual = self.string()?;
        if actual != expected {
            return Err(SentinelError::Manifest(format!(
                "expected field `{expected}`"
            )));
        }
        self.expect(b':')
    }

    fn string(&mut self) -> Result<String> {
        self.skip_whitespace();
        if self.take() != Some(b'"') {
            return Err(SentinelError::Manifest("expected JSON string".to_owned()));
        }
        let mut output = String::new();
        loop {
            let byte = self
                .take()
                .ok_or_else(|| SentinelError::Manifest("unterminated JSON string".to_owned()))?;
            match byte {
                b'"' => return Ok(output),
                b'\\' => output.push(self.escape_sequence()?),
                0..=31 => {
                    return Err(SentinelError::Manifest(
                        "control character in JSON string".to_owned(),
                    ))
                }
                _ => {
                    let start = self.position - 1;
                    let character = std::str::from_utf8(&self.input[start..])
                        .map_err(|_| {
                            SentinelError::Manifest("invalid UTF-8 in JSON string".to_owned())
                        })?
                        .chars()
                        .next()
                        .ok_or_else(|| SentinelError::Manifest("invalid JSON string".to_owned()))?;
                    output.push(character);
                    self.position = start + character.len_utf8();
                }
            }
        }
    }

    fn escape_sequence(&mut self) -> Result<char> {
        match self.take() {
            Some(b'"') => Ok('"'),
            Some(b'\\') => Ok('\\'),
            Some(b'/') => Ok('/'),
            Some(b'b') => Ok('\u{0008}'),
            Some(b'f') => Ok('\u{000c}'),
            Some(b'n') => Ok('\n'),
            Some(b'r') => Ok('\r'),
            Some(b't') => Ok('\t'),
            Some(b'u') => {
                let digits = (0..4)
                    .map(|_| {
                        self.take().ok_or_else(|| {
                            SentinelError::Manifest("short unicode escape".to_owned())
                        })
                    })
                    .collect::<Result<Vec<u8>>>()?;
                let digits = std::str::from_utf8(&digits)
                    .map_err(|_| SentinelError::Manifest("invalid unicode escape".to_owned()))?;
                let value = u16::from_str_radix(digits, 16)
                    .map_err(|_| SentinelError::Manifest("invalid unicode escape".to_owned()))?;
                char::from_u32(value as u32)
                    .ok_or_else(|| SentinelError::Manifest("invalid unicode escape".to_owned()))
            }
            _ => Err(SentinelError::Manifest("invalid JSON escape".to_owned())),
        }
    }

    fn number(&mut self) -> Result<u64> {
        self.skip_whitespace();
        let start = self.position;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        if start == self.position {
            return Err(SentinelError::Manifest(
                "expected non-negative integer".to_owned(),
            ));
        }
        std::str::from_utf8(&self.input[start..self.position])
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| SentinelError::Manifest("invalid integer".to_owned()))
    }

    fn expect(&mut self, expected: u8) -> Result<()> {
        self.skip_whitespace();
        if self.take() == Some(expected) {
            Ok(())
        } else {
            Err(SentinelError::Manifest(format!(
                "expected `{}`",
                expected as char
            )))
        }
    }

    fn consume(&mut self, expected: u8) -> bool {
        self.skip_whitespace();
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn take(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.position += 1;
        Some(byte)
    }

    fn is_finished(&self) -> bool {
        self.position == self.input.len()
    }
}
