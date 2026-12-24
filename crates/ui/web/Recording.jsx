import Picker from "./Picker";
import { Keyboard, Mic, RotateCcw, Check } from "lucide-react";
import React, { useEffect, useState } from "react";
import { Keys, Modal, invoke, copy } from "./shared";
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

function Shortcut({ config, close, initial, onSave }) {
  const [candidate, setCandidate] = useState(initial),
    [held, setHeld] = useState(""),
    [error, setError] = useState(""),
    [saving, setSaving] = useState(false);
  useEffect(() => {
    invoke("capture_shortcut", { enabled: true }).catch((e) =>
      setError(String(e)),
    );
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("blur", close);
      invoke("capture_shortcut", { enabled: false });
    };
  }, []);
  function modifiers(e) {
    return [
      e.ctrlKey && "Ctrl",
      e.altKey && "Alt",
      e.shiftKey && "Shift",
      e.metaKey && "Super",
    ].filter(Boolean);
  }
  function record(e) {
    if (saving || ["Tab", "Escape"].includes(e.key)) return;
    const mods = modifiers(e);
    if (
      !mods.length &&
      ["Enter", " "].includes(e.key) &&
      e.target.tagName === "BUTTON"
    )
      return;
    e.preventDefault();
    if (e.repeat) return;
    const key = e.code.replace(/^(Key|Digit)/, "");
    setCandidate("");
    setHeld(mods.join("+"));
    setError("");
    if (/^(Control|Alt|Shift|Meta)(Left|Right)$/.test(e.code)) return;
    if (
      !mods.length ||
      !/^([A-Z0-9]|Space|F[1-9]|F1[0-9]|F2[0-4]|Enter|Arrow(Up|Down|Left|Right))$/.test(
        key,
      )
    ) {
      setError(
        "Include a modifier and a letter, digit, function key, arrow, Enter or Space.",
      );
      return;
    }
    setCandidate([...mods, key].join("+"));
  }
  async function save() {
    setSaving(true);
    try {
      await invoke("set_shortcut", { sim: config.sim, value: candidate });
      onSave(candidate);
      close();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }
  return (
    <Modal
      title="Record shortcut"
      close={close}
      className="shortcut-dialog"
      onKeyDown={record}
      onKeyUp={(e) => setHeld(modifiers(e).join("+"))}
    >
      <p>Hold Ctrl, Alt, Shift or Super, then press another key.</p>
      <div
        className={"capture" + (candidate ? " complete" : "")}
        tabIndex={0}
        aria-live="polite"
      >
        {candidate || held ? (
          <div className="keycaps">
            <Keys binding={candidate || held} />
            {!candidate && <span>+</span>}
          </div>
        ) : (
          <>
            <Keyboard />
            <span>Press a key combination</span>
          </>
        )}
      </div>
      <div className="shortcut-meta">
        <small>Current shortcut</small>
        <div>
          <Keys binding={config.shortcut} />
        </div>
      </div>
      {error && <div role="alert">{error}</div>}
      <div className="dialog-actions">
        <button onClick={close}>Cancel</button>
        <button
          className="primary"
          disabled={!candidate || saving}
          onClick={save}
        >
          <Check />
          Save shortcut
        </button>
      </div>
    </Modal>
  );
}

function Guide({ session, toast }) {
  const [selected, select] = useState("");
  const guide =
    selected ||
    (session === "Hyprland"
      ? "Hyprland Lua"
      : guides[session]
        ? session
        : "Wayland");
  const [step, example] = guides[guide];
  return (
    <>
      <Picker
        label="Wayland shortcut guide"
        icon={Keyboard}
        options={Object.keys(guides).map((value) => ({ value, label: value }))}
        value={guide}
        onChange={select}
      />
      <div>
        {step} Add this binding or choose your own keys.
        <code>{example}</code>
        <small>
          Save and reload your configuration. Keep Koeji running and make sure
          koeji is on your PATH.
        </small>
      </div>
      <div className="actions">
        <button onClick={() => copy(example, toast)}>Copy binding</button>
        {guide !== "Wayland" && (
          <button onClick={() => copy("koeji toggle", toast)}>
            Copy toggle command
          </button>
        )}
        <button onClick={() => invoke("open_guide", { guide }).catch(toast)}>
          Open documentation ↗
        </button>
      </div>
    </>
  );
}

export default function Recording({
  config,
  setConfig,
  mic,
  change,
  tools,
  checkTools,
  toast,
}) {
  const [initial, record] = useState(null);
  return (
    <>
      <Picker
        label="Microphone"
        icon={Mic}
        value={mic}
        onChange={change}
        options={[...new Set(["", ...config.mics, mic])].map((value) => ({
          value,
          label: value || "System default",
        }))}
      />
      {config.wayland ? (
        <Guide session={tools.session} toast={toast} />
      ) : (
        <div>
          <div className="field-heading">
            <b>Dictation shortcut</b>
            <button className="link" onClick={() => record("Ctrl+Alt+K")}>
              <RotateCcw />
              Use default
            </button>
          </div>
          <button className="pick record" onClick={() => record("")}>
            <Keyboard />
            <span>
              <Keys binding={config.shortcut} />
            </span>
            Record shortcut
          </button>
          <small>Saved shortcuts apply immediately.</small>
        </div>
      )}
      {tools.session && (
        <div className="row">
          <small>
            {tools.session} ·{" "}
            {tools.missing.length
              ? "Missing desktop tools"
              : "Clipboard and input tools found"}
          </small>
          <button onClick={checkTools}>Check again</button>
        </div>
      )}
      {initial !== null && (
        <Shortcut
          initial={initial}
          close={() => record(null)}
          config={config}
          onSave={(shortcut) => {
            setConfig((c) => ({ ...c, shortcut }));
            toast("Shortcut saved");
          }}
        />
      )}
    </>
  );
}
