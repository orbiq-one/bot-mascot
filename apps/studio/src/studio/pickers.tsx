import type { MaterialName } from "./look";
/*
 * How the editor picks the avatar's state, mood and material: the state as a row of pills under
 * the preview, the mood as a toggle of eyes in one corner of the preview, the material as a
 * toggle of faces in the other.
 */
import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { AvatarMood, AvatarState } from "open-bot-avatar";
import type { Choice } from "./ui";

export const STATES: Choice<AvatarState>[] = [
  { value: "idle", label: "Idle", hint: "Calm, looking around" },
  { value: "listening", label: "Listening", hint: "Leans in attentively with pulsing audio bars" },
  { value: "thinking", label: "Thinking", hint: "Tilts thoughtfully with rising thought bubbles" },
  { value: "working", label: "Working", hint: "Focused, darting eyes" },
  { value: "speaking", label: "Speaking", hint: "Lively speech bounce with floating pulse orbs" },
  { value: "waiting", label: "Waiting", hint: "Patient sway and expectant glances" },
  { value: "question", label: "Question", hint: "Inquisitive head tilt with a floating question mark" },
  { value: "blocked", label: "Blocked", hint: "Alerted with a hopping exclamation mark" },
  { value: "error", label: "Error", hint: "Startled shake with dizzy X eyes" },
  { value: "sleeping", label: "Sleeping", hint: "Cozy droop, closed lashes, drifting zZz" },
  { value: "done", label: "Done", hint: "Spins inside a cage of ribbons, then rests" },
];

export const MOODS: Choice<AvatarMood>[] = [
  { value: "neutral", label: "Neutral", hint: "Plain eyes" },
  { value: "happy", label: "Happy", hint: "Smiling arcs; hops when idle" },
  { value: "excited", label: "Excited", hint: "Sparkling star eyes; double-hops with sparkles when idle" },
  { value: "curious", label: "Curious", hint: "Asymmetric inquisitive eyes and playful head tilt" },
  { value: "surprised", label: "Surprised", hint: "Wide round eyes with a startled pop" },
];

/* A radio group: one stop in the tab order, arrow keys (and Home/End) move the choice. */

interface RadioGroupProps<T extends string> {
  label: string;
  value: T;
  options: readonly Choice<T>[];
  onChange: (value: T) => void;
  className: string;
  itemClassName: string;
  /** The button's content; `live` is true for the choice that is picked, hovered or focused. */
  render?: (option: Choice<T>, live: boolean) => ReactNode;
  /** The content has no text: name each choice with an aria-label. */
  iconOnly?: boolean;
  /** Show each choice's hint as a tooltip. */
  tips?: boolean;
}

export function RadioGroup<T extends string>({ label, value, options, onChange, className, itemClassName, render, iconOnly, tips }: RadioGroupProps<T>) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const [hovered, setHovered] = useState<T | null>(null);
  const [focused, setFocused] = useState<T | null>(null);
  const onKey = (event: KeyboardEvent, index: number) => {
    const last = options.length - 1;
    const moves: Record<string, number> = {
      ArrowRight: index + 1,
      ArrowDown: index + 1,
      ArrowLeft: index - 1,
      ArrowUp: index - 1,
      Home: 0,
      End: last,
    };
    const to = moves[event.key];
    if (to === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    const next = (to + options.length) % options.length;
    onChange(options[next].value);
    refs.current[next]?.focus();
  };
  return (
    <div className={className} role="radiogroup" aria-label={label}>
      {options.map((option, index) => {
        const checked = option.value === value;
        const live = checked || hovered === option.value || focused === option.value;
        return (
          <button
            key={option.value}
            ref={(el) => {
              refs.current[index] = el;
            }}
            type="button"
            role="radio"
            aria-checked={checked}
            aria-label={iconOnly ? option.label : undefined}
            aria-description={option.hint}
            data-tip={tips ? option.hint : iconOnly ? option.label : undefined}
            tabIndex={checked ? 0 : -1}
            className={checked ? `${itemClassName} is-on` : itemClassName}
            onClick={() => onChange(option.value)}
            onKeyDown={(event) => onKey(event, index)}
            onPointerEnter={() => setHovered(option.value)}
            onPointerLeave={() => setHovered((h) => (h === option.value ? null : h))}
            onFocus={() => setFocused(option.value)}
            onBlur={() => setFocused((f) => (f === option.value ? null : f))}
          >
            {render ? render(option, live) : option.label}
          </button>
        );
      })}
    </div>
  );
}

export function StatePills({ state, onState }: { state: AvatarState; onState: (state: AvatarState) => void }) {
  return <RadioGroup label="State" value={state} options={STATES} onChange={onState} className="pills pills-states" itemClassName="pill" tips />;
}

/* The mood as a small toggle of eyes, laid over a corner of the preview. */

function Eyes({ mood }: { mood: AvatarMood }) {
  return (
    <svg className="eyes-glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      {mood === "happy" ? (
        <path d="M4.5 15c.9-4.6 5.1-4.6 6 0M13.5 15c.9-4.6 5.1-4.6 6 0" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" />
      ) : mood === "excited" ? (
        <>
          <path d="M7.5 6.2L8.9 10.6L13.2 12L8.9 13.4L7.5 17.8L6.1 13.4L1.8 12L6.1 10.6Z" fill="currentColor" />
          <path d="M16.5 6.2L17.9 10.6L22.2 12L17.9 13.4L16.5 17.8L15.1 13.4L10.8 12L15.1 10.6Z" fill="currentColor" />
        </>
      ) : mood === "curious" ? (
        <>
          <rect x="5.2" y="9.2" width="4.4" height="6.8" rx="2.2" fill="currentColor" />
          <circle cx="16.4" cy="11.6" r="3.9" fill="currentColor" />
        </>
      ) : mood === "surprised" ? (
        <>
          <circle cx="7.6" cy="12" r="3.8" fill="currentColor" />
          <circle cx="16.4" cy="12" r="3.8" fill="currentColor" />
        </>
      ) : (
        <>
          <rect x="6" y="6.5" width="3.8" height="11" rx="1.9" fill="currentColor" />
          <rect x="14.2" y="6.5" width="3.8" height="11" rx="1.9" fill="currentColor" />
        </>
      )}
    </svg>
  );
}

export function FaceToggle({ mood, onMood }: { mood: AvatarMood; onMood: (mood: AvatarMood) => void }) {
  return <RadioGroup label="Mood" value={mood} options={MOODS} onChange={onMood} className="face-segmented" itemClassName="face-option" iconOnly render={(o) => <Eyes mood={o.value} />} />;
}

/* The material as a toggle of faces: smooth, furred, glass, and softly shaded. */

const MATERIALS: Choice<MaterialName>[] = [
  { value: "flat", label: "Flat", hint: "Solid color" },
  { value: "fluffy", label: "Fluffy", hint: "Brushed fur" },
  { value: "glass", label: "Glass", hint: "Glossy glass" },
  { value: "metal", label: "Metal", hint: "Brushed metal" },
];

const SMOOTH_FACE = "M4 12a8 8 0 1 0 16 0a8 8 0 1 0-16 0ZM8.9 10.2a1 1 0 0 1 2 0v3.2a1 1 0 0 1-2 0ZM13.1 10.2a1 1 0 0 1 2 0v3.2a1 1 0 0 1-2 0Z";
/** A smaller face, so that with its fur it fills the same circle. */
const FURRY_FACE = "M5.7 12a6.3 6.3 0 1 0 12.6 0a6.3 6.3 0 1 0-12.6 0ZM9.1 10.3a.95.95 0 0 1 1.9 0v2.9a.95.95 0 0 1-1.9 0ZM13 10.3a.95.95 0 0 1 1.9 0v2.9a.95.95 0 0 1-1.9 0Z";
/** Hairs of uneven length and lean: evenly spaced ones read as a cog or a sun. */
const FUR =
  "M17.8 11.6 21.2 11M17.7 13.3 20.8 14.1M17.1 14.8 19.7 16.8M16.1 16.1 18.1 18.5M14.7 17.1 16 19.3M13.3 17.6 14.9 20.4M11.9 17.8 11.1 20.5M10.3 17.5 9.6 19.8M8.8 16.9 6.9 19.3M7.9 16.1 4.9 17.8M7 15 4.5 15.9M6.4 13.6 4.2 14.6M6.2 12.1 3.7 11.4M6.4 10.5 3.6 8.9M6.8 9.4 4.6 8.2M7.9 7.9 5.6 6.3M9.4 6.8 8.2 4.9M10.4 6.4 10.3 3.3M12 6.2 11.9 3.8M13.3 6.4 13.8 3.7M14.8 6.9 16.4 4.4M16 7.8 18.3 5.2M17.2 9.3 20 8.2M17.6 10.5 20.5 10.1";

function Face({ material }: { material: MaterialName }) {
  if (material === "glass") {
    return (
      <svg className="face-glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <circle cx="12" cy="12" r="7.5" fill="none" stroke="currentColor" strokeWidth="1.7" />
        <path d="M8.1 8.3a5.4 5.4 0 0 1 4.6-1.7" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
        <rect x="9" y="10.4" width="1.9" height="3.2" rx="0.95" fill="currentColor" />
        <rect x="13.1" y="10.4" width="1.9" height="3.2" rx="0.95" fill="currentColor" />
      </svg>
    );
  }
  if (material === "metal") {
    // A bevelled disc with a bright diagonal streak.
    return (
      <svg className="face-glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" strokeWidth="1.7" />
        <path d="M7.4 14.6 14.6 7.4" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" opacity="0.6" />
        <rect x="8.9" y="10.2" width="2" height="3.8" rx="1" fill="currentColor" />
        <rect x="13.1" y="10.2" width="2" height="3.8" rx="1" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg className="face-glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d={material === "fluffy" ? FURRY_FACE : SMOOTH_FACE} fill="currentColor" fillRule="evenodd" />
      {material === "fluffy" ? <path d={FUR} fill="none" stroke="currentColor" strokeWidth="1.15" strokeLinecap="round" /> : null}
    </svg>
  );
}

export function MaterialToggle({ material, onMaterial }: { material: MaterialName; onMaterial: (material: MaterialName) => void }) {
  return <RadioGroup label="Material" value={material} options={MATERIALS} onChange={onMaterial} className="face-segmented" itemClassName="face-option" iconOnly render={(o) => <Face material={o.value} />} />;
}
