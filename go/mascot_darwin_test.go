package mascot_test

import (
	"bytes"
	"image"
	"testing"
	"time"

	mascot "github.com/orbiq-one/bot-mascot/go"
)

func TestMaterials(t *testing.T) {
	for _, m := range []mascot.Material{mascot.Flat, mascot.Soft, mascot.Fluffy, mascot.Glass, mascot.Matte, mascot.Metal} {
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
	for _, opt := range []mascot.Options{{Shape: "missing"}, {Material: "missing"}, {Size: -1}, {Size: 4097}} {
		if a, err := mascot.New(opt); err == nil {
			a.Close()
			t.Errorf("accepted %+v", opt)
		}
	}
}
