// Package mascot renders native bot mascots on macOS without cgo.
package mascot

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"image"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/ebitengine/purego"
)

type Material string

const (
	Flat   Material = "flat"
	Fluffy Material = "fluffy"
	Glass  Material = "glass"
	Metal  Material = "metal"
)

type State string

const (
	Idle      State = "idle"
	Listening State = "listening"
	Thinking  State = "thinking"
	Working   State = "working"
	Speaking  State = "speaking"
	Waiting   State = "waiting"
	Question  State = "question"
	Blocked   State = "blocked"
	Error     State = "error"
	Sleeping  State = "sleeping"
	Done      State = "done"
)

type Mood string

const (
	Neutral   Mood = "neutral"
	Happy     Mood = "happy"
	Excited   Mood = "excited"
	Curious   Mood = "curious"
	Surprised Mood = "surprised"
)

// Detail selects how much of a version 2 definition is drawn.
type Detail string

const (
	Full Detail = "full"
	// Simple draws the body and eyes alone.
	Simple Detail = "simple"
)

// Options defaults to a 256-pixel flat mug.
type Options struct {
	// Shape is a built-in avatar's id or custom v1 definition JSON (id "custom").
	// Definition takes precedence.
	Shape string `json:"shape"`
	// Definition is an avatar definition in JSON, version 1 or 2.
	Definition json.RawMessage `json:"definition,omitempty"`
	Material   Material        `json:"material"`
	Color      string          `json:"color,omitempty"`
	Size       int             `json:"size"`
	Detail     Detail          `json:"detail,omitempty"`
	// Bleed adds transparent overscan (0..100 viewBox units) on each side of
	// the 0..100 viewBox so orbiting ribbons, bounce, marks, and fluffy fur
	// do not clip at the sprite edges. 40 gives full room for all animations.
	Bleed float64 `json:"bleed,omitempty"`
}

type gaze struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
}
type frame struct {
	State    State   `json:"state"`
	Mood     Mood    `json:"mood"`
	Gaze     *gaze   `json:"gaze,omitempty"`
	Time     float64 `json:"time"`
	StateAge float64 `json:"state_age"`
}

// Avatar serializes rendering, updates and Close across goroutines.
type Avatar struct{ *instance }
type instance struct {
	mu             sync.Mutex
	handle         uintptr
	size           int
	start, changed time.Time
	frame          frame
}

// New loads the library once per process. Call Close when finished.
func New(opts Options) (*Avatar, error) {
	if opts.Size == 0 {
		opts.Size = 256
	}
	if opts.Shape == "" {
		opts.Shape = "mug"
	}
	if opts.Material == "" {
		opts.Material = Flat
	}
	if err := load(); err != nil {
		return nil, err
	}
	data, err := json.Marshal(opts)
	if err != nil {
		return nil, err
	}
	var msg [512]byte
	h := native.new(&data[0], len(data), &msg)
	if h == 0 {
		return nil, nativeError(msg)
	}
	now := time.Now()
	return &Avatar{&instance{
		handle: h, size: opts.Size, start: now, changed: now,
		frame: frame{State: Idle, Mood: Neutral},
	}}, nil
}

// SetState starts a transition only when the state changes.
func (a *Avatar) SetState(s State) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.frame.State != s {
		a.frame.State = s
		a.changed = time.Now()
	}
}

func (a *Avatar) SetMood(m Mood) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.frame.Mood = m
}

func (a *Avatar) SetGaze(x, y float64) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.frame.Gaze = &gaze{x, y}
}

// Render returns an independent premultiplied RGBA frame at the given wall time.
func (a *Avatar) Render(now time.Time) (*image.RGBA, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.handle == 0 {
		return nil, errors.New("mascot: avatar closed")
	}
	f := a.frame
	f.Time = max(0, now.Sub(a.start).Seconds())
	f.StateAge = max(0, now.Sub(a.changed).Seconds())
	data, err := json.Marshal(f)
	if err != nil {
		return nil, err
	}
	img := image.NewRGBA(image.Rect(0, 0, a.size, a.size))
	var msg [512]byte
	if native.render(a.handle, &data[0], len(data), &img.Pix[0], len(img.Pix), &msg) == 0 {
		return nil, nativeError(msg)
	}
	return img, nil
}

// Close releases the native renderer. Repeated calls are safe.
func (a *Avatar) Close() {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.handle != 0 {
		native.close(a.handle)
		a.handle = 0
	}
}

// Rect is an axis-aligned rectangle in the 0..100 viewBox, y down.
type Rect struct {
	X      float64 `json:"x"`
	Y      float64 `json:"y"`
	Width  float64 `json:"width"`
	Height float64 `json:"height"`
}

// Silhouette is the static outline of an avatar in the 0..100 viewBox, y down.
type Silhouette struct {
	// Outline is the body merged into closed, non-overlapping subpaths, holes
	// included: SVG path data with only absolute M, L, Q, C and Z.
	Outline string `json:"outline"`
	// Eyes are the left and right eye: open, neutral, and as the definition
	// sizes them. Rendered frames enlarge them where the body has room.
	Eyes [2]Rect `json:"eyes"`
}

// NewSilhouette describes a built-in avatar or definition JSON: the values of
// Options.Shape, or a version 2 Options.Definition. It needs no Avatar or GPU and is safe for concurrent
// use.
func NewSilhouette(shape string) (Silhouette, error) {
	if shape == "" {
		return Silhouette{}, errors.New("mascot: empty shape")
	}
	if err := load(); err != nil {
		return Silhouette{}, err
	}
	in := []byte(shape)
	out := make([]byte, 4096)
	for {
		var msg [512]byte
		n := int(native.silhouette(&in[0], len(in), &out[0], len(out), &msg))
		if n == 0 {
			return Silhouette{}, nativeError(msg)
		}
		if n > len(out) {
			out = make([]byte, n)
			continue
		}
		var s Silhouette
		err := json.Unmarshal(out[:n], &s)
		return s, err
	}
}

// IsValidDefinition reports whether New accepts custom definition JSON as a
// Shape, without creating an avatar.
func IsValidDefinition(definition string) (bool, error) {
	if err := load(); err != nil {
		return false, err
	}
	if definition == "" {
		return false, nil
	}
	in := []byte(definition)
	return native.isValidDefinition(&in[0], len(in)) == 1, nil
}

func nativeError(msg [512]byte) error {
	return fmt.Errorf("mascot: %s", bytes.TrimRight(msg[:], "\x00"))
}

var native struct {
	new               func(*byte, int, *[512]byte) uintptr
	render            func(uintptr, *byte, int, *byte, int, *[512]byte) uintptr
	close             func(uintptr)
	silhouette        func(*byte, int, *byte, int, *[512]byte) uintptr
	isValidDefinition func(*byte, int) uintptr
}
var load = sync.OnceValue(func() error {
	path := os.Getenv("BOT_MASCOT_DYLIB")
	if path == "" {
		exe, err := os.Executable()
		if err != nil {
			return err
		}
		path = filepath.Join(filepath.Dir(exe), "..", "Frameworks", "libbot_mascot_ffi.dylib")
	}
	lib, err := purego.Dlopen(path, purego.RTLD_NOW|purego.RTLD_LOCAL)
	if err != nil {
		return fmt.Errorf("mascot: load %s: %w", path, err)
	}
	for name, fn := range map[string]any{"mascot_v1_new": &native.new, "mascot_v1_render": &native.render, "mascot_v1_close": &native.close, "mascot_v1_silhouette": &native.silhouette, "mascot_v1_is_valid_definition": &native.isValidDefinition} {
		addr, err := purego.Dlsym(lib, name)
		if err != nil {
			purego.Dlclose(lib)
			return fmt.Errorf("mascot: %s: %w", name, err)
		}
		purego.RegisterFunc(fn, addr)
	}
	return nil
})
