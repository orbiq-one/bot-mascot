// Package apple embeds an animated mascot in an AppKit view on macOS.
package apple

import (
	"image"
	"log"
	"runtime"
	"sync/atomic"
	"time"

	mascot "github.com/orbiq-one/bot-mascot/go"
	"github.com/tmc/apple/appkit"
	"github.com/tmc/apple/corefoundation"
	"github.com/tmc/apple/coregraphics"
	"github.com/tmc/apple/dispatch"
	"github.com/tmc/apple/foundation"
	"github.com/tmc/apple/objc"
)

// View displays an animated avatar. Use its methods on the main OS thread.
type View struct {
	imageView appkit.NSImageView
	stop      chan struct{}
}

// NewView creates a view and starts rendering off the main thread. The caller
// owns the avatar and should close it after closing the view.
func NewView(avatar *mascot.Avatar) *View {
	v := &View{imageView: appkit.NewNSImageView(), stop: make(chan struct{})}
	v.imageView.SetImageScaling(appkit.NSImageScaleProportionallyUpOrDown)
	go v.animate(avatar)
	return v
}

// ImageView returns the native view, borrowed until Close.
func (v *View) ImageView() appkit.NSImageView { return v.imageView }

// Close stops animation and releases the view's native resources. It does not
// wait for an in-flight render. Close is safe to call more than once.
func (v *View) Close() {
	select {
	case <-v.stop:
		return
	default:
		close(v.stop)
	}
	v.imageView.SetImage(nil)
	v.imageView.Release()
	v.imageView = appkit.NSImageView{}
}

func (v *View) animate(avatar *mascot.Avatar) {
	ticker := time.NewTicker(time.Second / 30)
	defer ticker.Stop()
	queue := dispatch.MainQueue()
	var pending atomic.Bool
	for {
		select {
		case <-v.stop:
			return
		case <-ticker.C:
		}
		// Skip frames rather than queueing work behind a busy UI.
		if !pending.CompareAndSwap(false, true) {
			continue
		}
		frame, err := avatar.Render(time.Now())
		select {
		case <-v.stop:
			return
		default:
		}
		if err != nil {
			log.Printf("mascot animation: %v", err)
			return
		}
		queue.Async(func() {
			defer pending.Store(false)
			select {
			case <-v.stop:
				return
			default:
				objc.AutoreleasePool(func() { v.show(frame) })
			}
		})
	}
}

func (v *View) show(frame *image.RGBA) {
	// NSData copies the Go pixels before returning. The provider retains that
	// native copy, so AppKit can draw after this frame has been collected.
	data := foundation.NewNSDataWithBytesLength(frame.Pix)
	runtime.KeepAlive(frame)
	if data.ID == 0 {
		return
	}
	defer data.Release()
	provider := coregraphics.CGDataProviderCreateWithCFData(corefoundation.CFDataRef(data.ID))
	if provider == 0 {
		return
	}
	defer coregraphics.CGDataProviderRelease(provider)
	space := coregraphics.CGColorSpaceCreateDeviceRGB()
	if space == 0 {
		return
	}
	defer coregraphics.CGColorSpaceRelease(space)

	w, h := frame.Bounds().Dx(), frame.Bounds().Dy()
	info := coregraphics.CGBitmapInfo(coregraphics.KCGImageAlphaPremultipliedLast) | coregraphics.KCGBitmapByteOrder32Big
	img := coregraphics.CGImageCreate(uintptr(w), uintptr(h), 8, 32, uintptr(frame.Stride), space, info, provider, nil, true, coregraphics.KCGRenderingIntentDefault)
	if img == 0 {
		return
	}
	defer coregraphics.CGImageRelease(img)
	native := appkit.NewNSImageWithCGImageSize(img, corefoundation.CGSize{Width: float64(w), Height: float64(h)})
	if native.ID != 0 {
		v.imageView.SetImage(native)
		native.Release()
	}
}
