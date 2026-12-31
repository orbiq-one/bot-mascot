#ifndef BOT_MASCOT_H
#define BOT_MASCOT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// v1: Buffers are borrowed only for the duration of a call and must not
// overlap. Pass non-null pointers and a zeroed 512-byte error buffer to new,
// render and silhouette. On failure it contains a NUL-terminated diagnostic.

// Create an avatar from up to 128 KiB of UTF-8 JSON with material, size (1–4096
// pixels), and either shape (a preset ID or a string containing custom
// definition JSON) or definition (an avatar definition object, v1 or v2, which
// takes precedence). Optional: color, detail ("full", the default, or "simple"
// for the body and eyes alone), and bleed (0–100 viewBox units of transparent
// overscan on each side of the 0..100 viewBox, default 0). Returns an owned,
// nonzero handle, or 0 on failure.
uintptr_t mascot_v1_new(const uint8_t *json, size_t len, uint8_t error[512]);

// Check raw UTF-8 v1 AvatarDefinition JSON (id "custom", up to 32 KiB).
// Returns 1 if accepted or 0 if invalid; allocates no handle and never renders.
uintptr_t mascot_v1_is_valid_definition(const uint8_t *json, size_t len);

// Describe the static silhouette of a shape: UTF-8, up to 32 KiB, a preset ID
// or definition JSON, validated as in mascot_v1_new: v1 (id "custom") like
// shape, v2 like definition. Writes UTF-8 JSON without a terminating NUL to out:
//   {"outline":"M14 72L...Z","eyes":[{"x":..,"y":..,"width":..,"height":..},..]}
// in the 0..100 viewBox, y down. The outline is the body's subpaths merged into
// closed, non-overlapping ones, holes included, as SVG path data that uses only
// absolute M, L, Q, C and Z, with a letter before every point group. The two
// eyes, left then right, are open, neutral and unanimated, at the definition's
// size; rendered frames enlarge them where the body has room.
// Returns the JSON's length in bytes, or 0 on failure. If that is more than
// capacity, nothing is written: call again with a buffer of that size (out may
// be NULL when capacity is 0). Allocates no handle, never renders or touches
// the GPU, and may be called from any thread, also concurrently.
uintptr_t mascot_v1_silhouette(const uint8_t *shape, size_t len, uint8_t *out,
                               size_t capacity, uint8_t error[512]);

// Render a frame from UTF-8 JSON with state, mood, optional gaze ({x, y}),
// time and state_age (seconds), and optional reduced_motion (defaults to
// false). The output must hold exactly size * size * 4 bytes, tightly packed
// premultiplied RGBA8. Returns 1 on success or 0 on failure.
// Calls for the same live avatar must not overlap, including close.
uintptr_t mascot_v1_render(uintptr_t avatar, const uint8_t *json, size_t len,
                           uint8_t *out, size_t capacity, uint8_t error[512]);

// Release the live handle exactly once. It must not be used again.
void mascot_v1_close(uintptr_t avatar);

#ifdef __cplusplus
}
#endif

#endif
