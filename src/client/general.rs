use super::Client;
use crate::db::Value;
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn ping(&mut self) -> Result<(), CommandError> {
        self.send_reply(Reply::Simple("PONG".to_string()))
    }

    pub(super) fn echo(&mut self, word: String) -> Result<(), CommandError> {
        self.send_reply(Reply::Bulk(word))
    }

    pub(super) fn type_of(&mut self, key: &str) -> Result<(), CommandError> {
        let db = self.store.db.lock().unwrap();
        let name = match db.value(key) {
            Some(Value::List(_)) => "list",
            Some(Value::Text(_)) => "string",
            Some(Value::Stream(_)) => "stream",
            None => "none",
        };
        drop(db);
        self.send_reply(Reply::Simple(name.to_string()))
    }

    pub(super) fn keys(&mut self, pattern: &str) -> Result<(), CommandError> {
        println!("{}", pattern);
        let reply = match pattern {
            "*" => {
                let db = self.store.db.lock().unwrap();
                let keys = db.get_keys();
                Reply::Array(keys)
            }
            _ => todo!(),
        };
        self.send_reply(reply)?;
        Ok(())
    }
}
