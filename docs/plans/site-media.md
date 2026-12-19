# Site media: videos and the simulator screen

The website went out without the four short videos and without the simulator screenshot (see [website.md](website.md), "Screenshots and videos"). This plan adds them.

**Faustian itself gets nothing new.** No encoder, no dependency and no code goes into the app or its build. All of this lives in `site/tools/shots/`, which only runs on a developer's Mac when the images are re-taken.

## What is missing

| Item | Section | Shows |
| --- | --- | --- |
| Video 1, Phone | phone | a permission card answered on the phone; the window's card changes at the same moment, side by side |
| Video 2, Agents together | mcp | one agent asks another; the reply arrives in its chat |
| Video 3, Projects | projects | *Start* on an item, the chat opens in its worktree, *Accept*, the parent turns green |
| Video 4, Simulator | simulators | one click, the build, the app in the preview, a tap |
| `simulator` still | simulators | the preview with a running iOS app and the run card |

## Encoding without installing anything

The machine has no `ffmpeg`, and none is installed for this.

- **Encoder:** the ffmpeg build that Playwright already keeps in `~/Library/Caches/ms-playwright/ffmpeg-*` for its own video recording. The shots tool is a Playwright user already (`playwright-core` is its dev dependency). The tool finds that binary. If it is missing, `npx playwright install ffmpeg` fetches it into the same cache, so it never goes onto the PATH and never into the app.
- **Format: WebM, VP9,** muted, at most 15 seconds and 2 MB, 1280 pixels wide. That build encodes VP9, not H.264, so this replaces the MP4 in website.md. Every current browser plays VP9 WebM, including Safari since 17.4 on macOS and iOS. Older browsers show the WebP poster, which is also what `prefers-reduced-motion` shows.
- **Frames:** CDP's `Page.startScreencast` from the window (the workbench only: no menu bar, no notifications, no other apps) and from the phone page. The frames are JPEGs piped into the encoder (`image2pipe`, `mjpeg`), the same way Playwright records.
- **Side by side (video 1):** a small local page in headless Chrome draws the window frame and the phone frame onto one canvas. The tool screencasts that page, so the encoder still gets a single stream.
- **Poster:** a WebP still of the video's last frame, at 1× and 2×.

## The simulator, with demo data

- **A device of its own.** The tool creates a simulator named `Faustian Shots` with `xcrun simctl create` and deletes it at the end. It never boots, shuts down or touches a simulator that is already running (one usually is: the owner's).
- **A demo app.** `site/tools/shots/demo/ios/` holds a tiny SwiftUI app, "Shop": a product list, a cart badge, one button. Its bundle id is `dev.faustian.demo.shop`, it has no network or accounts, and it is built with `xcodebuild` into the scratch folder.
- **Through Faustian, as a user would.** The scratch copy of the app (the same one `desktop.js` uses, with its own HOME) opens the demo project. The Simulators view picks Xcode as the way to run it. The tool clicks *Run*, waits for the live screen in the preview, and taps the button once. The `simulator` still and video 4 come from that run.
- **Android** is left out: the section names Android as supported, and one platform is enough to show it.

## Checks

- **The leak check runs at every scripted step**, on the DOM text of the workbench, every webview and the phone page, not only before the first frame. A hit stops the recording and deletes the partial file. Pixels are not checked, so the scripts show only demo data.
- **Budgets** in `build.test.js`: each video at most 2 MB and 15 seconds, each poster at most 150 KB.
- **A person watches** every video once before it is committed.

## Steps

1. **Encoder helper** (`shots/video.js`, half a day). Find Playwright's ffmpeg, take frames from a CDP session, write the WebM and its poster. Test: a 3-second recording of a demo page plays in Chrome and Safari and is under budget.
2. **Videos 2 and 3** (half a day). Script them in `desktop.js` with the scripted demo agent and the demo project that already exist.
3. **Video 1** (half a day). Script the phone and the window side by side with the canvas page.
4. **Simulator** (1 day). Demo app, `Faustian Shots` device, the run through the Simulators view, the still and video 4.
5. **Site** (half a day).
   - Add the `<video>` markup (`muted loop playsinline preload="none"`, played only while in view) and posters to the builder.
   - Remove the "text only" fallback from the simulators section.
   - Rebuild, run the headless checks (en/tr/ar/ja), and open a PR.

About 3 days in all. Nothing here changes what users download, so it needs no release: merging deploys the site.
