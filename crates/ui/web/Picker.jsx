import React, { useEffect, useId, useRef, useState } from "react";
import { Check, ChevronDown, Layers, Search } from "lucide-react";

function Caption({ option, icon: DefaultIcon }) {
  const Icon = option.icon || DefaultIcon;
  return (
    <>
      <Icon aria-hidden="true" />
      <span>{option.label}</span>
      {option.detail && <small>{option.detail}</small>}
    </>
  );
}

export default function Picker({
  label,
  value,
  options,
  onChange,
  icon = Layers,
  action,
}) {
  const id = useId();
  const root = useRef(null),
    trigger = useRef(null),
    list = useRef(null);
  const [position, setPosition] = useState(null);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const current = options.find((o) => o.value === value) || {
    label: String(value),
  };
  const searchable = options.length > 7;
  const items = options.filter((o) =>
    o.label.toLowerCase().includes(query.trim().toLowerCase()),
  );
  const active = Math.min(cursor, items.length - 1);

  function open() {
    const rect = trigger.current.getBoundingClientRect();
    const below = window.innerHeight - rect.bottom;
    const above =
      below < Math.min(330, options.length * 43 + 16) && rect.top > below;
    setQuery("");
    setCursor(
      Math.max(
        0,
        options.findIndex((o) => o.value === value),
      ),
    );
    setPosition({
      maxHeight: Math.min(330, (above ? rect.top : below) - 16),
      ...(above ? { bottom: "calc(100% + 6px)" } : { top: "calc(100% + 6px)" }),
    });
  }
  function close() {
    setPosition(null);
    trigger.current.focus({ preventScroll: true });
  }
  function choose(option) {
    close();
    if (option.value !== value) onChange(option.value);
  }
  useEffect(() => {
    if (!position) return;
    const dismiss = () => setPosition(null);
    const outside = (e) => {
      if (!root.current?.contains(e.target)) dismiss();
    };
    const main = trigger.current.closest("main");
    document.addEventListener("pointerdown", outside);
    window.addEventListener("resize", dismiss);
    main?.addEventListener("scroll", dismiss);
    return () => {
      document.removeEventListener("pointerdown", outside);
      window.removeEventListener("resize", dismiss);
      main?.removeEventListener("scroll", dismiss);
    };
  }, [position]);
  useEffect(() => {
    const menu = list.current;
    const row = menu?.children[active];
    if (!row) return;
    const top =
      row.getBoundingClientRect().top - menu.getBoundingClientRect().top;
    if (top < 0) menu.scrollTop += top;
    else if (top + row.offsetHeight > menu.clientHeight)
      menu.scrollTop += top + row.offsetHeight - menu.clientHeight;
  }, [position, active, query]);
  function keyDown(e) {
    if (!position) {
      if (["ArrowUp", "ArrowDown"].includes(e.key)) {
        e.preventDefault();
        open();
      }
      return;
    }
    if (e.key === "Tab") {
      setPosition(null);
      return;
    }
    if (e.key === "Escape") close();
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (items.length)
        setCursor(
          (active + (e.key === "ArrowDown" ? 1 : -1) + items.length) %
            items.length,
        );
    } else if (e.key === "Enter" || (!searchable && e.key === " ")) {
      if (items[active]) choose(items[active]);
    } else if (!searchable && e.key === "Home") setCursor(0);
    else if (!searchable && e.key === "End") setCursor(items.length - 1);
    else return;
    e.preventDefault();
  }
  const activeId = position && active >= 0 ? id + "-" + active : undefined;
  return (
    <div className="picker" ref={root}>
      <div className="field-heading">
        <label htmlFor={id}>{label}</label>
        {action}
      </div>
      <div className="picker-anchor" onKeyDown={keyDown}>
        <button
          type="button"
          className="pick"
          ref={trigger}
          id={id}
          role="combobox"
          aria-label={label}
          value={value}
          aria-expanded={!!position}
          aria-controls={position ? id + "-list" : undefined}
          aria-activedescendant={searchable ? undefined : activeId}
          title={current.label}
          onClick={position ? close : open}
        >
          <Caption option={current} icon={icon} />
          <ChevronDown />
        </button>
        {position && (
          <div className="picker-popup" style={position}>
            {searchable && (
              <div className="search">
                <Search />
                <input
                  type="search"
                  placeholder={"Search " + label.toLowerCase() + "s"}
                  aria-label={"Filter " + label.toLowerCase() + "s"}
                  autoFocus
                  value={query}
                  aria-controls={id + "-list"}
                  aria-activedescendant={activeId}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setCursor(0);
                  }}
                />
              </div>
            )}
            <div role="listbox" aria-label={label} id={id + "-list"} ref={list}>
              {items.map((o, i) => (
                <div
                  role="option"
                  key={o.value}
                  id={id + "-" + i}
                  title={o.label}
                  aria-selected={value === o.value}
                  className={i === active ? "active" : ""}
                  onPointerEnter={() => setCursor(i)}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => choose(o)}
                >
                  <Caption option={o} icon={icon} />
                  {value === o.value && <Check />}
                </div>
              ))}
            </div>
            {!items.length && <small role="status">No matches</small>}
          </div>
        )}
      </div>
    </div>
  );
}
