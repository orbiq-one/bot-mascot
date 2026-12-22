# Avatar format

An avatar is one JSON file on a `0 0 100 100` canvas, y pointing down.

## Version 1

`body.path` (the silhouette) and `eyes`. This is the Open Bot Avatar contract, unchanged.

## Version 2

Version 2 adds three optional fields. See [`gallery/bear.json`](../gallery/bear.json) for a complete example.

```json
{
  "version": 2,
  "id": "bear",
  "name": "Bear",
  "body": { "path": "…" },
  "eyes": { "x": 50, "y": 46, "spacing": 25, "scale": 1 },
  "palette": { "body": "#a8693f", "cream": "#f0d3a6", "dark": "#33211a" },
  "features": [
    { "id": "muzzle", "path": "…", "fill": "cream", "raise": 4 },
    { "id": "nose", "path": "…", "fill": "dark", "raise": 2 }
  ],
  "mouth": { "x": 50, "y": 71, "width": 12 }
}
```

- **`palette`**: up to 8 named hex colors. `body` is the avatar's own color; the `color` render option overrides it and leaves the others alone.
- **`features`**: up to 12 colored shapes, painted in order on the front of the body.
  - `path` follows the rules of `body.path`. Each outline is placed by itself, so both inner ears can share one feature.
  - `fill` is a palette name, or `body`.
  - An outline belongs to the body part under most of it, and ends where another part covers that one.
  - An outline that repeats a part's subpath from `body.path` colors the whole part, including its back. Its `raise` is ignored.
  - `raise` (0..8, default 0) is how far the shape stands out **from what it sits on**: a nose on a muzzle adds to the muzzle's raise.
  - Features have to lie on the body. Anything that changes the silhouette, such as ears, belongs in `body.path`.
- **`mouth`**: the engine draws it in the eye color and animates it: a smile at rest, open when happy, flat while waiting. `width` is 5..40.

Every material draws them: `raise` is real relief in the 3D materials, features become enamel on `glass` and plating on `metal`, and `fluffy` keeps its fur clear of the mouth.

The body and eyes are a complete avatar without the rest. `detail: "simple"` draws only those, and dropping the three fields and setting `version` to 1 gives a valid version 1 file.

## Current limits

- The CSS scene (`renderAvatarScene`) shows the simple form.
- `soft` is always drawn from the front, so its features do not turn.
- Version 1 readers, including Open Bot Avatar itself, reject version 2 files.
