# HUB-01: ajanların MCP yetenekleri (ACP `initialize`)

Kaynak: deneme `nbhdjh` (S5), `spikes/nbhdjh/probe/hub01-probe.js`. Tarih: 2026-12-24, macOS arm64.

Her araç v2'nin başlattığı gibi ACP kipinde başlatıldı (`extension/core/agents.js` `TOOLS` ve `commandFor`), ama **boş bir HOME ve boş hesap klasörüyle** (CLAUDE_CONFIG_DIR, CODEX_HOME, GEMINI_CLI_HOME, GROK_HOME, XDG_*). Yalnız `initialize` gönderildi: oturum, istem ya da oturum açma yok; süreç hemen kapatıldı. Süre sütunu yük altındaki bir makinede ölçüldü (yük ortalaması ~150), açılış hızı için kullanılmamalı.

| Araç | CLI sürümü | ACP yolu | ACP sürümü | agentInfo | mcp `http` | mcp `sse` | mcp `acp` | `loadSession` | Not |
|---|---|---|---|---|---|---|---|---|---|
| Claude Code | 2.1.337 (Claude Code) | claude-agent-acp 0.116.0 | 1 | @agentclientprotocol/claude-agent-acp 0.116.0 | ✓ | ✓ | ✓ | ✓ | 30964 ms; mcpCapabilities = `{"http":true,"sse":true,"acp":true}` |
| Codex | codex-cli 0.174.0 | codex-acp 2.13.0 | 1 | @agentclientprotocol/codex-acp 2.13.0 | ✓ | ✗ | ✓ | ✓ | 27481 ms; mcpCapabilities = `{"acp":true,"http":true,"sse":false}` |
| Gemini CLI | 0.72.1 ¹ | native `--acp` | 1 | gemini-cli 0.72.1 | ✓ | ✓ | ✗ | ✓ | 100819 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| Grok | grok 1.0.106 (f5c6f2a85b5a) [stable] | native `agent stdio` | 1 | — | ✓ | ✓ | ✗ | ✓ | 17570 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| OpenCode | 1.19.6 | native `acp` | 1 | OpenCode 1.19.6 | ✓ | ✓ | ✗ | ✓ | 41813 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| DeepSeek (on OpenCode) | 1.19.6 ¹ | native `acp` + DeepSeek model | 1 | OpenCode 1.19.6 | ✓ | ✓ | ✗ | ✓ | 92958 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| Antigravity | (not run) | native `acp` | — | — | — | — | — | — | not started: owner rule (never use the Antigravity account; its sign-in is in the system keyring, which an empty HOME does not hide) |

¹ `--version` bu koşuda yük yüzünden 20 sn'de yanıt vermedi; bu iki sürüm elle yazıldı: aynı gün ayrı bir `--version` çağrısından ve `initialize` yanıtındaki `agentInfo`'dan.

Okuma:
- `acp: true`: Claude (claude-agent-acp) ve **Codex (codex-acp)**. MCP-over-ACP ile sohbet başına ek süreç yok. Plan (05-deep §1) codex-acp'yi "bilinmiyor" diye bırakmıştı; o boşluk kapandı.
- `http: true`, `acp` yok: Gemini CLI, Grok, OpenCode, DeepSeek. Streamable HTTP ile yine sohbet başına ek süreç yok.
- Yalnız stdio isteyen araç yok. `faustian-mcp stdio` rölesi bugün yalnız dış istemciler için gerekli.
- Seçim kuralı (05-deep §5.1) değişmeden geçerli: önce `acp`, sonra `http`, sonra `stdio`.
- **Codex bir kez başlatıldı:** `codex-acp` üstünden, boş `CODEX_HOME` ve boş HOME ile, yalnız `initialize`; oturum açılmadı, hesap kullanılmadı. Sahibin kuralı Codex'i hiç kullanmamak olduğu için betik artık Codex'i atlıyor; tablodaki Codex satırı bu tek koşudan.
- Antigravity başlatılmadı: oturumu sistem anahtar zincirinde (boş HOME gizlemez) ve sahibin kuralı ajanların Antigravity hesabını kullanmaması. Sahip kendi makinesinde betikte `skip`'i kaldırıp bir kez koşabilir.
