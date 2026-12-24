// Whose model a chat runs, for its logo. Router tools (OpenCode, and DeepSeek, which runs on it) run
// models of many vendors; their chats show the logo of the model's vendor, from the logos Faustian
// already has (media/tools: DeepSeek, Claude for Anthropic, Codex for OpenAI, Gemini for Google, Grok
// for xAI), and the tool's own when the vendor is unknown or has no logo here (Qwen, Kimi, GLM,
// Mistral, MiniMax… for now). Other tools show their own logo. Only plain JavaScript: the editor,
// the hub and the pages use it alike.

/** Tools that run models of other vendors. */
const ROUTERS = ['opencode', 'deepseek'];

/** A model id or name → the logo of its vendor (a file name of media/tools), first match wins. */
const VENDORS = [
  [/deepseek/i, 'deepseek'],
  [/claude|anthropic|\b(opus|sonnet|haiku)\b/i, 'claude'],
  [/\bgpt|openai|codex|\bo[134](-mini)?\b/i, 'codex'],
  [/gemini|google|gemma/i, 'gemini'],
  [/grok|x-?ai\b/i, 'grok'],
];

/** The vendor logo of a model ('deepseek', 'claude', 'codex', 'gemini', 'grok'), or '' when unknown. */
function vendorOf(model) {
  const text = String(model || '');
  if (!text) { return ''; }
  // "opencode/deepseek-v4.1-flash-free": the provider part says little (OpenCode Zen serves many vendors).
  const hit = VENDORS.find(([re]) => re.test(text));
  return hit ? hit[1] : '';
}

/**
 * The logo a chat of `tool` running `model` shows: for a router tool its model's vendor when known,
 * else the tool's own; for other tools always their own.
 */
function logoFor(tool, model) {
  if (!ROUTERS.includes(tool)) { return tool; }
  // A model of no known vendor runs on OpenCode: its logo (also for a DeepSeek card). No model known yet: the tool's own.
  return vendorOf(model) || (model ? 'opencode' : tool);
}

module.exports = { vendorOf, logoFor, ROUTERS };
