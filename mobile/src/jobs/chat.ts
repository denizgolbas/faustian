// A chat read from the jobs and code screens, without taking it over from the chat screen: the hub
// keeps one follow per phone and chat (remote/hub.js), so an unfollow from here would also stop
// the chat screen's updates. `keep` follows for as long as the screen is open (the chat screen is
// not under it); otherwise the chat is read once and let go at once.
import { useCallback, useEffect, useState } from 'react';
import { apply, EMPTY, type Chat } from '../chat/model';
import { useLink } from '../state';

export function useChatRead(key: string | null, keep: boolean, again = 0): Chat | null {
  const { connection, status, onUpdate } = useLink();
  const [chat, setChat] = useState<Chat | null>(null);
  const read = useCallback(() => {
    if (!connection || status !== 'online' || !key) { return () => {}; }
    const stop = onUpdate(key, (msg) => setChat((prev) => apply(prev || EMPTY, msg)));
    // The whole chat comes before the reply to `follow`.
    connection.request({ t: 'follow', chat: key }, 15000).then(() => {
      if (!keep) { stop(); connection.send({ t: 'unfollow', chat: key }); }
    });
    return () => { stop(); if (keep) { connection.send({ t: 'unfollow', chat: key }); } };
  }, [connection, status, key, keep, onUpdate]);
  useEffect(() => read(), [read, again]);
  return chat;
}
