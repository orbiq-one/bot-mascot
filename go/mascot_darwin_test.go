package mascot_test

import (
	"bytes"
	"image"
	"os"
	"strings"
	"sync"
	"testing"
	"time"

	mascot "github.com/orbiq-one/bot-mascot/go"
)

func TestMaterials(t *testing.T) {
	for _, m := range []mascot.Material{mascot.Flat, mascot.Fluffy, mascot.Glass, mascot.Metal} {
		t.Run(string(m), func(t *testing.T) {
			a, err := mascot.New(mascot.Options{Material: m, Size: 128, Color: "#ff6a1a"})
			if err != nil {
				t.Fatal(err)
			}
			defer a.Close()
			img, err := a.Render(time.Now())
			if err != nil {
				t.Fatal(err)
			}
			if img.Bounds() != image.Rect(0, 0, 128, 128) || img.RGBAAt(0, 0).A != 0 {
				t.Fatal("expected 128px sprite with transparent corners")
			}
			for i := 3; i < len(img.Pix); i += 4 {
				if img.Pix[i] > 0 {
					return
				}
			}
			t.Fatal("empty frame")
		})
	}
}

func TestDefinition(t *testing.T) {
	bear, err := os.ReadFile("../gallery/bear.json")
	if err != nil {
		t.Fatal(err)
	}
	now := time.Now()
	render := func(opts mascot.Options) []byte {
		t.Helper()
		a, err := mascot.New(opts)
		if err != nil {
			t.Fatal(err)
		}
		defer a.Close()
		img, err := a.Render(now)
		if err != nil {
			t.Fatal(err)
		}
		return img.Pix
	}
	for _, m := range []mascot.Material{mascot.Flat, mascot.Fluffy, mascot.Glass, mascot.Metal} {
		t.Run(string(m), func(t *testing.T) {
			full := render(mascot.Options{Definition: bear, Material: m, Size: 128})
			simple := render(mascot.Options{Definition: bear, Material: m, Size: 128, Detail: mascot.Simple})
			if bytes.Equal(full, simple) {
				t.Fatal("features were not drawn")
			}
		})
	}
	_, err = mascot.New(mascot.Options{Definition: []byte(`{"version":2}`)})
	if err == nil || !strings.Contains(err.Error(), "body must be an object") {
		t.Fatalf("expected the validation error, got %v", err)
	}
}

func TestAnimationAdvancesWithTime(t *testing.T) {
	a, err := mascot.New(mascot.Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer a.Close()
	a.SetState(mascot.Working)
	now := time.Now().Add(time.Second)
	first, err := a.Render(now)
	if err != nil {
		t.Fatal(err)
	}
	next, err := a.Render(now.Add(150 * time.Millisecond))
	if err != nil {
		t.Fatal(err)
	}
	if bytes.Equal(first.Pix, next.Pix) {
		t.Fatal("working animation returned identical frames")
	}
}

func TestUpdatesPreservePreviousFrame(t *testing.T) {
	a, err := mascot.New(mascot.Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer a.Close()
	now := time.Now().Add(time.Second)
	before, err := a.Render(now)
	if err != nil {
		t.Fatal(err)
	}
	saved := bytes.Clone(before.Pix)
	a.SetState(mascot.Working)
	a.SetMood(mascot.Happy)
	a.SetGaze(.5, .2)
	after, err := a.Render(now)
	if err != nil {
		t.Fatal(err)
	}
	if bytes.Equal(after.Pix, saved) {
		t.Fatal("updates did not change frame")
	}
	if !bytes.Equal(before.Pix, saved) {
		t.Fatal("previous image overwritten")
	}
}

func TestClose(t *testing.T) {
	a, err := mascot.New(mascot.Options{})
	if err != nil {
		t.Fatal(err)
	}
	a.Close()
	a.Close()
	if _, err := a.Render(time.Now()); err == nil {
		t.Fatal("render succeeded after close")
	}
}

func TestInvalidOptions(t *testing.T) {
	for _, opt := range []mascot.Options{{Shape: "missing"}, {Material: "missing"}, {Size: -1}, {Size: 4097}, {Bleed: -1}, {Bleed: 101}} {
		if a, err := mascot.New(opt); err == nil {
			a.Close()
			t.Errorf("accepted %+v", opt)
		}
	}
}

func TestBleedOverscan(t *testing.T) {
	a, err := mascot.New(mascot.Options{Shape: "mug", Material: mascot.Flat, Size: 180, Bleed: 40})
	if err != nil {
		t.Fatal(err)
	}
	defer a.Close()
	a.SetState(mascot.Done)
	img, err := a.Render(time.Now().Add(1200 * time.Millisecond))
	if err != nil {
		t.Fatal(err)
	}
	if img.RGBAAt(0, 0).A != 0 || img.RGBAAt(179, 179).A != 0 {
		t.Fatal("expected transparent corners with bleed")
	}
	if img.RGBAAt(90, 90).A != 255 {
		t.Fatal("expected opaque body at center")
	}
	for y := range 180 {
		for x := range 180 {
			if (x < 40 || x >= 140 || y < 40 || y >= 140) && img.RGBAAt(x, y).A > 0 {
				return
			}
		}
	}
	t.Fatal("expected done ribbons to render into the bleed region")
}

const custom = `{"version":1,"id":"custom","name":"Test","body":{"path":"M15 20 L85 20 L85 80 L15 80 Z"},"eyes":{"x":50,"y":48,"spacing":20,"scale":1}}`

func TestSilhouette(t *testing.T) {
	for _, shape := range []string{"controller", "barbell", "mug", "lightbulb", "chat", "sprout", "watering-can"} {
		s, err := mascot.NewSilhouette(shape)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.HasPrefix(s.Outline, "M") || !strings.HasSuffix(s.Outline, "Z") || s.Eyes[0].X >= s.Eyes[1].X {
			t.Errorf("%s: %+v", shape, s)
		}
	}
	s, err := mascot.NewSilhouette(custom)
	if err != nil {
		t.Fatal(err)
	}
	want := mascot.Silhouette{
		Outline: "M15 20L85 20L85 80L15 80Z",
		Eyes:    [2]mascot.Rect{{X: 38, Y: 42.5, Width: 4, Height: 11}, {X: 58, Y: 42.5, Width: 4, Height: 11}},
	}
	if s != want {
		t.Errorf("got %+v, want %+v", s, want)
	}
	for shape, msg := range map[string]string{"": "empty shape", "unicorn": "unknown shape", "{": "EOF"} {
		if _, err := mascot.NewSilhouette(shape); err == nil || !strings.Contains(err.Error(), msg) {
			t.Errorf("%q: got %v", shape, err)
		}
	}
}

func TestSilhouetteConcurrently(t *testing.T) {
	var wg sync.WaitGroup
	for range 8 {
		wg.Go(func() {
			if _, err := mascot.NewSilhouette("mug"); err != nil {
				t.Error(err)
			}
		})
	}
	wg.Wait()
}

func TestCustomDefinition(t *testing.T) {
	for definition, want := range map[string]bool{custom: true, "mug": false, "": false} {
		if got, err := mascot.IsValidDefinition(definition); err != nil || got != want {
			t.Errorf("%q: got %v, %v", definition, got, err)
		}
	}
	a, err := mascot.New(mascot.Options{Shape: custom, Size: 64})
	if err != nil {
		t.Fatal(err)
	}
	defer a.Close()
	img, err := a.Render(time.Now())
	if err != nil {
		t.Fatal(err)
	}
	if img.RGBAAt(32, 40).A != 255 {
		t.Error("the custom body is missing")
	}
}
