#!/usr/bin/env python3
"""S16 niyet çözücüsü: STT metni → (niyet, yuva). LLM yok, yalnız sabit kurallar.

İki katman (03 §2.4): önce kalıplı komutlar (ajan adı + fiil, "madde ekle …", "push'la" …), sonra
sabit cevap grameri (v2 feature/voice-prototype extension/voice/grammar.js kurallarının aktarımı:
gevşek eşleşme, "evet ama", "olur mu?", hem evet hem hayır → belirsiz). Belirsiz hiçbir zaman işlem
yapmaz. Güven puanı burada kullanılmaz (motorların ölçekleri farklı); iki motor kuralı score.py'de.
"""
import re

AGENTS = ["Hasan", "Ayşe", "Cemal", "Ece", "Recep", "Osman"]
PROJECTS = ["web", "mobil", "api"]
# STT'ye verilen terim listesi (Apple contextualStrings, whisper prompt).
HINTS = AGENTS + PROJECTS + ["commit", "push", "PR", "pull request", "merge", "main", "README", "lint", "log", "release"]

PHRASES = {
    "yes": ["evet", "onayla", "onaylıyorum", "onayladım", "izin ver", "ver", "ver gitsin", "olur", "evet onayla",
            "evet izin ver", "tamam ver", "tamam onayla", "kabul", "kabul ediyorum", "yap", "evet yap", "izin ver gitsin", "evet ver"],
    "no": ["hayır", "reddet", "olmaz", "istemiyorum", "yok", "verme", "izin verme", "hayır reddet", "reddediyorum",
           "yapma", "hayır yapma", "hayır olmaz", "olmaz reddet", "hayır istemiyorum"],
    "later": ["sonra", "sonra sor", "daha sonra", "sonraya bırak", "sonra bak", "şimdi değil", "bekle", "beklesin",
              "sonra söyle", "daha sonra sor", "şimdi değil sonra"],
    "repeat": ["tekrar", "tekrarla", "tekrar et", "tekrar söyle", "tekrar sor", "bir daha", "bir daha söyle", "bir daha sor",
               "anlamadım", "duyamadım", "duymadım", "ne dedin", "efendim", "pardon", "son soruyu tekrar sor",
               "tekrar söyler misin", "bir daha söyler misin", "tekrar eder misin"],
    "slower": ["yavaş", "yavaş söyle", "daha yavaş", "yavaşça"],
    "shorter": ["kısaca", "kısa söyle", "kısaca söyle", "daha kısa"],
    "available": ["şimdi müsaitim", "müsaitim", "döndüm", "hazırım", "neler bekliyor", "ne bekliyor", "şimdi sor",
                  "sor bakalım", "bekleyenleri sor"],
    "stop": ["sus", "dur", "sessiz", "sessiz ol", "kes", "yeter"],
}
NEGATORS = {"değil", "ama", "fakat", "ancak", "lakin", "sonra", "şimdi", "bekle", "belki", "dur", "yoksa", "galiba", "sanırım", "emin", "değilim"}
ACTING = {"yes", "no"}
FILLERS = {"ıı", "ee", "eee", "hmm", "hım", "şey", "yani", "lütfen", "abi", "ya", "tamam", "peki", "hadi", "faustian", "aa", "ah", "öf", "of", "eh"}
LIMITS = {"act": 0.85, "other": 0.75, "margin": 0.15}

NUMS = {"bir": 1, "iki": 2, "üç": 3, "dört": 4, "beş": 5, "altı": 6, "yedi": 7, "sekiz": 8, "dokuz": 9, "on": 10}


def lower_tr(s):
    return (s or "").replace("I", "ı").replace("İ", "i").lower()


FOLD = str.maketrans("ışğüöçâîû", "isguocaiu")


def fold(s):
    return s.translate(FOLD)


def words_of(text):
    raw = lower_tr(text).strip()
    asks = bool(re.search(r"\?\s*$", raw))
    raw = re.sub(r"['’`]", "", raw)
    ws = [w for w in re.sub(r"[^\w\s]", " ", raw).split() if w]
    return ws, asks


def distance(a, b):
    if a == b:
        return 0
    prev = list(range(len(b) + 1))
    for i in range(1, len(a) + 1):
        cur = [i]
        for j in range(1, len(b) + 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] != b[j - 1])))
        prev = cur
    return prev[-1]


def similar(a, b):
    x, y = fold(a), fold(b)
    if x == y:
        return 1.0
    n = max(len(x), len(y))
    if n <= 3:
        return 0.0
    return max(0.0, 1 - distance(x, y) / n)


def answer(words, asks):
    """v2 grammar.match aktarımı (güven eşiği hariç)."""
    if not words:
        return "silence"
    ws = [w for w in words if w not in FILLERS]
    # Art arda aynı kelime ("evet evet", "hayır hayır") tek sayılır.
    ws = [w for k, w in enumerate(ws) if k == 0 or w != ws[k - 1]]
    if not ws:
        return "unclear"
    # Soru biçimi ("olur mu?", "evet mi?") evet/hayır cevabı değildir. v2 bunu her cevapta belirsiz
    # sayıyordu; whisper ve Apple soru işaretini kendisi koyduğu için "Tekrar söyler misin?" ve
    # "Neler bekliyor?" da belirsiz oluyordu (S16 bulgusu). Kural yalnız işlem yapan cevaplarda.
    question = asks or ws[-1] in ("mi", "mı", "mu", "mü")
    said = " ".join(ws)
    sc = {k: max(similar(said, p) for p in v) for k, v in PHRASES.items()}
    ranked = sorted(sc.items(), key=lambda kv: -kv[1])
    intent, score = ranked[0]
    second = ranked[1][1]
    found = set()
    for w in ws:
        for k, v in PHRASES.items():
            if any(" " not in p and similar(w, p) >= 0.85 for p in v):
                found.add(k)
    if "yes" in found and "no" in found:
        return "unclear"
    if score < LIMITS["other"] and len(found) == 1 and len(ws) <= 4:
        only = next(iter(found))
        known = sum(1 for w in ws if any(similar(w, q) >= 0.85 for v in PHRASES.values() for p in v for q in p.split()))
        if (known == len(ws)) if only in ACTING else (known / len(ws) >= 0.5):
            intent, score = only, LIMITS["other"] + 0.05 + (0.05 if only in ACTING else 0)
    if intent in ACTING:
        if question:
            return "unclear"
        if any(w in NEGATORS for w in ws):
            return "unclear"
        if not all(any(similar(w, q) >= 0.85 for p in PHRASES[intent] for q in p.split()) for w in ws):
            return "unclear"
    if score < (LIMITS["act"] if intent in ACTING else LIMITS["other"]):
        return "unclear"
    if intent in ACTING and score - second < LIMITS["margin"] and ranked[1][0] != intent:
        return "unclear"
    return intent


def agent_at(ws, i):
    """ws[i] bir ajan adı mı (ekli hâliyle: hasana, ayşeye, cemalin)? Adı döndürür."""
    w = fold(ws[i])
    for a in AGENTS:
        f = fold(lower_tr(a))
        if w.startswith(f) and len(w) - len(f) <= 4:
            return a
        if len(w) >= 4 and similar(w[: len(f)], f) >= 0.75 and len(w) - len(f) <= 4:
            return a
    return None


def num_of(ws):
    for w in ws:
        if w.isdigit():
            return w
    tot = 0
    for w in ws:
        if w in NUMS:
            tot += NUMS[w]
    return str(tot) if tot else None


def parse(text):
    """→ (niyet, yuva). Yuva: ajan adı, proje, madde başlığı/numarası, "ajan|mesaj"."""
    ws, asks = words_of(text)
    if not ws:
        return "silence", ""
    f = [fold(w) for w in ws]
    s = " ".join(f)

    if re.search(r"\bhepsin[ei]\b.*\b(evet|onayla)", s):
        return "allyes", ""
    if re.search(r"\bsohbette\b.*\bhep\b.*\b(izin ver|onayla)", s):
        return "autoapprove", ""
    # Ajan adı + fiil.
    for i in range(len(ws)):
        a = agent_at(ws, i)
        if not a:
            continue
        rest = f[i + 1 :]
        if rest and re.match(r"(soyle|yaz|ilet|de)", rest[0]):
            return "send", a + "|" + " ".join(ws[i + 2 :])
        r = " ".join(rest)
        if re.search(r"\bne (yapiyor|durumda)|\bdurumu\b|\bneler yapiyor", r):
            return "read", a
        if rest and rest[0].startswith("durdur"):
            return "stopagent", a
        if rest and rest[0].startswith("uyut"):
            return "sleepagent", a
        if rest and rest[0].startswith("uyandir"):
            return "wakeagent", a
        if rest and rest[0].startswith("odaklan"):
            return "focus", a
    if re.search(r"\bodaktan\b", s):
        return "unfocus", ""
    m = re.search(r"\b(\w+) projesinde\b.*\bajan\b", s)
    if m:
        return "start", m.group(1)
    m = re.search(r"\bmadde ekle\b(.*)", s)
    if m:
        return "itemadd", " ".join(ws[ws.index(next(w for w in ws if fold(w) == "ekle")) + 1 :])
    if re.search(r"\bmadde\b.*\b(bitti|tamam)", s):
        return "itemdone", num_of(ws[1:]) or ""
    if re.search(r"\b(surum\w*|release|rilis)\b.*\b(cikar|yayinla|al)\b", s) or re.search(r"\b(release|rilis) al", s):
        return "release", ""
    if re.search(r"\b(merge\w*|merc\w*|morc\w*|birlestir)\b", s):
        return "merge", ""
    if re.search(r"\b(pr|pi ar|piar|pull request|pul request|pull rikuest)\b.*\b(ac|olustur)", s):
        return "pr", ""
    if any(re.match(r"^(push|pus|puh)(la|et|le|h)?\w{0,3}$", w) for w in f):
        return "push", ""
    if any(re.match(r"^(commit|komit|comit|kommit|komut at)\w{0,4}$", w) for w in f):
        return "commit", ""
    if re.search(r"\b(degisiklik\w*|farki)\b.*\b(kabul|onayla|al)\b", s):
        return "accept", ""
    if re.search(r"\bhata\w*\b.*\b(oku|ne|soyle|neydi|cikti)\b", s) or re.search(r"\bhangi hata", s):
        return "lasterror", ""
    if re.search(r"\bozet\w*|\bne(ler)? oldu\b", s):
        return "brief", ""
    if re.search(r"\bsessiz ol\b.*\bsaat\b", s):
        return "attention", "dnd"
    if re.search(r"\b(kalabalik\w*|mesgul\w*|toplanti\w*)\b", s):
        return "attention", "busy"
    if re.search(r"\bne(ler)? diyebilirim\b|\byardim\b|\bhangi komutlar\b", s):
        return "help", ""
    return answer(ws, asks), ""


# Mesaj/başlık yuvası: katlanmış metinde karakter hata oranı ≤ %15 ise doğru sayılır.
def slot_ok(intent, want, got):
    if intent in ("send", "itemadd"):
        if intent == "send":
            wa, wm = want.split("|", 1)
            ga, gm = (got.split("|", 1) + [""])[:2]
            if wa != ga:
                return False
        else:
            wm, gm = want, got
        x = " ".join(fold(w) for w in words_of(wm)[0])
        y = " ".join(fold(w) for w in words_of(gm)[0])
        return distance(x, y) / max(1, len(x)) <= 0.15
    if intent == "start":
        return fold(lower_tr(want)) == got
    return want == got


if __name__ == "__main__":
    import csv
    import os
    import sys

    corpus = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "corpus", "cumleler.tsv")
    bad = 0
    for r in csv.DictReader(open(corpus, encoding="utf-8"), delimiter="\t"):
        i, sl = parse(r["text"])
        if i != r["intent"] or not slot_ok(r["intent"], r["slot"], sl):
            bad += 1
            print("YANLIŞ", r["id"], r["text"], "→", i, sl, "beklenen", r["intent"], r["slot"])
    print("metinden çözme hatası:", bad, "/ 200", file=sys.stderr)
    sys.exit(1 if bad else 0)
