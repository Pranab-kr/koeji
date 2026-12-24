import React, { useEffect, useRef } from "react";
export const invoke = (name, args) => window.__TAURI__.core.invoke(name, args);

export function Keys({ binding }) {
  return binding?.includes(" ")
    ? binding
    : binding?.split("+").map((k) => <kbd key={k}>{k}</kbd>);
}
export function Modal({ title, close, children, ...props }) {
  const ref = useRef(null);
  useEffect(() => {
    const d = ref.current;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog ref={ref} onCancel={close} aria-label={title} {...props}>
      <h2>{title}</h2>
      {children}
    </dialog>
  );
}
export function IconButton({ label, children, ...props }) {
  return (
    <button className="icon" title={label} aria-label={label} {...props}>
      {children}
    </button>
  );
}
export async function copy(text, toast) {
  try {
    await navigator.clipboard.writeText(text);
    toast("Copied");
  } catch {
    toast("Clipboard unavailable. Select the text and press Ctrl+C.");
  }
}
