// Tiny CDP helper: node cdp.mjs <port> <urlSubstring> <js-expression>  -> prints result
export async function targets(port){ const r = await fetch(`http://127.0.0.1:${port}/json/list`,{signal:AbortSignal.timeout(1500)}); return r.json(); }
export function connect(wsUrl){
  const ws = new WebSocket(wsUrl); let id=0; const pend=new Map(); const listeners=[];
  ws.onmessage = (e)=>{ const m=JSON.parse(e.data); if(m.id&&pend.has(m.id)){pend.get(m.id)(m);pend.delete(m.id);} else listeners.forEach(f=>f(m)); };
  const ready = new Promise(r=>ws.onopen=r);
  const send=(method,params={},ms=20000)=>new Promise(r=>{const i=++id; pend.set(i,r); ws.send(JSON.stringify({id:i,method,params})); setTimeout(()=>{ if(pend.has(i)){pend.delete(i); r({result:{exceptionDetails:{text:'CDP TIMEOUT '+method}}});} },ms);});
  const evalJs=async(expr)=>{ const m=await send('Runtime.evaluate',{expression:expr,awaitPromise:true,returnByValue:true}); if(m.result?.exceptionDetails) throw new Error(JSON.stringify(m.result.exceptionDetails).slice(0,500)); return m.result?.result?.value; };
  return {ready, send, evalJs, on:(f)=>listeners.push(f), close:()=>ws.close()};
}
if ((process.argv[1]||'').endsWith('cdp.mjs')) {
  const [port, sub, expr] = process.argv.slice(2);
  const t = (await targets(port)).filter(x=>x.url.includes(sub));
  if (!expr) { console.log(JSON.stringify((await targets(port)).map(x=>({type:x.type,url:x.url.slice(0,120),title:x.title})),null,1)); process.exit(0); }
  const c = connect(t[0].webSocketDebuggerUrl); await c.ready; console.log(JSON.stringify(await c.evalJs(expr),null,1)); c.close();
}
