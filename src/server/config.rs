use std::path::PathBuf;

pub struct ServerConfig {
    /// The base directory where Redis stores its data files
    pub dir: PathBuf,
    pub db_file_name: String,
    /// Controls whether AOF persistence is enabled or disabled
    pub append_only: bool,
    /// The subdirectory under dir where AOF and manifest files are stored
    pub append_dir_name: PathBuf,
    /// The name of the append-only file that records write operations
    pub append_file_name: PathBuf,
    /// How often buffered writes are flushed to the AOF file on disk
    pub append_fsync: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            //
            dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            db_file_name: String::from("dump.rdb"),
            append_only: false,
            append_dir_name: PathBuf::from("appendonlydir"),
            append_file_name: PathBuf::from("appendonly.aof"),
            append_fsync: String::from("everysec"),
        }
    }
}
