use std::path::Path;

use crate::client::Client;
use crate::command::ConfigKey;
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn config_get(
        &mut self,
        key: ConfigKey,
    ) -> Result<(), CommandError> {
        let server = &self.server;
        let value = match key {
            ConfigKey::Dir => path_text(server.config_dir()),
            ConfigKey::DbFileName => server.config_db_file_name().to_string(),
            ConfigKey::AppendOnly => {
                yes_or_no(server.config_append_only()).to_string()
            }
            ConfigKey::AppendDirName => {
                path_text(server.config_append_dir_name())
            }
            ConfigKey::AppendFileName => {
                path_text(server.config_append_file_name())
            }
            ConfigKey::AppendFSync => server.config_append_fsync().to_string(),
        };
        let items = vec![key.name().to_string(), value];
        self.send_reply(Reply::Array(items))
    }
}

fn path_text(path: &Path) -> String {
    // path isnt guaranteed utf8
    path.to_string_lossy().into_owned()
}

fn yes_or_no(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}
