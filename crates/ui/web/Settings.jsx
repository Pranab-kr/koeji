import React, { useEffect, useState } from "react";
import {
  HardDrive,
  Download,
  RefreshCw,
  ShieldCheck,
  Check,
  LoaderCircle,
  Clock,
  Pencil,
  Trash2,
  Monitor,
  CodeXml,
} from "lucide-react";
import { invoke } from "./shared";
import Picker from "./Picker";
import Recording from "./Recording";

function providerIcon(path) {
  return function SymbolIcon() {
    return (
      <svg
        viewBox="0 0 24 24"
        aria-hidden="true"
        fill="none"
        stroke="currentColor"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d={path} />
      </svg>
    );
  };
}
const providers = [
  {
    value: "Groq",
    label: "Groq",
    icon: providerIcon("M20 12a8 8 0 1 0-8 8h5v-8h-5"),
  },
  {
    value: "OpenAI",
    label: "OpenAI",
    icon: providerIcon("M12 2 21 7v10l-9 5-9-5V7zM7 9l5-3 5 3v6l-5 3-5-3z"),
  },
  {
    value: "Gemini",
    label: "Gemini",
    icon: providerIcon("M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z"),
  },
  { value: "Compatible", label: "OpenAI compatible", icon: CodeXml },
  { value: "Local", label: "Local", icon: Monitor },
];
const modelLabels = [
  ["Whisper Base · Multilingual", "Parakeet TDT · 0.6B v3"],
  ["OpenWhispr · 0.8B", "SpeakoFlow Mini · 0.8B", "Qwen 3.5 · 0.8B"],
];
const sizes = [
  [148, 672],
  [529, 542, 533],
];
const groups = ["Recording", "Transcription", "Rewrite", "History"];
const service = (provider, index) =>
  provider === "Compatible" ? (index ? "Rewrite" : "Audio") : provider;
const needsQwen = (mode) => mode === "Structured" || mode === "Custom";
const speech = (id) =>
  Number(/whisper|transcrib|speech.to.text|\basr\b/i.test(id));

function Cloud({ stage, change, token, setToken, config, index, remove }) {
  const { provider, endpoint, model } = stage;
  const info = config.credentials[service(provider, index)] || {};
  const old = index ? config.profile.rewrite : config.profile.audio;
  const compatible = provider === "Compatible";
  const saved =
    !compatible ||
    (old.provider === provider && old.endpoint === endpoint.trim());
  const [models, setModels] = useState([]),
    [note, setNote] = useState(""),
    [refresh, reload] = useState(0);
  const [manual, setManual] = useState(!model);
  const [loading, setLoading] = useState(false);
  useEffect(() => {
    let stale = false;
    setModels([]);
    setNote("");
    setLoading(false);
    if (!refresh && !token.trim() && !(saved && (info.saved || info.env)))
      return;
    const timer = setTimeout(
      async () => {
        setLoading(true);
        setNote("Loading models…");
        try {
          const ids = await invoke("models", {
            stage: { provider, endpoint: endpoint.trim(), model: "lookup" },
            audio: !index,
            key: token,
            sim: config.sim,
          });
          if (stale) return;
          setModels(
            ids.sort((a, b) => (index ? 1 : -1) * (speech(a) - speech(b))),
          );
          setNote(
            ids.length +
              " models available. Choose one that supports " +
              (index ? "text generation." : "audio transcription."),
          );
        } catch (e) {
          if (!stale) setNote(String(e) + ". You can enter a custom model ID.");
        } finally {
          if (!stale) setLoading(false);
        }
      },
      token ? 500 : 150,
    );
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [
    refresh,
    token,
    provider,
    endpoint,
    index,
    config.sim,
    saved,
    info.saved,
    info.env,
  ]);
  const choices = [...new Set([model, ...models].filter(Boolean))].map(
    (id) => ({ value: id, label: id }),
  );
  choices.push({ label: "Enter a custom model ID", value: "", icon: Pencil });
  return (
    <>
      {compatible && (
        <label>
          Full endpoint
          <input
            value={endpoint}
            spellCheck={false}
            onChange={(e) => {
              change({ endpoint: e.target.value });
              setToken("");
              reload(0);
            }}
            placeholder={
              "https://…/v1/" +
              (index ? "chat/completions" : "audio/transcriptions")
            }
          />
        </label>
      )}
      <div>
        <div className="field-heading">
          <label htmlFor="key">API key</label>
          {info.saved && (
            <button
              className="link danger"
              onClick={() => remove(service(provider, index))}
            >
              <Trash2 />
              Remove saved key
            </button>
          )}
        </div>
        <input
          type="password"
          id="key"
          autoComplete="off"
          value={token}
          placeholder={
            saved
              ? info.env || info.saved || "Paste API key"
              : "Enter key for this endpoint"
          }
          onChange={(e) => {
            setToken(e.target.value);
            reload(0);
          }}
        />
        <small>
          {info.env
            ? "Environment key in use. It overrides saved keys."
            : saved && info.saved
              ? "Saved on this device. Paste a new key to replace it."
              : "Keys are stored in your OS credential store when you save."}
        </small>
      </div>
      <div>
        <Picker
          label="Model"
          value={manual ? "" : model}
          options={choices}
          action={
            <button
              className="link"
              aria-label="Refresh models"
              title="Refresh models"
              disabled={loading}
              onClick={() => reload((n) => n + 1)}
            >
              <RefreshCw className={loading ? "spin" : ""} />
              Refresh
            </button>
          }
          onChange={(value) => {
            setManual(!value);
            if (value) change({ model: value });
          }}
        />
        {manual && (
          <input
            autoFocus
            onFocus={(e) => e.target.select()}
            aria-label="Custom model ID"
            placeholder="Enter model ID"
            spellCheck={false}
            value={model}
            onChange={(e) => change({ model: e.target.value })}
          />
        )}
        <small role="status">
          {note || "Paste a key to load models, or enter your own model ID."}
        </small>
      </div>
    </>
  );
}

function Stage({ config, profile, update, index, keys, setKeys, remove }) {
  const name = index ? "rewrite" : "audio";
  const stage = profile[name],
    { provider, model } = stage;
  const setToken = (value) =>
    setKeys(keys.map((key, i) => (i === index ? value : key)));
  function change(patch) {
    const next = { ...stage, ...patch };
    if (index && next.provider === "Local" && needsQwen(profile.mode))
      next.model = config.local[1][2];
    update({ [name]: next });
  }
  function select(value) {
    const old = config.profile[name];
    change(value === old.provider ? old : config.defaults[value][index]);
    setToken("");
  }
  const files = config.local[index],
    installed = config.installed.includes(model);
  return (
    <>
      <Picker
        label="Provider"
        options={providers}
        value={provider}
        onChange={select}
      />
      {provider === "Local" ? (
        <>
          <Picker
            label="Model"
            options={files
              .map((file, i) => ({
                value: file,
                label: modelLabels[index][i],
                detail: sizes[index][i] + " MB",
              }))
              .filter(
                (o) =>
                  !index ||
                  !needsQwen(profile.mode) ||
                  o.value === config.local[1][2],
              )}
            value={model}
            onChange={(model) => change({ model })}
          />
          <div className="local">
            {installed ? <ShieldCheck /> : <HardDrive />}
            <div>
              <b>{installed ? "Local files found" : "Set up on this device"}</b>
              <small>
                {installed
                  ? "Saving checks the runtime and verifies model files."
                  : "Koeji downloads the runtime and selected model when you save. Internet required for setup."}{" "}
                {index
                  ? "Rewriting runs on this device."
                  : "Transcription runs on this device."}
              </small>
            </div>
          </div>
        </>
      ) : (
        <Cloud
          key={provider}
          {...{ stage, change, config, index, setToken, remove }}
          token={keys[index]}
        />
      )}
    </>
  );
}

function initial(c) {
  return { profile: c.profile, mic: c.mic, days: c.days };
}
const trimStage = (s) => ({
  ...s,
  model: s.model.trim(),
  endpoint: s.endpoint.trim(),
});
export default function Settings({
  visible,
  category,
  setCategory,
  config,
  setConfig,
  load,
  toast,
  tools,
  checkTools,
}) {
  const [draft, setDraft] = useState(() => initial(config)),
    [keys, setKeys] = useState(["", ""]);
  const [progress, setProgress] = useState(""),
    [error, setError] = useState("");
  const { profile, mic, days } = draft;
  const { audio, rewrite, mode } = profile;
  const prompt = mode.toLowerCase(),
    qwen = config.local[1][2];
  const active = [audio, mode !== "Raw" && rewrite].filter(
    (s) => s.provider === "Local",
  );
  const missing = active.filter((s) => !config.installed.includes(s.model));
  const reset = () => {
    setDraft(initial(config));
    setKeys(["", ""]);
    setError("");
  };
  useEffect(reset, [config.profile]);
  function edit(patch) {
    setDraft({ ...draft, ...patch });
    setError("");
  }
  const update = (patch) => edit({ profile: { ...profile, ...patch } });
  function selectMode(next) {
    let model = rewrite.model;
    if (rewrite.provider === "Local") {
      if (needsQwen(next)) model = qwen;
      else if (needsQwen(mode)) model = config.local[1][0];
    }
    update({ mode: next, rewrite: { ...rewrite, model } });
  }
  async function remove(name) {
    if (
      !confirm(
        "Remove the saved " +
          name +
          " key from this device? This affects every stage that uses it.",
      )
    )
      return;
    try {
      const credentials = await invoke("remove_key", { name });
      setConfig((c) => ({ ...c, credentials }));
      setKeys(
        keys.map((k, i) =>
          service((i ? rewrite : audio).provider, i) === name ? "" : k,
        ),
      );
      toast("Saved key removed");
    } catch (e) {
      toast(e);
    }
  }
  async function save() {
    if (
      progress ||
      (days < config.days &&
        !confirm("Delete transcripts older than " + days + " days?"))
    )
      return;
    setError("");
    setProgress("Saving settings…");
    let pending = true;
    try {
      const channel = new window.__TAURI__.core.Channel();
      channel.onmessage = (value) => {
        if (pending) setProgress(value);
      };
      await invoke("save", {
        sim: config.sim,
        profile: {
          ...profile,
          audio: trimStage(audio),
          rewrite: trimStage(rewrite),
        },
        keys,
        mic,
        days,
        progress: channel,
      });
      setKeys(["", ""]);
      await load();
      toast(
        active.length
          ? "Local setup complete. Settings saved."
          : "Settings saved",
      );
    } catch (e) {
      setError(String(e));
      toast("Could not save settings. Your selections are still available.");
    } finally {
      pending = false;
      setProgress("");
    }
  }
  const stageProps = { config, profile, update, keys, setKeys, remove };
  return (
    <section hidden={!visible}>
      <div className="tabs">
        {groups.map((g) => (
          <button
            key={g}
            aria-pressed={category === g}
            onClick={() => setCategory(g)}
          >
            {g}
          </button>
        ))}
      </div>
      <fieldset disabled={!!progress}>
        <article key={category} className="fields">
          <h3>{category === "History" ? "Local history" : category}</h3>
          {category === "Recording" && (
            <Recording
              {...{ config, setConfig, mic, tools, checkTools, toast }}
              change={(mic) => edit({ mic })}
            />
          )}
          {category === "Transcription" && visible && (
            <Stage {...stageProps} index={0} />
          )}
          {category === "Rewrite" && visible && (
            <>
              <Picker
                label="Rewrite style"
                icon={Pencil}
                options={["Raw", "Clean", "Structured", "Custom"].map(
                  (value) => ({ value, label: value }),
                )}
                value={mode}
                onChange={selectMode}
              />
              {mode === "Raw" ? (
                <small>
                  Keep the original transcription and vocabulary replacements.
                  No rewrite model is used.
                </small>
              ) : (
                <>
                  <Stage {...stageProps} index={1} />
                  {(rewrite.provider !== "Local" || rewrite.model === qwen) && (
                    <label>
                      Instructions
                      <textarea
                        rows="5"
                        value={profile[prompt]}
                        onChange={(e) => update({ [prompt]: e.target.value })}
                      />
                    </label>
                  )}
                </>
              )}
            </>
          )}
          {category === "History" && (
            <>
              <Picker
                label="Keep transcripts for"
                icon={Clock}
                options={[7, 30, 90, 365].map((value) => ({
                  value,
                  label: value + " days",
                }))}
                value={days}
                onChange={(days) => edit({ days })}
              />
              <small>
                Older transcripts are removed automatically. History is stored
                unencrypted on this device.
              </small>
            </>
          )}
        </article>
      </fieldset>
      <div className="save">
        {error && <div role="alert">{error}</div>}
        {progress ? (
          <div className="actions" role="status">
            <LoaderCircle className="spin" />
            {progress}
          </div>
        ) : (
          <div className="row">
            <small>
              {missing.length > 0 &&
                missing.length +
                  " local model" +
                  (missing.length === 1 ? "" : "s") +
                  " to install"}
            </small>
            <div className="actions">
              <button onClick={reset}>Discard changes</button>
              <button className="primary" onClick={save}>
                {error ? (
                  <>
                    <RefreshCw />
                    Retry
                  </>
                ) : missing.length ? (
                  <>
                    <Download />
                    Set up & save
                  </>
                ) : (
                  <>
                    <Check />
                    Save changes
                  </>
                )}
              </button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
