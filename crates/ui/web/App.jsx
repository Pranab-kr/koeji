import React, { useState, useEffect, useCallback, useRef } from "react";
import {
  AudioLines,
  House,
  History,
  BookOpen,
  ChartNoAxesColumn,
  Settings2,
  Moon,
  Sun,
  Power,
  Mic,
  Square,
  ChevronRight,
  ArrowRight,
  Copy,
  Trash2,
  Search,
  FileText,
} from "lucide-react";
import { invoke, Keys, copy, IconButton } from "./shared";
import Settings from "./Settings";
import Vocabulary from "./Vocabulary";

const pages = {
  Overview: House,
  History,
  Vocabulary: BookOpen,
  Insights: ChartNoAxesColumn,
  Settings: Settings2,
};
const wave = Array.from(
  { length: 67 },
  (_, i) =>
    Math.abs(Math.sin(i * 0.39) * Math.cos(i * 0.14)) *
    Math.sin((i * Math.PI) / 67),
);
function Recorder({ status, config, action, settings }) {
  const { state, busy, sim, binding, label, level } = status || {};
  const recording = state === "Recording";
  const title = !status
    ? "Connecting…"
    : state === "Idle"
      ? "Ready to dictate"
      : state === "Ready" && sim
        ? "Sample ready"
        : label;
  return (
    <section className="hero">
      <div
        className={"wave " + (busy && !recording ? "working" : "")}
        aria-hidden="true"
      >
        {wave.map((w, i) => (
          <i
            key={i}
            style={{
              height:
                4 + w * (recording ? Math.min(96, level * 1.8) : 88) + "%",
              animationDelay: -i * 0.09 + "s",
            }}
          />
        ))}
      </div>
      <button className="engine" onClick={settings}>
        <AudioLines />
        {config.profile.audio.provider} · {config.profile.mode}
        <ChevronRight />
      </button>
      <h2>{title}</h2>
      <div className="hint">
        {binding?.includes(" ") ? (
          binding
        ) : (
          <>
            Press <Keys binding={binding || config.shortcut} /> in any text
            field to start or stop.
          </>
        )}
      </div>
      <div className="actions">
        <button
          className="start"
          disabled={!status || (busy && !recording)}
          onClick={() => action("toggle")}
        >
          {recording ? <Square /> : <Mic />}
          {recording ? "Stop dictation" : "Start dictation"}
        </button>
        {busy && <button onClick={() => action("cancel")}>Cancel</button>}
        {["Ready", "Failed", "CleanupFailed", "MissingTools"].includes(
          state,
        ) && (
          <button onClick={() => action("copy-last")}>
            <Copy />
            Copy transcript
          </button>
        )}
        <button onClick={settings}>Change model</button>
      </div>
    </section>
  );
}

function Entries({ rows, remove, toast, query }) {
  if (!rows.length)
    return (
      <div className="empty">
        <FileText />
        {query
          ? "No matching transcripts."
          : "Your first dictation will appear here."}
      </div>
    );
  return (
    <div className="entries">
      {rows.map((row) => (
        <article key={row.id}>
          <div className="row">
            <small title={row.details}>{row.details}</small>
            <div className="actions">
              <IconButton
                label="Copy transcript"
                onClick={() => copy(row.text, toast)}
              >
                <Copy />
              </IconButton>
              <IconButton
                label="Delete transcript"
                onClick={() =>
                  confirm("Delete this transcript?") && remove(row.id)
                }
              >
                <Trash2 />
              </IconButton>
            </div>
          </div>
          <p>{row.text}</p>
          {row.raw !== row.text && (
            <details>
              <summary>Original transcript</summary>
              <p>{row.raw}</p>
            </details>
          )}
        </article>
      ))}
    </div>
  );
}

function Insights({ grid, days }) {
  const sum = (days) => days.reduce((n, d) => n + d[1], 0).toLocaleString();
  const end = grid.length - ((7 - new Date().getDay()) % 7);
  const stats = {
    "Words today": sum(grid.slice(end - 1, end)),
    "Last 7 days": sum(grid.slice(end - 7, end)),
    "Active days": grid.filter((d) => d[1] > 0).length,
  };
  return (
    <>
      <div className="metrics">
        {Object.entries(stats).map(([label, n]) => (
          <article key={label}>
            <small>{label}</small>
            <strong>{n}</strong>
          </article>
        ))}
      </div>
      <article>
        <div className="row">
          <h3>Dictation activity</h3>
          {sum(grid)} words
        </div>
        <div className="heatmap">
          {grid.map(([date, n]) => (
            <i
              key={date}
              title={date + " · " + n + " words"}
              style={{
                background: n
                  ? ["#a6d2af", "#69b588", "#358360", "#135638"][
                      Math.min(3, Math.floor(Math.log10(n)))
                    ]
                  : undefined,
              }}
            />
          ))}
        </div>
        <div className="row">
          <small>52 weeks</small>
          <small>Stored locally for {days} days</small>
        </div>
      </article>
      <p>Counts reflect transcripts still saved on this device.</p>
    </>
  );
}

export default function App() {
  const [page, setPage] = useState("Overview"),
    [category, setCategory] = useState("Recording");
  const [dark, setDark] = useState(() =>
    localStorage.theme
      ? localStorage.theme === "dark"
      : matchMedia("(prefers-color-scheme:dark)").matches,
  );
  const [status, setStatus] = useState(null),
    [offline, setOffline] = useState(""),
    [config, setConfig] = useState(null),
    [configError, setConfigError] = useState("");
  const [data, setData] = useState({ rows: [], grid: [] }),
    [search, setSearch] = useState(""),
    [version, refresh] = useState(0);
  const [tools, setTools] = useState({ missing: [] }),
    [message, setMessage] = useState("");
  const timer = useRef(),
    main = useRef(),
    request = useRef(0),
    configRequest = useRef(0);
  const toast = useCallback((value) => {
    setMessage(String(value));
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setMessage(""), 4000);
  }, []);
  const sim = status?.sim ?? config?.sim ?? false;
  const query = page === "History" ? search : "";
  const checkTools = useCallback(
    () => invoke("diagnostics").then(setTools).catch(toast),
    [toast],
  );
  const load = useCallback(async () => {
    const id = ++configRequest.current;
    try {
      const c = await invoke("load", { sim });
      if (id !== configRequest.current) return;
      setConfig({ ...c, sim });
      setConfigError("");
      refresh((n) => n + 1);
    } catch (e) {
      if (id === configRequest.current) setConfigError(String(e));
    }
  }, [sim]);
  const action = useCallback(
    async (action) => {
      const id = ++request.current;
      try {
        const s = await invoke("control", { action });
        if (s && id === request.current) {
          setStatus(s);
          setOffline("");
        }
        return s;
      } catch (e) {
        if (action === "status") {
          if (id === request.current) setOffline(String(e));
        } else toast(e);
      }
    },
    [toast],
  );
  useEffect(() => {
    let stopped = false,
      t,
      run = 0;
    async function poll() {
      const id = ++run;
      clearTimeout(t);
      t = undefined;
      if (stopped || document.hidden) return;
      const s = await action("status");
      if (!stopped && !document.hidden && id === run)
        t = setTimeout(poll, s?.state === "Recording" ? 180 : 850);
    }
    function visible() {
      if (document.hidden) {
        run++;
        clearTimeout(t);
        t = undefined;
      } else {
        poll();
        checkTools();
        refresh((n) => n + 1);
      }
    }
    if (!document.hidden) poll();
    document.addEventListener("visibilitychange", visible);
    return () => {
      stopped = true;
      run++;
      clearTimeout(t);
      clearTimeout(timer.current);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [action, checkTools]);
  const connected = !!status || !!offline;
  useEffect(() => {
    if (connected) load();
  }, [connected, load]);
  useEffect(() => {
    if (!status?.busy) checkTools();
  }, [status?.state, checkTools]);
  useEffect(() => {
    main.current.scrollTop = 0;
  }, [page, category]);
  useEffect(() => {
    if (
      !config ||
      config.sim !== sim ||
      !["Overview", "History", "Insights"].includes(page)
    )
      return;
    let stale = false;
    const t = setTimeout(
      () =>
        invoke("history", { sim, query, remove: null })
          .then((d) => {
            if (!stale) setData(d);
          })
          .catch(toast),
      query ? 180 : 0,
    );
    return () => {
      stale = true;
      clearTimeout(t);
    };
  }, [sim, config, page, query, version, status?.state, toast]);
  async function remove(id) {
    try {
      await invoke("history", { sim, query, remove: id });
      refresh((n) => n + 1);
    } catch (e) {
      toast(e);
    }
  }
  return (
    <div className={"layout" + (dark ? " dark" : "")}>
      <aside>
        <div className="brand">
          <AudioLines />
          Koeji
        </div>
        <nav>
          {Object.entries(pages).map(([p, Icon]) => (
            <button
              key={p}
              aria-current={page === p ? "page" : undefined}
              onClick={() => setPage(p)}
            >
              <Icon />
              {p}
            </button>
          ))}
        </nav>
        <footer>
          <button
            onClick={() => {
              localStorage.theme = dark ? "light" : "dark";
              setDark(!dark);
            }}
          >
            {dark ? <Sun /> : <Moon />}
            {dark ? "Light" : "Dark"} mode
          </button>
          <button onClick={() => action("quit")}>
            <Power />
            Quit Koeji
          </button>
          <small>
            <i className={offline ? "offline" : status ? "online" : ""} />
            {offline
              ? "Offline"
              : !status
                ? "Connecting…"
                : sim
                  ? "Simulator"
                  : "Connected"}
          </small>
        </footer>
      </aside>
      <main ref={main}>
        <div className="content">
          {(offline || status?.notice) && (
            <div role="alert">{offline || status.notice}</div>
          )}
          {configError && (
            <div role="alert">
              {configError} <button onClick={load}>Retry loading</button>
            </div>
          )}
          {!!tools.missing.length && (
            <div role="alert">
              <div className="row">
                Install missing Linux tools
                <button onClick={checkTools}>Refresh</button>
              </div>
              {tools.missing.map((m) => (
                <div key={m}>{m}</div>
              ))}
            </div>
          )}
          <header className="row">
            <h1>{page}</h1>
            {page === "Overview" && (
              <small>
                {new Date().toLocaleDateString(undefined, {
                  weekday: "long",
                  month: "long",
                  day: "numeric",
                })}
              </small>
            )}
            {page === "History" && (
              <button
                className="danger"
                onClick={() =>
                  confirm("Permanently delete all transcripts?") && remove(0)
                }
              >
                Clear history
              </button>
            )}
          </header>
          {config && config.sim === sim && (
            <>
              {page === "Overview" && (
                <>
                  <Recorder
                    status={offline ? null : status}
                    config={config}
                    action={action}
                    settings={() => {
                      setCategory("Transcription");
                      setPage("Settings");
                    }}
                  />
                  <div className="row recent">
                    <h3>Recent dictations</h3>
                    <button className="link" onClick={() => setPage("History")}>
                      View all <ArrowRight />
                    </button>
                  </div>
                  <Entries
                    rows={data.rows.slice(0, 6)}
                    remove={remove}
                    toast={toast}
                  />
                </>
              )}
              {page === "History" && (
                <>
                  <div className="search">
                    <Search />
                    <input
                      aria-label="Search history"
                      type="search"
                      value={search}
                      onChange={(e) => setSearch(e.target.value)}
                      placeholder="Search original and edited text"
                    />
                  </div>
                  <Entries
                    rows={data.rows}
                    remove={remove}
                    toast={toast}
                    query={query}
                  />
                </>
              )}
              {page === "Insights" && (
                <Insights grid={data.grid} days={config.days} />
              )}
              {page === "Vocabulary" && (
                <Vocabulary
                  config={config}
                  setConfig={setConfig}
                  toast={toast}
                />
              )}
              <Settings
                visible={page === "Settings"}
                {...{
                  category,
                  setCategory,
                  config,
                  setConfig,
                  tools,
                  checkTools,
                  toast,
                  load,
                }}
              />
            </>
          )}
        </div>
      </main>
      {message && <output>{message}</output>}
    </div>
  );
}
