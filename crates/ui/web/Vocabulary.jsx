import React, { useState, useEffect } from "react";
import { Pencil, Trash2, Plus, ArrowRight } from "lucide-react";
import { Modal, IconButton, invoke } from "./shared";

export default function Vocabulary({ config, setConfig, toast }) {
  const [editing, edit] = useState(null),
    [sample, setSample] = useState(""),
    [preview, setPreview] = useState("");
  const [saving, setSaving] = useState(false),
    [error, setError] = useState("");
  const rules = JSON.parse(config.rules);
  useEffect(() => {
    let stale = false;
    if (sample)
      invoke("preview_rules", { rules: config.rules, input: sample })
        .catch(String)
        .then((text) => {
          if (!stale) setPreview(text);
        });
    else setPreview("");
    return () => {
      stale = true;
    };
  }, [sample, config.rules]);
  async function save(next) {
    const rules = JSON.stringify(next);
    setSaving(true);
    try {
      await invoke("save_rules", { sim: config.sim, rules });
      setConfig((c) => ({ ...c, rules }));
      edit(null);
      toast("Vocabulary saved");
    } catch (e) {
      if (editing) setError(String(e));
      else toast(e);
    } finally {
      setSaving(false);
    }
  }
  function submit(e) {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    const rule = {
      kind: editing.kind,
      trigger: form.get("trigger").trim(),
      replacement: form.get("replacement"),
    };
    if (editing.index === undefined) rules.unshift(rule);
    else rules[editing.index] = rule;
    save(rules);
  }
  function open(kind, index) {
    setError("");
    edit({ kind, index });
  }
  const snippet = editing?.kind === "snippet";
  return (
    <>
      <p>Rules apply after transcription, before AI rewriting.</p>
      <div className="actions">
        <button className="primary" onClick={() => open("dictionary")}>
          <Plus />
          Dictionary word
        </button>
        <button onClick={() => open("snippet")}>
          <Plus />
          Snippet
        </button>
      </div>
      <div className="rules">
        {rules.length ? (
          rules.map((r, i) => (
            <div className="rule" key={r.trigger}>
              <b>{r.trigger}</b>
              <ArrowRight />
              <span>{r.replacement}</span>
              <small>{r.kind}</small>
              <IconButton
                label={"Edit " + r.trigger}
                onClick={() => open(r.kind, i)}
              >
                <Pencil />
              </IconButton>
              <IconButton
                disabled={saving}
                label={"Remove " + r.trigger}
                onClick={() =>
                  confirm("Remove this " + r.kind + "?") &&
                  save(rules.filter((_, n) => n !== i))
                }
              >
                <Trash2 />
              </IconButton>
            </div>
          ))
        ) : (
          <div className="empty">
            Add a spelling correction or a phrase that expands to saved text.
          </div>
        )}
      </div>
      <article>
        <h3>Try your rules</h3>
        <input
          aria-label="Test phrase"
          placeholder="Type a sentence to preview replacements"
          value={sample}
          onChange={(e) => setSample(e.target.value)}
        />
        <p aria-live="polite">{preview}</p>
      </article>
      {editing && (
        <Modal
          title={
            (editing.index === undefined ? "New " : "Edit ") +
            (snippet ? "snippet" : "dictionary word")
          }
          close={() => edit(null)}
        >
          <form className="fields" onSubmit={submit}>
            <small>
              {snippet
                ? "Insert this exact text, even with rewriting on."
                : "Correct a name or spelling before rewriting."}
            </small>
            <label>
              When I say
              <input
                required
                name="trigger"
                autoComplete="off"
                placeholder={snippet ? "my signature" : "co jee"}
                defaultValue={rules[editing.index]?.trigger}
              />
            </label>
            <label>
              Replace with
              <textarea
                required
                name="replacement"
                rows="4"
                placeholder={snippet ? "Best regards, …" : "Koeji"}
                defaultValue={rules[editing.index]?.replacement}
              />
            </label>
            {error && <div role="alert">{error}</div>}
            <div className="row">
              <button type="button" onClick={() => edit(null)}>
                Cancel
              </button>
              <button disabled={saving} className="primary">
                Save
              </button>
            </div>
          </form>
        </Modal>
      )}
    </>
  );
}
