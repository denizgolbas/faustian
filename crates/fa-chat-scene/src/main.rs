//! `fa-chat-scene`: the chat pane in a real web view, headless (g3y7t7, Ü0).
//!
//!     fa-chat-scene --media <v2 extension/media> --strings <strings.json> --out <dir>
//!
//! Linux only (WebKitGTK under Xvfb; `ci/run-linux.sh`). One GTK window with the chat island:
//! v2's `chat.js` on bridge v1 (`fa-chat-pane`'s shim), the pane run by `fa-chat-live` against a
//! `faustiand` this binary starts, with a stand-in ACP agent. The scene:
//! 1. the page opens and gets the chat (`sys.ready` → `chat.update {full}`);
//! 2. a message is typed into v2's box and sent with Enter; the answer streams back and is drawn;
//! 3. a half-written message is left in the box, the island is frozen (`sys.visibility
//!    {freezing}` → the page's `sys.stateSave`) and its web view destroyed; a new one is made
//!    with the saved state, and the draft is back in the box, the chat drawn again.
//!
//! Each step is a check line on stdout and in `<out>/scene.json`; screenshots go to `<out>`.

#[cfg(target_os = "linux")]
mod scene;

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "linux")]
    return scene::main();
    #[cfg(not(target_os = "linux"))]
    {
        eprintln!("fa-chat-scene runs on Linux (WebKitGTK); see ci/run-linux.sh");
        std::process::ExitCode::from(2)
    }
}
