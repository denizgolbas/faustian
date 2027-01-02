//! The commands this build runs, by their path in [`crate::spec::COMMANDS`]. A command with no
//! handler here is in the tree (help, `help --json`, completion) and says `not-available`
//! (exit 1) when run; the items that bring a noun add its handlers here and nothing else.

use crate::ctx::Ctx;
use crate::exit::CliError;
use clap::ArgMatches;

pub mod complete;
pub mod hub;
pub mod introspect;
pub mod mcp;
pub mod read;
pub mod ui;

/// A command: its matches in, its exit code out (0 unless the command's own table says
/// otherwise, like `status`'s 3). An error is printed by the caller.
pub type Handler = fn(&mut Ctx, &ArgMatches) -> Result<i32, CliError>;

/// The handler of the command at `path`.
pub fn handler(path: &str) -> Option<Handler> {
    Some(match path {
        "status" => read::status,
        "chat list" => read::chat_list,
        "chat show" => read::chat_show,
        "account list" => read::account_list,
        "project list" => read::project_list,
        "perm list" => read::perm_list,
        "mcp clients list" => mcp::clients_list,
        "mcp clients add" => mcp::clients_add,
        "mcp clients remove" => mcp::clients_remove,
        "mcp clients grants" => mcp::clients_grants,
        "completion" => complete::completion,
        "__complete" => complete::complete,
        "hub status" => hub::hub_status,
        "version" => introspect::version,
        "help" => introspect::help,
        "call" => introspect::call,
        "schema" => introspect::schema,
        "ui keymap check" => ui::keymap_check,
        _ => return None,
    })
}
