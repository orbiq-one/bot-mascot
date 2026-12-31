import { useCallback, useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { DEFAULT_COLOR, examples, validateAvatar, type AvatarDefinition } from "open-bot-avatar";
import { GALLERY, findGallery } from "./gallery";
import { Actions } from "./studio/Actions";
import { BotPanel, type LibraryEntry } from "./studio/BotPanel";
import { usePrefersReducedMotion, useStoredState } from "./studio/hooks";
import { ImportModal } from "./studio/ImportModal";
import { OutlineModal } from "./studio/OutlineModal";
import { PALETTE, colorOf, defaultColor, withColor, type LookState } from "./studio/look";
import { readShare } from "./studio/share";
import { Settings } from "./studio/Settings";
import { Stage, type ViewAngle } from "./studio/Stage";
import { Icon } from "./studio/ui";

/** Stored avatars are re-validated on load; anything that no longer passes is dropped. */
function reviveLibrary(raw: unknown): AvatarDefinition[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  return raw.flatMap((item) => {
    const result = validateAvatar(item);
    return result.ok ? [result.value] : [];
  });
}

/** Built-in shapes that apps still use, but that the site no longer shows. */
const UNLISTED = new Set(["watering-can"]);

const STARTERS: LibraryEntry[] = examples.filter((d) => !UNLISTED.has(d.id)).map((definition) => ({
  key: `starter:${definition.id}`,
  source: "starter",
  definition,
}));

const GALLERY_ENTRIES: LibraryEntry[] = GALLERY.map((definition) => ({
  key: `gallery:${definition.id}`,
  source: "gallery",
  definition,
}));

/**
 * The starters and the gallery together, by their own color in the color bar's order (white, brown,
 * red … gray), then by name; a color outside the palette goes last. Picking another color for one
 * doesn't move it.
 */
function byColor(entries: LibraryEntry[]): LibraryEntry[] {
  const rank = (entry: LibraryEntry) => {
    const i = PALETTE.findIndex((s) => s.value === defaultColor(entry.definition));
    return i < 0 ? PALETTE.length : i;
  };
  return [...entries].sort((a, b) => rank(a) - rank(b) || a.definition.name.localeCompare(b.definition.name));
}

const LIBRARY = byColor([...STARTERS, ...GALLERY_ENTRIES]);

/** The studio opens on a random starter or gallery avatar, picked once per page load. */
const OPENING = LIBRARY[Math.floor(Math.random() * LIBRARY.length)]?.key ?? "";

const FRONT: ViewAngle = { yaw: 0, pitch: 0 };

/**
 * The avatar studio: a live avatar stage beside the bot library and color palette, with a
 * lightweight modal for importing custom JSON definitions.
 */
export function Studio({ look, setLook }: { look: LookState; setLook: Dispatch<SetStateAction<LookState>> }) {
  const [yoursDefs, setYoursDefs] = useStoredState<AvatarDefinition[]>("open-bot-avatar:yours", [], reviveLibrary);
  const [selectedKey, setSelectedKey] = useState<string>(OPENING);
  const [importOpen, setImportOpen] = useState(false);
  const [outlineOpen, setOutlineOpen] = useState(false);
  const closeOutline = useCallback(() => setOutlineOpen(false), []);
  const [view, setView] = useState<ViewAngle>(FRONT);

  const systemReduced = usePrefersReducedMotion();
  const reduced = look.motionPreference === "system" ? systemReduced : look.motionPreference === "reduced";
  const reducedMotion = look.motionPreference === "system" ? "system" : look.motionPreference === "reduced";

  const entries = useMemo<LibraryEntry[]>(
    () => [
      ...LIBRARY,
      // Yours follow, in the order they were added.
      ...yoursDefs.map((definition) => ({ key: `yours:${definition.id}`, source: "yours" as const, definition })),
    ],
    [yoursDefs],
  );
  const selected = useMemo(() => entries.find((e) => e.key === selectedKey) ?? entries[0], [entries, selectedKey]);

  const patchLook = useCallback((patch: Partial<LookState>) => setLook((prev) => ({ ...prev, ...patch })), [setLook]);
  const color = selected ? colorOf(look, selected.key, selected.definition) : DEFAULT_COLOR;
  const pickColor = useCallback(
    (next: string) => selected && setLook((prev) => withColor(prev, selected.key, selected.definition, next)),
    [selected, setLook],
  );

  const importDefinitions = useCallback(
    (definitions: AvatarDefinition[]) => {
      const existing = new Set(yoursDefs.map((d) => d.id));
      const replaced = definitions.filter((d) => existing.has(d.id)).map((d) => d.name);
      setYoursDefs((prev) => {
        const incoming = new Map(definitions.map((d) => [d.id, d]));
        const kept = prev.map((d) => incoming.get(d.id) ?? d);
        const added = definitions.filter((d) => !existing.has(d.id));
        return [...kept, ...added];
      });
      const last = definitions[definitions.length - 1];
      if (last) setSelectedKey(`yours:${last.id}`);
      return { replaced };
    },
    [yoursDefs, setYoursDefs, setSelectedKey],
  );

  // A link's query (studio/share.ts) picks the avatar, color, state and mood once, on opening. They're
  // saved like any other choice; anything in it that doesn't check out is left alone. The query is
  // then cleared, so coming back to the studio later doesn't apply it again.
  const shared = useRef(true);
  useEffect(() => {
    if (!shared.current) return;
    shared.current = false;
    const link = readShare(window.location.search);
    if (link.problem) console.warn(link.problem);
    let target: Pick<LibraryEntry, "key" | "definition"> | null = null;
    if (link.definition) {
      importDefinitions([link.definition]);
      target = { key: `yours:${link.definition.id}`, definition: link.definition };
    } else if (link.avatar) {
      const id = link.avatar;
      const yours = yoursDefs.find((d) => d.id === id);
      const listed = findGallery(id);
      target =
        STARTERS.find((e) => e.definition.id === id) ??
        (yours ? { key: `yours:${id}`, definition: yours } : listed ? { key: `gallery:${id}`, definition: listed } : null);
      if (target) setSelectedKey(target.key);
    }
    // A link's color is for its avatar; without one it has nothing to apply to.
    setLook((prev) => {
      let next = link.state || link.mood ? { ...prev, state: link.state ?? prev.state, mood: link.mood ?? prev.mood } : prev;
      if (link.material) next = { ...next, material: link.material };
      if (link.color && target) next = withColor(next, target.key, target.definition, link.color);
      return next;
    });
    if (window.location.search) window.history.replaceState(window.history.state, "", window.location.pathname + window.location.hash);
  }, [importDefinitions, yoursDefs, setSelectedKey, setLook]);

  const removeEntry = useCallback(
    (key: string) => {
      setYoursDefs((prev) => prev.filter((d) => `yours:${d.id}` !== key));
      if (key === selectedKey) setSelectedKey(OPENING);
    },
    [selectedKey, setSelectedKey, setYoursDefs],
  );

  if (!selected) {
    return (
      <main className="empty">
        <p>No avatar definitions are available. Check that the engine exports at least one example.</p>
      </main>
    );
  }

  return (
    <div className="app">
      <main className="editor">
        <Stage
          definition={selected.definition}
          color={color}
          material={look.material}
          state={look.state}
          mood={look.mood}
          followCursor={look.followCursor}
          interactive={look.interactive}
          reducedMotion={reducedMotion}
          reduced={reduced}
          view={view}
          onView={setView}
          onState={(state) => patchLook({ state })}
          onMood={(mood) => patchLook({ mood })}
          onMaterial={(material) => patchLook({ material })}
        >
          <Actions entry={selected} color={color} material={look.material} state={look.state} mood={look.mood} onOutline={() => setOutlineOpen(true)} onRemove={removeEntry} />
        </Stage>

        <section className="picker" aria-label="Avatar library">
          <div className="picker-head">
            <div className="picker-heading">
              <span className="picker-title">Bots</span>
              <span className="picker-count">{entries.length}</span>
            </div>
            <div className="picker-tools">
              <button
                type="button"
                className="tab tab-icon"
                aria-label="Import avatar JSON"
                data-tip="Import JSON"
                onClick={() => setImportOpen(true)}
              >
                <Icon name="plus" />
              </button>
              <Settings look={look} systemReduced={systemReduced} onLook={patchLook} />
            </div>
          </div>
          <div className="tabpanel tabpanel-bot">
            <BotPanel
              entries={entries}
              selected={selected}
              look={look}
              color={color}
              onSelect={setSelectedKey}
              onColor={pickColor}
              onNew={() => setImportOpen(true)}
            />
          </div>
        </section>
      </main>
      <ImportModal open={importOpen} onClose={() => setImportOpen(false)} onImport={importDefinitions} />
      {outlineOpen ? <OutlineModal definition={selected.definition} onClose={closeOutline} /> : null}
    </div>
  );
}
