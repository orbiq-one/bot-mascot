#ifndef BOT_MASCOT_H
#define BOT_MASCOT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// v1: Buffers are borrowed only for the duration of a call and must not
// overlap. Pass non-null pointers and a zeroed 512-byte error buffer to new
// and render. On failure it contains a NUL-terminated diagnostic.

// Create an avatar from up to 128 KiB of UTF-8 JSON with shape, material,
// optional color, and size (1–4096 pixels). Shape is a preset ID or a string
// containing custom definition JSON. Returns an owned, nonzero handle, or 0
// on failure.
uintptr_t mascot_v1_new(const uint8_t *json, size_t len, uint8_t error[512]);

// Check raw UTF-8 v1 AvatarDefinition JSON (id "custom", up to 32 KiB).
// Returns 1 if accepted or 0 if invalid; allocates no handle and never renders.
uintptr_t mascot_v1_is_valid_definition(const uint8_t *json, size_t len);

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
