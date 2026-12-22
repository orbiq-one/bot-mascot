import { useEffect, useId, useRef, useState, type DragEvent } from "react";
import type { AvatarDefinition } from "open-bot-avatar";
import { copyText } from "./files";
import { useFlash } from "./hooks";
import { parseImport, type ImportResult } from "./parseImport";
import { Icon } from "./ui";

let cachedPrompt: string | null = null;

async function loadPrompt(): Promise<string | null> {
  if (cachedPrompt !== null) return cachedPrompt;
  try {
    const res = await fetch(`${import.meta.env.BASE_URL}prompt.md`);
    if (!res.ok) return null;
    cachedPrompt = await res.text();
    return cachedPrompt;
  } catch {
    return null;
  }
}

interface ImportModalProps {
  open: boolean;
  onClose: () => void;
  onImport: (definitions: AvatarDefinition[]) => { replaced: string[] };
}

export function ImportModal({ open, onClose, onImport }: ImportModalProps) {
  const [text, setText] = useState("");
  const [error, setError] = useState<Extract<ImportResult, { ok: false }> | null>(null);
  const [dragging, setDragging] = useState(false);
  const [copied, flashCopied] = useFlash();
  const fileInput = useRef<HTMLInputElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const ids = useId();

  useEffect(() => {
    if (!open) return;
    void loadPrompt();
    requestAnimationFrame(() => textareaRef.current?.focus());
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  const copyPrompt = async () => {
    const prompt = cachedPrompt ?? (await loadPrompt());
    if (prompt && (await copyText(prompt))) flashCopied();
  };

  if (!open) return null;

  const close = () => {
    setError(null);
    setDragging(false);
    onClose();
  };

  const run = (source: string) => {
    const result = parseImport(source);
    if (result.ok) {
      onImport(result.values);
      setText("");
      setError(null);
      setDragging(false);
      onClose();
    } else {
      setError(result);
    }
  };

  const readFile = async (file: File | undefined) => {
    if (!file) return;
    if (file.size > 256 * 1024) {
      setError({
        ok: false,
        kind: "syntax",
        errors: [`${file.name} is ${Math.round(file.size / 1024)} KB — too large for an avatar definition.`],
        hints: ["Definitions are a few hundred bytes. Check you picked the right file."],
        notes: [],
        source: "",
      });
      return;
    }
    const content = await file.text();
    setText(content);
    run(content);
  };

  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setDragging(false);
    void readFile(event.dataTransfer.files[0]);
  };

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div className="modal-card" role="dialog" aria-modal="true" aria-labelledby={`${ids}-title`}>
        <div className="modal-head">
          <h2 id={`${ids}-title`} className="modal-title">
            Import avatar JSON
          </h2>
          <button type="button" className="modal-close" aria-label="Close" onClick={close}>
            <Icon name="close" />
          </button>
        </div>

        <div className="form">
          <p className="lead">Paste an avatar JSON definition or drop a .json file. To generate one, copy the prompt into any LLM and paste the reply here, or give your coding agent{" "}
            <a href={`${import.meta.env.BASE_URL}skill.txt`} target="_blank" rel="noreferrer">
              skill.txt
            </a>
            .</p>

          <div
            className={dragging ? "dropzone is-dragging" : "dropzone"}
            onDragOver={(e) => {
              e.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={onDrop}
          >
            <textarea
              ref={textareaRef}
              id={`${ids}-json`}
              aria-label="Definition JSON"
              className="input code json-input"
              rows={6}
              spellCheck={false}
              value={text}
              placeholder={'{\n  "version": 1, "id": "controller",\n  "name": "Controller", "body": { … },\n  "eyes": { "x": 50, "y": 46, … }\n}'}
              aria-describedby={`${ids}-result`}
              onChange={(e) => {
                setText(e.target.value);
                setError(null);
              }}
              onPaste={(e) => {
                const pasted = e.clipboardData.getData("text");
                if (pasted && (text.trim() === "" || e.currentTarget.selectionEnd - e.currentTarget.selectionStart === text.length)) {
                  e.preventDefault();
                  setText(pasted);
                  run(pasted);
                }
              }}
            />
            {dragging ? <div className="dropzone-veil">Drop to import</div> : null}
          </div>

          <div className="actions">
            <button type="button" className="btn btn-primary" disabled={text.trim().length === 0} onClick={() => run(text)}>
              Import avatar
            </button>
            <button type="button" className="btn" onClick={() => fileInput.current?.click()}>
              <Icon name="upload" />
              Choose file
            </button>
            <button type="button" className="btn" aria-live="polite" onClick={() => void copyPrompt()}>
              <Icon name={copied ? "check" : "copy"} />
              {copied ? "Copied" : "Copy prompt"}
            </button>
            {text ? (
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  setText("");
                  setError(null);
                }}
              >
                Clear
              </button>
            ) : null}
            <input
              ref={fileInput}
              type="file"
              accept="application/json,.json,text/plain"
              hidden
              onChange={(e) => {
                void readFile(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
          </div>

          <div id={`${ids}-result`} aria-live="polite">
            {error ? (
              <div className="notice notice-error">
                <strong>
                  {error.kind === "syntax"
                    ? "This isn't readable JSON yet"
                    : error.kind === "empty"
                      ? "Nothing to import"
                      : `Doesn't match the avatar contract (${error.errors.length} ${error.errors.length === 1 ? "issue" : "issues"})`}
                </strong>
                <ul className="errors">
                  {error.errors.map((err, i) => (
                    <li key={i}>{err}</li>
                  ))}
                </ul>
                {error.hints.length > 0 ? (
                  <ul className="hints">
                    {error.hints.map((hint, i) => (
                      <li key={i}>{hint}</li>
                    ))}
                  </ul>
                ) : null}
                {error.notes.length > 0 ? <p className="notice-note">{error.notes.join(" ")}</p> : null}
              </div>
            ) : null}
          </div>
        </div>
      </div>
    </div>
  );
}
