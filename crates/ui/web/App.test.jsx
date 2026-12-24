import React from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor, act } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";

const stage = (provider, model) => ({ provider, model, endpoint: "" });
const defaults = {
  Groq: [stage("Groq", "whisper-large"), stage("Groq", "llm")],
  Local: [stage("Local", "whisper"), stage("Local", "openwhispr")],
  Compatible: [stage("Compatible", ""), stage("Compatible", "")],
};
let user, save, invoke;
const button = (name) => screen.getByRole("button", { name });
const click = (name) => user.click(button(name));
const choose = async (name, option) => {
  await user.click(screen.getByRole("combobox", { name }));
  await user.click(screen.getByRole("option", { name: option }));
};
beforeEach(() => {
  user = userEvent.setup();
  const c = {
    defaults,
    credentials: {},
    installed: [],
    local: [
      ["whisper", "parakeet"],
      ["openwhispr", "speakoflow", "qwen"],
    ],
    profile: {
      audio: defaults.Groq[0],
      rewrite: defaults.Local[1],
      mode: "Raw",
      structured: "Organize",
      clean: "Clean it",
      custom: "Format",
    },
    mic: "",
    mics: [],
    shortcut: "Ctrl+Alt+K",
    rules: "[]",
    days: 30,
  };
  save = vi.fn();
  invoke = vi.fn(async (name, args) => {
    switch (name) {
      case "load":
        return structuredClone(c);
      case "control":
        return { sim: false, state: "Idle", busy: false };
      case "history":
        return { rows: [], grid: [] };
      case "diagnostics":
        return { missing: [], session: null };
      case "save":
        await save(args);
        c.profile = args.profile;
        return;
      case "models":
        return Array.from({ length: 12 }, (_, i) => "test-model-" + i);
      case "capture_shortcut":
      case "set_shortcut":
        return;
      default:
        throw Error(name);
    }
  });
  window.__TAURI__ = { core: { invoke, Channel: class {} } };
  window.matchMedia = () => ({ matches: false });
  render(<App />);
});
afterEach(cleanup);

it("shows icons in the provider control and menu, and dismisses outside clicks", async () => {
  await user.click(await screen.findByText("Change model"));
  const picker = screen.getByRole("combobox", { name: "Provider" });
  expect(picker.firstElementChild.tagName).toBe("svg");
  await user.click(picker);
  const options = screen.getAllByRole("option");
  expect(options).toHaveLength(5);
  for (const option of options)
    expect(option.firstElementChild.tagName).toBe("svg");
  expect(options[0].getAttribute("aria-selected")).toBe("true");
  await user.click(screen.getByLabelText("API key"));
  expect(screen.queryByRole("listbox")).toBeNull();
});

it("keeps the draft and active profile separate until setup succeeds", async () => {
  let reject;
  save.mockImplementationOnce(
    ({ progress }) =>
      new Promise((_, fail) => {
        reject = fail;
        progress.onmessage("Downloading Whisper");
      }),
  );
  await user.click(await screen.findByText("Change model"));
  await choose("Provider", "Local");
  await choose("Model", /Parakeet/);
  await click("Set up & save");
  await screen.findByText("Downloading Whisper");
  expect(
    screen.getByRole("combobox", { name: "Provider" }).matches(":disabled"),
  ).toBe(true);
  await act(async () => reject("Check disk space"));
  expect(screen.getByRole("alert").textContent).toContain("disk space");
  await click("Overview");
  expect(button(/Groq · Raw/)).toBeTruthy();
  await click("Settings");
  expect(screen.getByRole("combobox", { name: "Model" }).value).toBe(
    "parakeet",
  );
  await click("Retry");
  await waitFor(() => expect(save).toHaveBeenCalledTimes(2));
  expect(save.mock.calls[1][0].profile.audio).toEqual(
    stage("Local", "parakeet"),
  );
  await click("Overview");
  expect(button(/Local · Raw/)).toBeTruthy();
});

it("limits structured local rewriting to Qwen and keeps independent cloud audio", async () => {
  await user.click(await screen.findByText("Change model"));
  await user.type(screen.getByLabelText("API key"), "sample");
  await click("Rewrite");
  await choose("Rewrite style", "Structured");
  const model = screen.getByRole("combobox", { name: "Model" });
  await user.click(model);
  expect(screen.getAllByRole("option")).toHaveLength(1);
  expect(
    screen.getByRole("option", { name: /Qwen/ }).getAttribute("aria-selected"),
  ).toBe("true");
  await user.keyboard("{Escape}");
  await click("Set up & save");
  expect(save.mock.calls[0][0]).toMatchObject({
    profile: {
      mode: "Structured",
      audio: defaults.Groq[0],
      rewrite: stage("Local", "qwen"),
    },
    keys: ["sample", ""],
  });
});

it("clears stale credentials on endpoint edits and discards pending local choices", async () => {
  await user.click(await screen.findByText("Change model"));
  await choose("Provider", "OpenAI compatible");
  await user.type(screen.getByLabelText("API key"), "secret");
  await user.type(
    screen.getByLabelText("Full endpoint"),
    "https://example.test",
  );
  expect(screen.getByLabelText("API key").value).toBe("");
  await choose("Provider", "Local");
  await click("Discard changes");
  expect(screen.getByRole("combobox", { name: "Provider" }).value).toBe("Groq");
  await click("Save changes");
  expect(save.mock.calls[0][0].keys).toEqual(["", ""]);
  expect(invoke.mock.calls.some(([name]) => name === "models")).toBe(false);
});

it("filters a provider catalog inside the picker and supports keyboard selection", async () => {
  await user.click(await screen.findByText("Change model"));
  await click("Refresh models");
  await screen.findByText(/12 models available/);
  expect(screen.queryByRole("searchbox")).toBeNull();
  const model = screen.getByRole("combobox", { name: "Model" });
  await user.click(model);
  await user.type(screen.getByRole("searchbox"), "model-11");
  expect(screen.getAllByRole("option")).toHaveLength(1);
  await user.keyboard("{Enter}");
  expect(model.value).toBe("test-model-11");
  expect(document.activeElement).toBe(model);
  await user.keyboard("{ArrowDown}{ArrowDown}{Escape}");
  expect(model.value).toBe("test-model-11");
  expect(screen.queryByRole("listbox")).toBeNull();
});

it("shows held modifiers, captures a shortcut and releases capture after saving", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
    this.querySelector("[tabindex]").focus();
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  await screen.findByText("Change model");
  await click("Settings");
  await click(/Record shortcut/);
  const capture = screen.getByText("Press a key combination").parentElement;
  await user.keyboard("{Control>}");
  expect(capture.textContent).toBe("Ctrl+");
  expect(button("Save shortcut").disabled).toBe(true);
  await user.keyboard("m{/Control}");
  expect(capture.textContent).toBe("CtrlM");
  await click("Save shortcut");
  expect(invoke).toHaveBeenCalledWith("set_shortcut", {
    sim: false,
    value: "Ctrl+M",
  });
  expect(invoke).toHaveBeenCalledWith("capture_shortcut", { enabled: false });
});

it("pauses status polling while hidden and resumes when visible", async () => {
  await screen.findByText("Change model");
  vi.useFakeTimers();
  let hidden = false;
  Object.defineProperty(document, "hidden", {
    configurable: true,
    get: () => hidden,
  });
  try {
    const polls = () =>
      invoke.mock.calls.filter(
        ([name, args]) => name === "control" && args?.action === "status",
      ).length;
    hidden = true;
    act(() => document.dispatchEvent(new Event("visibilitychange")));
    const afterHide = polls();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(polls()).toBe(afterHide);
    hidden = false;
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"));
      await Promise.resolve();
    });
    expect(polls()).toBe(afterHide + 1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(900);
    });
    expect(polls()).toBeGreaterThanOrEqual(afterHide + 2);
  } finally {
    delete document.hidden;
    vi.useRealTimers();
  }
});
