// A chat's ✕ when the hub says the chat is at work though its row did not look so (a message
// waiting in its queue, or between two of its turns): the hub asks to be sure (`chat.close`'s
// NEEDS_CONFIRM), and the shell pane asks the page (`shell.pageMsg {page: "close", msg: {op:
// "confirm", chat, name}}`, a "faustian-page" event from compat.js). The page asks as v2 asks for
// a chat at work ("Durdur ve kapat" or "Vazgeç", v2's ajanlar.js `closeChat`), and a yes closes
// it with its turn stopped (`areaMsg {op: "close", chat, stop: true}`), not a warning that the
// chat did not close. Its words are in the page's language (`<html lang>`).
(() => {
  const F = window.faustianShell;
  const S = window.FaustianStates;
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? {
        title: "Ajan çalışıyor, kapatılsın mı?",
        text: (name) => `${name || "Bu ajan"} şu an çalışıyor. Kapatırsan durur ve yaptığı iş yarıda kalır.`,
        yes: "Durdur ve kapat",
        no: "Vazgeç",
      }
    : {
        title: "The agent is at work. Close it?",
        text: (name) => `${name || "This agent"} is at work now. Closing it stops it, and its work is left half done.`,
        yes: "Stop and close",
        no: "Cancel",
      };
  window.addEventListener("faustian-page", async (e) => {
    const p = e.detail;
    if (!p || p.page !== "close" || !p.msg || p.msg.op !== "confirm" || typeof p.msg.chat !== "string") return;
    const { chat, name } = p.msg;
    const ok = S && (await S.confirm({ title: W.title, text: W.text(name), yes: { text: W.yes, danger: true }, no: W.no }));
    if (ok && F) F.post({ type: "areaMsg", area: "ajanlar", msg: { op: "close", chat, stop: true } });
  });
})();
