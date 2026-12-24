import { useEffect, useId, useMemo, useRef, useState } from "react";
import type { AvatarDefinition } from "open-bot-avatar";
import { copyText, downloadText } from "./files";
import { useFlash } from "./hooks";
import { hasFace, silhouetteSvg } from "./silhouette";
import { Icon, Switch } from "./ui";

/** Previews the avatar's merged outline and offers it as an SVG. Mount it to open it. */
export function OutlineModal({ definition, onClose }: { definition: AvatarDefinition; onClose: () => void }) {
  const [eyes, setEyes] = useState(true);
  const [face, setFace] = useState(true);
  const [copied, flashCopied] = useFlash();
  const [copyFailed, setCopyFailed] = useState(false);
  const closeButton = useRef<HTMLButtonElement>(null);
  const ids = useId();

  const result = useMemo(() => {
    try {
      return { svg: silhouetteSvg(definition, { eyes, face }), hasFace: hasFace(definition), error: null };
    } catch (error) {
      return { svg: null, hasFace: false, error: error instanceof Error ? error.message : String(error) };
    }
  }, [definition, eyes, face]);
  const { svg } = result;

  // Focus moves into the dialog, and back to what opened it.
  useEffect(() => {
    const opener = document.activeElement;
    closeButton.current?.focus();
    return () => {
      if (opener instanceof HTMLElement) opener.focus();
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  const copy = async (text: string) => {
    const ok = await copyText(text);
    setCopyFailed(!ok);
    if (ok) flashCopied();
  };

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal-card" role="dialog" aria-modal="true" aria-labelledby={`${ids}-title`}>
        <div className="modal-head">
          <h2 id={`${ids}-title`} className="modal-title">
            {definition.name} outline
          </h2>
          <button ref={closeButton} type="button" className="modal-close" aria-label="Close" onClick={onClose}>
            <Icon name="close" />
          </button>
        </div>

        <div className="form">
          <p className="lead">The body as one merged line, for icons and menu bars. The SVG takes the text color where you inline it.</p>
          {svg ? (
            <>
              <div className="outline-preview" role="img" aria-label={`Outline of ${definition.name}`} dangerouslySetInnerHTML={{ __html: svg }} />
              <Switch label="Eyes" checked={eyes} onChange={setEyes} />
              {result.hasFace ? <Switch label="Nose and mouth" checked={face} onChange={setFace} /> : null}
              <div className="actions">
                <button type="button" className="btn btn-primary" onClick={() => void copy(svg)}>
                  <Icon name={copied ? "check" : "copy"} />
                  {copied ? "Copied" : "Copy SVG"}
                </button>
                <button type="button" className="btn" onClick={() => downloadText(`${definition.id}-outline.svg`, "image/svg+xml", svg)}>
                  <Icon name="download" />
                  Download
                </button>
              </div>
            </>
          ) : (
            <p className="note note-error" role="alert">
              Couldn’t outline {definition.name}: {result.error}
            </p>
          )}
          {copyFailed ? (
            <p className="note note-error" role="alert">
              Couldn’t reach the clipboard; use Download instead.
            </p>
          ) : null}
          <span className="sr-only" role="status">
            {copied ? "Copied" : ""}
          </span>
        </div>
      </div>
    </div>
  );
}
