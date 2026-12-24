const $ = (id) => document.getElementById(id),
  invoke = window.__TAURI__.core.invoke;
function applyTheme(dark) {
  document.documentElement.classList.toggle("dark", dark);
  $("theme").textContent = dark ? "Light mode" : "Dark mode";
}
applyTheme(
  localStorage.theme
    ? localStorage.theme === "dark"
    : matchMedia("(prefers-color-scheme:dark)").matches,
);
$("theme").onclick = () => {
  const dark = !document.documentElement.classList.contains("dark");
  applyTheme(dark);
  localStorage.theme = dark ? "dark" : "light";
};
let sim = false,
  config,
  previous,
  toastTimer,
  searchTimer,
  revision = 0;
function toast(message) {
  const el = document.querySelector("output");
  el.textContent = message;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), 4000);
}
window.onunhandledrejection = (e) => toast(e.reason);
function node(parent, tag, text) {
  const el = document.createElement(tag);
  if (text != null) el.textContent = text;
  parent.append(el);
  return el;
}
function tab(id) {
  document.querySelectorAll("section").forEach((s) => (s.hidden = s.id !== id));
  document
    .querySelectorAll("nav button")
    .forEach((b) => b.classList.toggle("selected", b.dataset.tab === id));
  $("actions").hidden = id !== "preferences";
  document.querySelector("main").scrollTop = 0;
  if (config) {
    discover();
    refresh();
  }
}
document
  .querySelectorAll("[data-tab]")
  .forEach((b) => (b.onclick = () => tab(b.dataset.tab)));
function category(index) {
  document
    .querySelectorAll("#categories button")
    .forEach((b, i) => b.setAttribute("aria-pressed", String(i === index)));
  document
    .querySelectorAll("#preferences article")
    .forEach((a, i) => (a.hidden = i !== index));
  discover();
}
document
  .querySelectorAll("#categories button")
  .forEach((b, i) => (b.onclick = () => category(i)));
category(0);
$("setup").onclick = () => {
  category(1);
  tab("preferences");
};
$("date").textContent = new Date().toLocaleDateString(undefined, {
  weekday: "long",
  month: "long",
  day: "numeric",
});
for (let i = 0; i < 40; i++) {
  const bar = node($("wave"), "i");
  bar.style.height =
    6 + Math.abs(Math.sin(i * 0.33) * Math.cos(i * 0.13)) * 82 + "%";
  bar.style.animationDelay = -i * 0.11 + "s";
}
async function action(action) {
  const s = await invoke("control", { action });
  if (!s) return;
  $("connection").textContent = s.sim ? "●  Simulator" : "●  Connected";
  $("notice").textContent = s.notice;
  showBinding(s.binding);
  $("copy-last").hidden = ![
    "Ready",
    "Failed",
    "CleanupFailed",
    "MissingTools",
  ].includes(s.state);
  $("state").textContent =
    s.state === "Idle"
      ? "Ready to dictate"
      : s.state === "Ready" && s.sim
        ? "Sample ready"
        : s.label;
  $("toggle").disabled = s.busy && s.state !== "Recording";
  $("toggle").textContent =
    s.state === "Recording" ? "Stop dictation" : "Start dictation";
  $("cancel").hidden = !s.busy;
  $("wave").classList.toggle("busy", s.busy && s.state !== "Recording");
  if (
    previous !== s.state &&
    ["Ready", "Failed", "MissingTools"].includes(s.state)
  )
    checkTools();
  for (const [i, bar] of Array.from($("wave").children).entries()) {
    const shape = Math.abs(Math.sin(i * 0.33) * Math.cos(i * 0.13));
    bar.style.height =
      s.state === "Recording"
        ? 3 + shape * Math.min(90, s.level * 1.5) + "%"
        : 6 + shape * 82 + "%";
  }
  $("wave").style.opacity =
    s.state === "Recording" ? Math.min(1, 0.35 + s.level / 100) : 0.48;
  if (!config || sim !== s.sim) {
    sim = s.sim;
    await load();
  }
  if (previous !== s.state && !s.busy) await refresh();
  previous = s.state;
}
async function poll() {
  try {
    if (!document.hidden) await action("status");
  } catch (e) {
    $("connection").textContent = "●  Offline";
    $("notice").textContent = e;
    $("toggle").disabled = true;
    if (!config) await load().catch(toast);
  } finally {
    setTimeout(
      poll,
      document.hidden ? 2000 : previous === "Recording" ? 180 : 850,
    );
  }
}
for (const id of ["toggle", "cancel", "quit", "copy-last"])
  $(id).onclick = () => action(id);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) {
    action("status");
    if (config) {
      checkTools();
      discover();
      refresh();
    }
  }
});
const paths = {
  keyboard:
    "M2 5h20v14H2zM5 9h1m3 0h1m3 0h1m3 0h1M5 12h1m3 0h1m3 0h1m3 0h1M8 15h8",
  mic: "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0zM5 10a7 7 0 0 0 14 0M12 17v4m-3 0h6",
  clock: "M3 12a9 9 0 1 0 18 0 9 9 0 0 0-18 0M12 7v5l3 2",
  Groq: "M20 12a8 8 0 1 0-8 8h5v-8h-5",
  Gemini: "M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z",
  OpenAI: "M12 2 21 7v10l-9 5-9-5V7zM7 9l5-3 5 3v6l-5 3-5-3z",
  Local: "M3 4h18v13H3zM12 17v4M8 21h8",
  Compatible: "M9 8 4 13l5 5m6-10 5 5-5 5",
  model: "M2 9l10-5 10 5-10 5zM2 14l10 5 10-5",
  edit: "M4 16 17 3l4 4L8 20l-5 1zM14 6l4 4",
  remove: "M4 6h16M9 6V3h6v3m-9 0 1 15h10l1-15",
  arrow: "m6 9 6 6 6-6",
  check: "m4 12 5 5L20 6",
  snippet: "M5 3h14v18H5zM9 8h6M9 12h6M9 16h3",
  dictionary: "M2 5q5-2 10 1 5-3 10-1v15q-5-2-10 0-5-2-10 0zM12 6v14",
};
function icon(name) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  el.setAttribute("viewBox", "0 0 24 24");
  el.setAttribute("class", "symbol");
  el.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(el.namespaceURI, "path");
  path.setAttribute("d", paths[name] || paths.model);
  el.append(path);
  return el;
}
function pickerLabel(btn, label, symbol) {
  btn.replaceChildren(icon(symbol));
  node(btn, "span", label);
  btn.append(icon("arrow"));
  btn.setAttribute("aria-haspopup", "menu");
}
function pick(btn, options, selected, onSelect, search = false) {
  const menu = $("picker"),
    items = $("items"),
    filter = $("filter");
  const rect = btn.getBoundingClientRect();
  const up =
    innerHeight - rect.bottom < 285 && rect.top > innerHeight - rect.bottom;
  menu.style.width = rect.width + "px";
  menu.style.left = rect.left + "px";
  menu.style.top = up ? "auto" : rect.bottom + 5 + "px";
  menu.style.bottom = up ? innerHeight - rect.top + 5 + "px" : "auto";
  menu.style.maxHeight =
    Math.min(330, (up ? rect.top : innerHeight - rect.bottom) - 16) + "px";
  filter.hidden = !search;
  filter.value = "";
  function render() {
    items.replaceChildren();
    for (const { value, label, symbol } of options) {
      if (!label.toLowerCase().includes(filter.value.toLowerCase())) continue;
      const item = node(items, "button");
      item.setAttribute("role", "menuitemradio");
      item.setAttribute("aria-checked", String(value === selected));
      item.append(icon(symbol));
      node(item, "span", label);
      item.title = label;
      if (value === selected) item.append(icon("check"));
      item.onclick = () => {
        menu.hidePopover();
        btn.focus();
        onSelect(value);
      };
    }
    if (!items.children.length) node(items, "small", "No matches");
  }
  filter.oninput = render;
  menu.onkeydown = (e) => {
    const buttons = Array.from(items.querySelectorAll("button"));
    if (e.key === "Enter" && e.target === filter) {
      buttons[0]?.click();
      return;
    }
    if (!buttons.length || !["ArrowDown", "ArrowUp"].includes(e.key)) return;
    e.preventDefault();
    const pos = buttons.indexOf(document.activeElement);
    buttons[
      (pos + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length
    ].focus();
  };
  render();
  menu.showPopover();
  if (search) filter.focus();
  else
    (
      items.querySelector('[aria-checked="true"]') || items.firstElementChild
    )?.focus();
}
window.addEventListener("resize", () => $("picker").hidePopover());
document
  .querySelector("main")
  .addEventListener("scroll", () => $("picker").hidePopover());
const localLabels = [
  ["Whisper Base · multilingual", "Parakeet TDT · 0.6B v3"],
  ["OpenWhispr · 0.8B", "SpeakoFlow Mini · 0.8B", "Qwen 3.5 · 0.8B"],
];
function service(provider, index) {
  return provider === "Compatible" ? (index ? "Rewrite" : "Audio") : provider;
}
function stage(id, index, value) {
  const root = $(id);
  root.cleanup?.();
  root.innerHTML =
    '<div class="field">Provider<button class="provider pick" aria-label="Choose provider"></button></div><label>Full endpoint<input class="endpoint" spellcheck="false"></label><div class="auth"><div class="row"><label for="' +
    id +
    'Key">API key</label><button class="forget delete">Remove saved key</button></div><div class="row"><input type="password" class="key" id="' +
    id +
    'Key" autocomplete="off"><button class="fetch">Refresh models</button></div><small class="source"></small></div><div class="field">Model<button class="models pick" aria-label="Choose model"></button></div><input class="model" placeholder="Enter model ID" aria-label="Custom model ID" spellcheck="false"><small class="note" role="status"></small>';
  const find = (cls) => root.querySelector("." + cls);
  const key = find("key"),
    endpoint = find("endpoint"),
    model = find("model"),
    list = find("models"),
    provider = find("provider"),
    note = find("note");
  let current,
    version = 0,
    timer,
    catalog = [],
    manual = false,
    requested = false;
  const local = () => current === "Local";
  const read = () => ({
    provider: current,
    model: model.value.trim(),
    endpoint: endpoint.value.trim(),
  });
  const saved = () => config.credentials[service(current, index)] || {};
  const validEndpoint = () =>
    current !== "Compatible" ||
    (value.provider === current && value.endpoint === endpoint.value.trim());
  function label(m) {
    if (local()) {
      const i = config.local[index].indexOf(m);
      return localLabels[index][i] || m;
    }
    return m;
  }
  function showModel() {
    model.hidden = !manual;
    pickerLabel(
      list,
      manual ? "Custom model ID" : label(model.value) || "Select a model",
      "model",
    );
    list.title = model.value;
    if (local())
      note.textContent =
        "Local file · " +
        model.value +
        " · Install with scripts/setup-local.py";
  }
  function choose(v) {
    manual = v === null;
    if (!manual) model.value = v;
    showModel();
    if (manual) {
      model.focus();
      model.select();
    }
  }
  list.onclick = () => {
    const allowed =
      local() && index && ["Custom", "Structured"].includes(config.profile.mode)
        ? [config.local[1][2]]
        : catalog;
    const choices = [...new Set([model.value, ...allowed].filter(Boolean))].map(
      (m) => ({ label: label(m), value: m, symbol: "model" }),
    );
    if (!local())
      choices.push({
        label: "Enter a custom model ID",
        value: null,
        symbol: "edit",
      });
    pick(
      list,
      choices,
      manual ? null : model.value,
      (v) => {
        choose(v);
        if (index) updateRewrite();
      },
      choices.length > 7,
    );
  };
  function credentials() {
    const info = saved();
    find("auth").hidden = local();
    find("forget").hidden = !info.saved;
    key.placeholder = validEndpoint()
      ? info.env || info.saved || "Paste API key"
      : "Enter key for this endpoint";
    find("source").textContent = info.env
      ? "Environment key in use. It overrides saved keys."
      : info.saved && validEndpoint()
        ? "Saved in your OS credential store. Paste a new key to replace it."
        : "Keys are stored on this device when you save.";
  }
  function invalidate() {
    version++;
    clearTimeout(timer);
    requested = false;
    catalog = [];
  }
  root.cleanup = invalidate;
  function reset(v) {
    invalidate();
    current = v.provider;
    model.value = v.model;
    manual = !v.model;
    endpoint.value = v.endpoint;
    key.value = "";
    endpoint.parentElement.hidden = current !== "Compatible";
    endpoint.placeholder =
      "https://…/v1/" + (index ? "chat/completions" : "audio/transcriptions");
    pickerLabel(
      provider,
      current === "Compatible" ? "OpenAI compatible" : current,
      current,
    );
    credentials();
    note.textContent = "Paste a key to load your models.";
    if (local()) catalog = config.local[index];
    showModel();
  }
  async function fetchModels() {
    clearTimeout(timer);
    if (local()) return;
    const ticket = ++version;
    requested = true;
    note.textContent = "Loading models…";
    try {
      const results = await invoke("models", {
        stage: read(),
        audio: index === 0,
        key: key.value,
        sim,
      });
      if (ticket !== version) return;
      const speech = (x) => /whisper|transcrib|speech.to.text|\basr\b/i.test(x);
      catalog = results.sort((a, b) =>
        index
          ? Number(speech(a)) - Number(speech(b))
          : Number(speech(b)) - Number(speech(a)),
      );
      if (!model.value) manual = false;
      showModel();
      note.textContent =
        catalog.length +
        " models available. Choose one that supports " +
        (index ? "text generation." : "audio transcription.");
    } catch (e) {
      if (ticket === version)
        note.textContent = e + ". You can enter a custom model ID.";
    }
  }
  root.discover = () => {
    const info = saved();
    if (
      !requested &&
      !local() &&
      validEndpoint() &&
      (info.saved || info.env) &&
      !key.value
    )
      fetchModels();
  };
  root.removed = (name) => {
    if (service(current, index) !== name) return;
    invalidate();
    key.value = "";
    credentials();
    note.textContent = "Saved key removed.";
  };
  find("forget").onclick = async () => {
    const name = service(current, index);
    if (
      !confirm(
        "Remove the saved " +
          name +
          " key from this device? This affects every stage that uses it.",
      )
    )
      return;
    config.credentials = await invoke("remove_key", { name });
    $("audio").removed(name);
    $("rewrite").removed(name);
  };
  find("fetch").onclick = fetchModels;
  key.oninput = () => {
    invalidate();
    if (key.value.trim()) timer = setTimeout(fetchModels, 500);
    else root.discover();
  };
  endpoint.oninput = () => {
    invalidate();
    key.value = "";
    credentials();
    note.textContent =
      "Enter the key for this endpoint, or refresh for public models.";
  };
  provider.onclick = () =>
    pick(
      provider,
      ["Groq", "OpenAI", "Gemini", "Compatible", "Local"].map((v) => ({
        value: v,
        label: v === "Compatible" ? "OpenAI compatible" : v,
        symbol: v,
      })),
      current,
      (v) => {
        if (v === current) return;
        reset(v === value.provider ? value : config.defaults[v][index]);
        if (index) updateRewrite();
        root.discover();
      },
    );
  root.read = read;
  root.setModel = choose;
  reset(value);
}
function discover() {
  if ($("preferences").hidden) return;
  for (const id of ["audio", "rewrite"])
    if (!$(id).closest("article").hidden && !$(id).hidden) $(id).discover?.();
}
function updateRewrite() {
  const p = config.profile;
  const local = $("rewrite").read().provider === "Local";
  if (local && ["Structured", "Custom"].includes(p.mode))
    $("rewrite").setModel(config.local[1][2]);
  $("instruction").hidden =
    p.mode === "Raw" ||
    (local && $("rewrite").read().model !== config.local[1][2]);
}
let rules = [],
  editIndex,
  editing;
function renderRules() {
  $("rules").replaceChildren();
  rules.forEach((r, i) => {
    const el = node($("rules"), "div");
    el.className = "rule";
    el.append(icon(r.kind));
    const trigger = node(el, "b", r.trigger);
    trigger.title = r.trigger;
    node(el, "small", "→");
    const replacement = node(el, "span", r.replacement);
    replacement.title = r.replacement;
    node(el, "small", r.kind);
    const edit = node(el, "button");
    edit.append(icon("edit"));
    edit.title = "Edit " + r.trigger;
    edit.setAttribute("aria-label", edit.title);
    edit.onclick = () => openRule(r.kind, i);
    const del = node(el, "button");
    del.className = "delete";
    del.append(icon("remove"));
    del.title = "Remove " + r.trigger;
    del.setAttribute("aria-label", del.title);
    del.onclick = () => {
      if (confirm("Remove this " + r.kind + "?"))
        saveRules(rules.filter((_, n) => n !== i));
    };
  });
  if (!rules.length)
    node(
      $("rules"),
      "small",
      "Add a spelling correction or a phrase that expands to saved text.",
    );
  preview();
}
async function saveRules(next) {
  await invoke("save_rules", { sim, rules: JSON.stringify(next) });
  rules = next;
  renderRules();
  toast("Vocabulary saved");
}
function openRule(kind, i = -1) {
  editIndex = i;
  editing = kind;
  const snippet = kind === "snippet";
  $("ruleTitle").textContent =
    (i < 0 ? "New " : "Edit ") + (snippet ? "snippet" : "dictionary word");
  $("ruleHelp").textContent = snippet
    ? "Insert this exact text, even with AI rewriting on."
    : "Correct a name or spelling before rewriting. Use a snippet for exact text.";
  $("ruleError").textContent = "";
  $("trigger").placeholder = snippet ? "my signature" : "co jee";
  $("replacement").placeholder = snippet ? "Best regards, …" : "Koeji";
  $("trigger").value = rules[i]?.trigger || "";
  $("replacement").value = rules[i]?.replacement || "";
  $("ruleDialog").showModal();
  $("trigger").focus();
  $("replacement").oninput();
}
$("replacement").oninput = () => {
  const el = $("replacement");
  el.style.height = "auto";
  el.style.height = Math.max(80, el.scrollHeight + 3) + "px";
};
$("ruleForm").onsubmit = async (e) => {
  e.preventDefault();
  const value = {
    kind: editing,
    trigger: $("trigger").value.trim(),
    replacement: $("replacement").value,
  };
  const next = rules.slice();
  if (editIndex < 0) next.unshift(value);
  else next[editIndex] = value;
  $("ruleSave").disabled = true;
  try {
    await saveRules(next);
    $("ruleDialog").close();
  } catch (error) {
    $("ruleError").textContent = error;
  } finally {
    $("ruleSave").disabled = false;
  }
};
$("ruleCancel").onclick = () => $("ruleDialog").close();
for (const kind of ["dictionary", "snippet"])
  $(kind).onclick = () => openRule(kind);
let pending = 0;
async function preview() {
  const input = $("sample").value,
    id = ++pending;
  const text = input
    ? await invoke("preview_rules", {
        rules: JSON.stringify(rules),
        input,
      }).catch(String)
    : "";
  if (id === pending) $("preview").textContent = text;
}
$("sample").oninput = preview;
let liveBinding,
  candidate = "";
function keyCaps(parent, keys) {
  parent.replaceChildren();
  for (const key of keys) node(parent, "kbd", key);
}
function renderShortcut() {
  const button = $("shortcut");
  keyCaps(button, button.value.split("+"));
  node(button, "span", "Record shortcut");
  $("keyHint").textContent = "Saved shortcuts apply immediately.";
}
async function recordShortcut(useDefault) {
  const dialog = $("keyDialog");
  candidate = useDefault ? "Ctrl+Alt+K" : "";
  $("keyError").textContent = "";
  $("applyKey").disabled = !candidate;
  if (candidate) keyCaps($("combo"), candidate.split("+"));
  else $("combo").textContent = "Press a combination…";
  dialog.showModal();
  await invoke("capture_shortcut", { enabled: true });
}
$("shortcut").onclick = () => recordShortcut(false);
$("defaultKey").onclick = () => recordShortcut(true);
$("cancelKey").onclick = () => $("keyDialog").close();
$("keyDialog").onclose = () => invoke("capture_shortcut", { enabled: false });
window.addEventListener("blur", () => {
  if ($("keyDialog").open) $("keyDialog").close();
});
window.addEventListener(
  "keydown",
  (e) => {
    if (!$("keyDialog").open || e.key === "Tab" || e.key === "Escape") return;
    if (
      ["Enter", " "].includes(e.key) &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.shiftKey &&
      !e.metaKey &&
      e.target.tagName === "BUTTON"
    )
      return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.repeat) return;
    const mods = [
      e.ctrlKey && "Ctrl",
      e.altKey && "Alt",
      e.shiftKey && "Shift",
      e.metaKey && "Super",
    ].filter(Boolean);
    const key = e.code.replace(/^(Key|Digit)/, "");
    candidate = "";
    $("applyKey").disabled = true;
    $("keyError").textContent = "";
    keyCaps($("combo"), mods);
    if (/^(Control|Alt|Shift|Meta)(Left|Right)$/.test(e.code)) return;
    if (
      !mods.length ||
      !/^([A-Z0-9]|Space|F[1-9]|F1[0-9]|F2[0-4]|Enter|Arrow(Up|Down|Left|Right))$/.test(
        key,
      )
    ) {
      $("keyError").textContent =
        "Include a modifier and a letter, digit, function key, arrow, Enter or Space.";
      return;
    }
    candidate = [...mods, key].join("+");
    keyCaps($("combo"), [...mods, key]);
    $("applyKey").disabled = false;
  },
  true,
);
$("applyKey").onclick = async () => {
  const value = candidate;
  if (!value) return;
  $("applyKey").disabled = true;
  try {
    await invoke("set_shortcut", { sim, value });
    $("shortcut").value = config.shortcut = value;
    renderShortcut();
    showBinding(value);
    $("keyDialog").close();
    toast("Shortcut saved");
  } catch (e) {
    $("keyError").textContent = e;
    $("applyKey").disabled = false;
  }
};
function showBinding(binding) {
  if (!binding || binding === liveBinding) return;
  liveBinding = binding;
  const hint = $("hint");
  if (binding.includes(" ")) {
    hint.textContent = binding;
    return;
  }
  hint.textContent = "Press ";
  for (const part of binding.split("+")) node(hint, "kbd", part);
  hint.append(" in any text field to start or stop.");
}
const guides = {
  "Hyprland Lua": [
    "Open your Hyprland Lua config, usually ~/.config/hypr/hyprland.lua.",
    'hl.bind("CTRL + ALT + K", hl.dsp.exec_cmd("koeji toggle"))',
  ],
  "Hyprland legacy": [
    "Open ~/.config/hypr/hyprland.conf or your included bindings file.",
    "bind = CTRL ALT, K, exec, koeji toggle",
  ],
  Niri: [
    "Open ~/.config/niri/config.kdl and find the binds block.",
    'Ctrl+Alt+K { spawn "koeji" "toggle"; }',
  ],
  Sway: [
    "Open ~/.config/sway/config or your included bindings file.",
    "bindsym Ctrl+Mod1+k exec koeji toggle",
  ],
  Wayland: [
    "Open the keyboard shortcuts panel for your desktop.",
    "koeji toggle",
  ],
};
function showGuide(name) {
  const [step, example] = guides[name];
  $("guideStep").textContent = step;
  $("bindingText").textContent = example;
  $("guideFinish").textContent =
    "Save and reload your configuration. Keep Koeji running and make sure koeji is on your PATH.";
  $("copyBinding").textContent =
    name === "Wayland" ? "Copy command" : "Copy binding";
  $("copyCommand").hidden = name === "Wayland";
  $("docs").onclick = () => invoke("open_guide", { guide: name });
}
async function copyGuide(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast("Copied");
  } catch {
    const el = $("bindingText");
    if (el.textContent === text) {
      const selection = getSelection();
      selection.selectAllChildren(el);
    }
    toast("Clipboard unavailable. Select the text and press Ctrl+C.");
  }
}
$("copyBinding").onclick = () => copyGuide($("bindingText").textContent);
$("copyCommand").onclick = () => copyGuide("koeji toggle");
let session;
async function checkTools(manual = false) {
  const { session: name, missing } = await invoke("diagnostics");
  if (!name) return;
  $("toolStatus").hidden = false;
  $("dependencies").hidden = !missing.length;
  $("missingTools").replaceChildren();
  for (const message of missing) node($("missingTools"), "li", message);
  $("toolsLabel").textContent =
    name +
    " · " +
    (missing.length
      ? "Missing desktop tools"
      : "Clipboard and input tools found");
  if (manual)
    toast(
      missing.length
        ? "Some tools are still missing"
        : "Desktop tools detected",
    );
  if (name !== session && name !== "X11") {
    const selected = name === "Hyprland" ? "Hyprland Lua" : name;
    choice(
      "compositor",
      Object.keys(guides),
      selected,
      "keyboard",
      (v) => (v === "Wayland" ? "Other Wayland desktop" : v),
      showGuide,
    );
    showGuide(selected);
  }
  session = name;
}
$("refreshTools").onclick = $("checkTools").onclick = () => checkTools(true);
function choice(
  id,
  values,
  current,
  symbol,
  format = (v) => v,
  onChange = () => {},
) {
  const btn = $(id);
  const items = [...new Set([...values, current])].map((v) => ({
    value: String(v),
    label: format(v),
    symbol,
  }));
  const update = (v) => {
    btn.value = String(v);
    pickerLabel(btn, format(v), symbol);
  };
  update(current);
  btn.onclick = () =>
    pick(
      btn,
      items,
      btn.value,
      (v) => {
        update(v);
        onChange(v);
      },
      items.length > 7,
    );
}
async function load() {
  const c = await invoke("load", { sim });
  config = c;
  const p = c.profile;
  $("engine").textContent = p.audio.provider + "  /  " + p.mode;
  $("retention").textContent = "Stored locally for " + c.days + " days";
  choice("mic", ["", ...c.mics], c.mic, "mic", (v) => v || "System default");
  choice("days", [7, 30, 90, 365], c.days, "clock", (v) => v + " days");
  $("shortcut").value = c.shortcut;
  renderShortcut();
  $("wayland").hidden = !c.wayland;
  $("binding").hidden = c.wayland;
  checkTools();
  stage("audio", 0, p.audio);
  stage("rewrite", 1, p.rewrite);
  choice(
    "mode",
    ["Raw", "Clean", "Structured", "Custom"],
    p.mode,
    "edit",
    (v) => v,
    () => $("mode").onchange(),
  );
  $("mode").onchange = () => {
    p.mode = $("mode").value;
    $("rewrite").hidden = $("instruction").hidden = p.mode === "Raw";
    $("prompt").value = p[p.mode.toLowerCase()] || "";
    $("prompt").oninput = () => (p[p.mode.toLowerCase()] = $("prompt").value);
    updateRewrite();
    discover();
  };
  $("mode").onchange();
  rules = JSON.parse(c.rules);
  renderRules();
}
$("reset").onclick = load;
$("save").onclick = async () => {
  const days = Number($("days").value);
  if (
    days < config.days &&
    !confirm("Delete transcripts older than " + days + " days?")
  )
    return;

  $("save").disabled = true;
  try {
    await invoke("save", {
      sim,
      profile: {
        ...config.profile,
        audio: $("audio").read(),
        rewrite: $("rewrite").read(),
      },
      keys: Array.from(document.querySelectorAll(".key"), (k) => k.value),
      mic: $("mic").value,
      days,
    });
    await load();
    await refresh();
    toast("Settings saved");
    await action("status");
  } finally {
    $("save").disabled = false;
  }
};
function rows(target, entries) {
  target.replaceChildren();
  if (!entries.length)
    node(
      target,
      "article",
      $("search").value && !$("library").hidden
        ? "No matching transcripts."
        : "Your first dictation will appear here.",
    );
  for (const e of entries) {
    const el = node(target, "article");
    const meta = node(el, "div");
    meta.className = "row";
    const info = node(
      meta,
      "small",
      e.details
        .split("·")
        .slice(0, 2)
        .map((s) => s.trim())
        .join(" · "),
    );
    info.title = e.details;
    meta.append($("tools").content.cloneNode(true));

    node(el, "p", e.text);
    if (e.raw !== e.text) {
      const d = node(el, "details");
      node(d, "summary", "Original transcript");
      node(d, "p", e.raw);
    }
    meta.querySelector("button").onclick = async () => {
      await navigator.clipboard.writeText(e.text);
      toast("Copied");
    };
    const del = meta.querySelector(".delete");
    del.className = "delete";
    del.onclick = () => {
      if (confirm("Delete this transcript?")) refresh(e.id);
    };
  }
}
async function refresh(remove = null) {
  const request = ++revision;
  const library = !$("library").hidden;
  const data = await invoke("history", {
    sim,
    query: library ? $("search").value : "",
    remove,
  });
  if (request !== revision) return;
  rows(
    library ? $("results") : $("recent"),
    library ? data.rows : data.rows.slice(0, 6),
  );
  $("grid").replaceChildren();
  let total = 0;
  for (const [date, count] of data.grid) {
    const cell = node($("grid"), "i");
    cell.title = date + " · " + count + " words";
    total += count;
    if (count)
      cell.style.background = ["#c0d3c3", "#88ad94", "#53816a", "#315641"][
        Math.min(3, Math.floor(Math.log10(count)))
      ];
  }
  const now = new Date();
  const end = data.grid.length - ((7 - now.getDay()) % 7);
  $("today").textContent = (data.grid[end - 1]?.[1] || 0).toLocaleString();
  $("weekly").textContent = data.grid
    .slice(end - 7, end)
    .reduce((sum, row) => sum + row[1], 0)
    .toLocaleString();
  $("active").textContent = data.grid.filter((row) => row[1] > 0).length;
  $("total").textContent = total.toLocaleString() + " words";
}
$("search").oninput = () => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(() => refresh(), 200);
};
$("clear").onclick = () => {
  if (confirm("Permanently delete all transcripts?")) refresh(0);
};
poll();
