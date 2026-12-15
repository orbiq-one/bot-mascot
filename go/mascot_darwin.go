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
	Matte  Material = "matte"
	Metal  Material = "metal"
	Soft   Material = "soft"
)

type State string

const (
	Idle     State = "idle"
	Thinking State = "thinking"
	Working  State = "working"
	Waiting  State = "waiting"
	Blocked  State = "blocked"
	Done     State = "done"
)

type Mood string

const (
	Neutral Mood = "neutral"
	Happy   Mood = "happy"
)

// Options defaults to a 256-pixel flat mug.
type Options struct {
	Shape    string   `json:"shape"`
	Material Material `json:"material"`
	Color    string   `json:"color,omitempty"`
	Size     int      `json:"size"`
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

func nativeError(msg [512]byte) error {
	return fmt.Errorf("mascot: %s", bytes.TrimRight(msg[:], "\x00"))
}

var native struct {
	new    func(*byte, int, *[512]byte) uintptr
	render func(uintptr, *byte, int, *byte, int, *[512]byte) uintptr
	close  func(uintptr)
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
	for name, fn := range map[string]any{"mascot_v1_new": &native.new, "mascot_v1_render": &native.render, "mascot_v1_close": &native.close} {
		addr, err := purego.Dlsym(lib, name)
		if err != nil {
			purego.Dlclose(lib)
			return fmt.Errorf("mascot: %s: %w", name, err)
		}
		purego.RegisterFunc(fn, addr)
	}
	return nil
})
