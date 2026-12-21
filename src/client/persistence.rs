use crate::client::Client;
use crate::command::ConfigKeys;
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn config_get(
        &mut self,
        keys: ConfigKeys,
    ) -> Result<(), CommandError> {
        let dir_text = self.server.dir.to_string_lossy().into_owned();
        let dir = ["dir".into(), dir_text];
        let file = ["dbfilename".into(), self.server.db_file_name.clone()];
        let items = match keys {
            ConfigKeys::Dir => dir.to_vec(),
            ConfigKeys::DbFileName => file.to_vec(),
            ConfigKeys::Both => [dir, file].concat(),
        };
        self.send_reply(Reply::Array(items))
    }
}
