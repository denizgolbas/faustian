//! The commands this build runs, by their path in [`crate::spec::COMMANDS`]. A command with no
//! handler here is in the tree (help, `help --json`, completion) and says `not-available`
//! (exit 1) when run; the items that bring a noun add its handlers here and nothing else.

use crate::ctx::Ctx;
use crate::exit::CliError;
use clap::ArgMatches;

pub mod hub;
pub mod introspect;
pub mod ui;

/// A command: its matches in, its exit code out (0 unless the command's own table says
/// otherwise, like `status`'s 3). An error is printed by the caller.
pub type Handler = fn(&mut Ctx, &ArgMatches) -> Result<i32, CliError>;

/// The handler of the command at `path`.
pub fn handler(path: &str) -> Option<Handler> {
    Some(match path {
        "status" => hub::status,
        "hub status" => hub::hub_status,
        "version" => introspect::version,
        "help" => introspect::help,
        "call" => introspect::call,
        "schema" => introspect::schema,
        "ui keymap check" => ui::keymap_check,
        _ => return None,
    })
}
