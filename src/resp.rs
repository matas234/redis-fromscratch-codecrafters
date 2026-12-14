pub enum Reply {
    Simple(&'static str),
    Bulk(String),
    Integer(i64),
    Array(Vec<String>),
    Nested(Vec<Self>),
    Error(&'static str, &'static str),
    NullBulk,
    NullArray,
    Nothing,
}

impl Reply {
    pub fn encode(&self) -> String {
        match self {
            Self::Simple(text) => format!("+{text}\r\n"),
            Self::Bulk(text) => encode_bulk(text),
            Self::Integer(number) => format!(":{number:+}\r\n"),
            Self::Array(items) => encode_array(items),
            Self::Nested(replies) => encode_nested(replies),
            Self::Error(err_type, text) => format!("-{err_type} {text}\r\n"),
            Self::NullBulk => "$-1\r\n".into(),
            Self::NullArray => "*-1\r\n".into(),
            Self::Nothing => String::new(),
        }
    }
}

fn encode_bulk(text: &str) -> String {
    format!("${}\r\n{text}\r\n", text.len())
}

fn encode_array(items: &[String]) -> String {
    let body: String = items.iter().map(|item| encode_bulk(item)).collect();
    format!("*{}\r\n{body}", items.len())
}

fn encode_nested(replies: &[Reply]) -> String {
    let body: String = replies.iter().map(Reply::encode).collect();
    format!("*{}\r\n{body}", replies.len())
}
