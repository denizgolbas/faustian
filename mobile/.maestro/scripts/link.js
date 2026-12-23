// A fresh pairing link from the fake computer (a code lives two minutes and is used once).
const r = http.get(LINK_URL);
output.pair = json(r.body).app;
