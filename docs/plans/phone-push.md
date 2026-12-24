# Phone: remote push for notifications, the Live Activity and the widgets

Status: not built. It needs keys and a service that the owner sets up. This plan is the part of *Notifications without a server that reads them* in `mobile-app.md` that is still open, now that the phone has a Live Activity, widgets and local notifications.

## What works without push (built)

- **Local notifications** (`mobile/src/live/notify.ts`). While the app is in the background and its link to the computer is still alive, the app posts them itself: a permission or a question waits, an agent is done, an agent stopped. They follow the switches in Ayarlar. A permission's notification has *İzin ver* and *Reddet*. Both open the app, which sends the answer once the computer can be reached. *İzin ver* asks for the passcode on a locked phone, and Face ID when the settings say so.
- **The Live Activity** (`mobile/src/live/LiveActivity.tsx`) is started by the app in the foreground and updated while the link is alive. After 10 minutes without an update it is marked as not up to date.
- **The widgets** (`WaitingWidget.tsx`, `AccountsWidget.tsx`) are updated by the app. The waiting widget carries a timeline, so its "2 dk" keeps counting after the app sleeps.

The limit is iOS: a few seconds after the app leaves the screen it is suspended and its socket stops. After that, nothing is told and nothing is updated until the app is opened again. Push closes that gap.

## What the owner sets up

1. **Apple Developer account** (team ID):
   - an **APNs auth key** (`.p8`, with its key ID), for both sandbox and production;
   - App ID `dev.faustian.mobile` with Push Notifications, App Groups (`group.dev.faustian.mobile`) and Time Sensitive Notifications;
   - App ID `dev.faustian.mobile.ExpoWidgetsTarget` (the widget extension) with the same app group.
2. **A Cloudflare account** for the relay Worker (`relay/push/`, as in `mobile-app.md`). Its secrets are `APNS_KEY`, `APNS_KEY_ID`, `APNS_TEAM_ID` and `APNS_TOPIC=dev.faustian.mobile`. Nothing of these goes into the repository or the desktop app.

## What gets built

1. **Relay** (`relay/push/`, a Worker of about 150 lines): `POST /register` returns a relay id and secret for a device token. `POST /send` takes an HMAC-signed request from a computer and forwards it to APNs. Two push types:
   - `alert`: a notification, with an encrypted payload and `mutable-content: 1`;
   - `liveactivity`: topic `dev.faustian.mobile.push-type.liveactivity`.
   It keeps nothing.
2. **Hub** (`extension/remote/`): new calls `pushRegister`, `pushForget` and `liveRegister { activityToken, startToken }`. On the same events the app uses now (`live/model.ts` `notifyEvents`), the hub seals the notification with the per-device push key and sends it through the relay. For the Live Activity it sends an `update` whose `content-state` is `{ name: "FaustianLive", props: "<JSON of LiveProps>" }` (the shape `expo-widgets` expects), at most once every few seconds, and `end` when nothing runs or waits. The model functions in `live/model.ts` move to a module that both the hub and the app can use, so the activity says the same thing either way.
3. **App**:
   - set `enablePushNotifications: true` and `frequentUpdates: true` on the `expo-widgets` plugin;
   - send `getDevicePushTokenAsync()`, the activity's `getPushToken()` and the push-to-start token (`addPushToStartTokenListener`, iOS 17.2) to each paired computer.
   - a **Notification Service Extension** opens the sealed text with the push key, kept in a keychain access group. Expo has no ready module for this extension, so it is a small config plugin with a Swift target. That is the only native code this plan adds.
4. **Answering from the lock screen without opening the app**: once push wakes the app, *Reddet* could run in the background (`opensAppToForeground: false`). *İzin ver* stays in the foreground, so Face ID is asked in the app.

## A privacy question to settle first

A Live Activity push is drawn by the system from its `content-state`. No service extension sees it first, so it cannot be end to end encrypted. Apple and the relay would see what it carries. Two choices:

- send only numbers and neutral words ("2 waiting", "%58", "3 agents working"), and keep names, commands and project titles in the app's own local updates;
- or let the user turn on full text in the activity, with a plain explanation.

The first keeps the "Data Not Collected" label true and is the default this plan proposes.

## Testing

- `xcrun simctl push <device> dev.faustian.mobile payload.apns` delivers a notification to a simulator without APNs. It covers the categories, the actions and the service extension's fallback text.
- The relay and the hub are tested with a fake APNs endpoint, as `mobile-app.md` *CI* describes. A real device with a development build is needed once, for the sandbox APNs path and a Live Activity push.
