pub enum Reply {
    Simple(&'static str),
    Bulk(String),
    Integer(i64),
    Array(Vec<String>),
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
