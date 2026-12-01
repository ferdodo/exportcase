pub enum CliCommand {
    Check {
        directory: Option<String>,
        files: Option<Vec<String>>,
        json: bool,
    },
    Format {
        directory: Option<String>,
        files: Option<Vec<String>>,
    },
}

pub struct CustomCommand {
    pub command: CliCommand,
} 