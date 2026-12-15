// Command desktop displays an animated mascot in a native AppKit window.
package main

import (
	"log"
	"runtime"

	mascot "github.com/orbiq-one/bot-mascot/go"
	"github.com/orbiq-one/bot-mascot/go/apple"
	"github.com/tmc/apple/appkit"
	"github.com/tmc/apple/corefoundation"
	"github.com/tmc/apple/foundation"
	"github.com/tmc/apple/objc"
)

// AppKit must run on the original process thread.
func init() { runtime.LockOSThread() }

func main() {
	a, err := mascot.New(mascot.Options{Shape: "mug", Material: mascot.Fluffy, Size: 512, Color: "#ff6a1a"})
	if err != nil {
		log.Fatal(err)
	}
	defer a.Close()
	a.SetState(mascot.Working)
	a.SetMood(mascot.Happy)

	objc.AutoreleasePool(func() {
		app := appkit.GetNSApplicationClass().SharedApplication()
		app.SetActivationPolicy(appkit.NSApplicationActivationPolicyRegular)
		window := appkit.NewWindowWithContentRectStyleMaskBackingDefer(
			corefoundation.CGRect{Size: corefoundation.CGSize{Width: 384, Height: 384}},
			appkit.NSWindowStyleMaskTitled|appkit.NSWindowStyleMaskClosable|appkit.NSWindowStyleMaskResizable,
			appkit.NSBackingStoreBuffered, false,
		)
		window.SetReleasedWhenClosed(false)
		defer window.Release()
		window.SetTitle("Bot Mascot")
		view := apple.NewView(a)
		defer view.Close()
		window.SetContentView(view.ImageView())

		delegate := appkit.NewNSApplicationDelegate(appkit.NSApplicationDelegateConfig{
			DidFinishLaunching: func(foundation.NSNotification) {
				window.Center()
				window.MakeKeyAndOrderFront(nil)
				app.Activate()
			},
			ShouldTerminateAfterLastWindowClosed: func(appkit.NSApplication) bool { return true },
			WillTerminate: func(foundation.NSNotification) {
				view.Close()
				a.Close()
			},
		})
		defer delegate.Release()
		app.SetDelegate(delegate)
		defer app.SetDelegate(nil)
		app.Run()
	})
}
