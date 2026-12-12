#import "ui.h"
#import <QuartzCore/QuartzCore.h>
#include <stdatomic.h>

static const short wakeSubtype = 0x4d53;
static atomic_bool initialized, posted;
static BOOL waiting;
static NSRunningApplication *previousApplication;

bool ms_ui_init(void) {
    if (!NSThread.isMainThread) return false;
    @autoreleasepool {
        static dispatch_once_t once;
        dispatch_once(&once, ^{
            previousApplication = NSWorkspace.sharedWorkspace.frontmostApplication;
            [NSApplication sharedApplication];
            [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
            [NSApp finishLaunching];
            atomic_store(&initialized, NSApp != nil);
        });
        return NSApp != nil;
    }
}

void ms_ui_wake(void) {
    @autoreleasepool {
        if (atomic_exchange(&posted, true) || !atomic_load(&initialized)) return;
        NSEvent *event = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
            location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0 context:nil
            subtype:wakeSubtype data1:0 data2:0];
        [NSApp postEvent:event atStart:NO];
    }
}

void MSSend(MSEvent event) {
    if (!event.window) return;
    ms_ui_receive(&event);
    if (waiting) ms_ui_wake();
}

int ms_ui_dispatch(double seconds) {
    @autoreleasepool {
        if (atomic_exchange(&posted, false)) return 2;
        NSDate *deadline = seconds < 0 ? NSDate.distantFuture :
            [NSDate dateWithTimeIntervalSinceNow:seconds];
        waiting = YES;
        NSEvent *event = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:deadline
                                            inMode:NSDefaultRunLoopMode dequeue:YES];
        waiting = NO;
        if (!event) return 0;
        if (event.type == NSEventTypeApplicationDefined && event.subtype == wakeSubtype) {
            return atomic_exchange(&posted, false) ? 2 : 1;
        }
        [NSApp sendEvent:event];
        [NSApp updateWindows];
        return 1;
    }
}

void ms_ui_restore_focus(void) {
    @autoreleasepool {
        if (NSApp.active && previousApplication && !previousApplication.terminated &&
            previousApplication.processIdentifier != NSProcessInfo.processInfo.processIdentifier) {
            [NSApp yieldActivationToApplication:previousApplication];
            [previousApplication activateWithOptions:0];
        }
    }
}

NSRect MSLocal(MSRect r) {
    return NSMakeRect(r.x, r.y, r.w, r.h);
}

static NSRect flip(NSRect frame) {
    frame.origin.y = NSMaxY(NSScreen.screens.firstObject.frame) - NSMaxY(frame);
    return frame;
}

MSRect MSBounds(NSRect frame) {
    NSRect r = flip(frame);
    return (MSRect){llround(NSMinX(r)), llround(NSMinY(r)),
                    llround(NSWidth(r)), llround(NSHeight(r))};
}

static MSWindow *windowOf(void *ptr) {
    return (__bridge MSWindow *)ptr;
}

@implementation MSWindow
- (BOOL)canBecomeKeyWindow {
    return !self.blocked && self.role != MSMenuRole && self.role != MSEdgeRole;
}
- (BOOL)canBecomeMainWindow { return self.canBecomeKeyWindow; }
- (BOOL)windowShouldClose:(NSWindow *)sender {
    MSSend((MSEvent){.window=self.token, .kind=MSClose});
    return NO;
}
- (void)windowDidBecomeKey:(NSNotification *)notification {
    MSSend((MSEvent){.window=self.token, .kind=MSFocus, .code=1});
}
- (void)windowDidResignKey:(NSNotification *)notification {
    self.drag = 0;
    [(MSView *)self.contentView clearInputTarget];
    MSSend((MSEvent){.window=self.token, .kind=MSFocus});
}
- (void)windowDidResize:(NSNotification *)notification {
    MSSend((MSEvent){.window=self.token, .kind=MSResize});
}
- (void)windowDidChangeBackingProperties:(NSNotification *)notification {
    [self windowDidResize:notification];
}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    return !self.blocked && [super performKeyEquivalent:event];
}
- (void)sendEvent:(NSEvent *)event {
    if (self.blocked) return;
    if (event.type == NSEventTypeLeftMouseDown) {
        self.start = [self convertPointToScreen:event.locationInWindow];
        self.initial = self.frame;
        self.drag = 0;
    }
    if (self.drag && event.type == NSEventTypeLeftMouseDragged) {
        NSPoint pointer = [self convertPointToScreen:event.locationInWindow];
        CGFloat dx = round(pointer.x - self.start.x);
        CGFloat dy = round(pointer.y - self.start.y);
        NSRect r = self.initial;
        if (self.drag == -1) {
            r = NSOffsetRect(r, dx, dy);
        } else {
            BOOL left = self.drag & 2, bottom = self.drag & 4;
            BOOL horizontal = self.drag & 10, vertical = self.drag & 5;
            CGFloat w = NSWidth(r), h = NSHeight(r);
            CGFloat dw = horizontal ? (left ? -dx : dx) : 0;
            CGFloat dh = vertical ? (bottom ? -dy : dy) : 0;
            if (self.drag & 16) {
                CGFloat factor = 1 + (fabs(dw/w) >= fabs(dh/h) ? dw/w : dh/h);
                factor = MAX(factor, MAX(self.minSize.width/w, self.minSize.height/h));
                r.size = NSMakeSize(round(w*factor), round(h*factor));
            } else {
                r.size = NSMakeSize(MAX(self.minSize.width, w+dw), MAX(self.minSize.height, h+dh));
            }
            if (left || !horizontal) r.origin.x += round((w-NSWidth(r)) * (left ? 1 : 0.5));
            if (bottom || !vertical) r.origin.y += round((h-NSHeight(r)) * (bottom ? 1 : 0.5));
        }
        self.restore = NSZeroRect;
        if (NSWidth(r)*NSHeight(r)*pow(self.backingScaleFactor,2) <= 67108864)
            [self setFrame:r display:NO];
        return;
    }
    if (event.type == NSEventTypeLeftMouseUp) self.drag = 0;
    [super sendEvent:event];
}
@end

void *ms_ui_create(uint64_t token, int role, const char *title, MSRect bounds, MSRect minimum, void *parent) {
    @autoreleasepool {
        NSWindowStyleMask style = NSWindowStyleMaskBorderless;
        if (role == MSWindowRole) style |= NSWindowStyleMaskMiniaturizable;
        MSWindow *window = [[MSWindow alloc] initWithContentRect:flip(MSLocal(bounds))
            styleMask:style backing:NSBackingStoreBuffered defer:NO];
        if (!window) return NULL;
        window.releasedWhenClosed = NO;
        window.role = role;
        window.delegate = window;
        window.title = [NSString stringWithUTF8String:title];
        window.animationBehavior = NSWindowAnimationBehaviorNone;
        window.opaque = NO;
        window.backgroundColor = NSColor.clearColor;
        window.hasShadow = role == MSWindowRole || role == MSMenuRole;
        window.minSize = NSMakeSize(minimum.w, minimum.h);
        window.acceptsMouseMovedEvents = YES;
        window.ignoresMouseEvents = role == MSEdgeRole;
        window.collectionBehavior = NSWindowCollectionBehaviorFullScreenAuxiliary |
            (role == MSWindowRole ? NSWindowCollectionBehaviorMoveToActiveSpace :
                                   NSWindowCollectionBehaviorCanJoinAllSpaces);
        if (role != MSWindowRole) window.level = NSStatusWindowLevel + 1;
        MSView *view = [[MSView alloc] initWithFrame:NSMakeRect(0,0,bounds.w,bounds.h)];
        window.contentView = view;
        [window makeFirstResponder:view];
        [window setFrame:flip(MSLocal(bounds)) display:NO];
        window.token = token;
        if (parent) {
            MSWindow *owner = windowOf(parent);
            window.level = owner.level + 1;
            [owner addChildWindow:window ordered:NSWindowAbove];
        }
        return (__bridge_retained void *)window;
    }
}

void ms_ui_destroy(void *ptr) {
    @autoreleasepool {
        MSWindow *window = (__bridge_transfer MSWindow *)ptr;
        window.token = 0;
        window.delegate = nil;
        [window.parentWindow removeChildWindow:window];
        [window close];
    }
}

MSRect ms_ui_frame(void *ptr) {
    @autoreleasepool { return MSBounds(windowOf(ptr).frame); }
}

MSRect ms_ui_screen(void *ptr) {
    @autoreleasepool {
        NSScreen *screen = windowOf(ptr).screen ?: NSScreen.mainScreen;
        return MSBounds(windowOf(ptr).role == MSOverlayRole ? screen.frame : screen.visibleFrame);
    }
}

double ms_ui_scale(void *ptr) {
    @autoreleasepool { return windowOf(ptr).backingScaleFactor; }
}

void ms_ui_move(void *ptr, MSRect rect) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        NSRect frame = flip(MSLocal(rect));
        if (!NSEqualRects(window.frame, frame)) [window setFrame:frame display:NO];
    }
}

void ms_ui_action(void *ptr, int command) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        switch (command) {
            case -2:
                [window miniaturize:nil];
                break;
            case -3: {
                BOOL zoom = NSIsEmptyRect(window.restore);
                NSRect frame = zoom ? window.screen.visibleFrame : window.restore;
                window.restore = zoom ? window.frame : NSZeroRect;
                [window setFrame:frame display:NO];
                break;
            }
            default: window.drag = command;
        }
    }
}

void ms_ui_block(void *ptr, bool blocked) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        window.blocked = blocked;
        if (!blocked && window.visible) [window makeKeyWindow];
    }
}

void ms_ui_ignore(void *ptr, bool ignore) {
    @autoreleasepool { windowOf(ptr).ignoresMouseEvents = ignore; }
}

void ms_ui_level(void *ptr, int level) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        if (!window.parentWindow) {
            window.level = level > 0 ? NSFloatingWindowLevel + level - 1 : NSNormalWindowLevel;
        }
    }
}

void ms_ui_cursor(void *ptr, int cursor) {
    @autoreleasepool {
        MSView *view = (MSView *)windowOf(ptr).contentView;
        view.pointer = MSCursor(cursor);
        [view.pointer set];
    }
}

uint8_t *ms_ui_bitmap(void *ptr, uint32_t width, uint32_t height, bool background) {
    @autoreleasepool {
        MSView *view = (MSView *)windowOf(ptr).contentView;
        if (background && width == 0) {
            view.background = nil;
            return NULL;
        }
        if (!width || !height || (uint64_t)width * height > 67108864) return NULL;
        NSBitmapImageRep *bitmap = background ? view.background : view.pixels;
        if (bitmap.pixelsWide != width || bitmap.pixelsHigh != height) {
            bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
                pixelsWide:width pixelsHigh:height bitsPerSample:8 samplesPerPixel:4
                hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
                bitmapFormat:0 bytesPerRow:(NSInteger)width*4 bitsPerPixel:32];
            if (background) view.background = bitmap;
            else view.pixels = bitmap;
        }
        return bitmap.bitmapData;
    }
}

void ms_ui_dirty(void *ptr, MSRect dirty) {
    @autoreleasepool {
        MSView *view = (MSView *)windowOf(ptr).contentView;
        double sx = NSWidth(view.bounds) / view.pixels.pixelsWide;
        double sy = NSHeight(view.bounds) / view.pixels.pixelsHigh;
        [view setNeedsDisplayInRect:NSMakeRect(dirty.x*sx, dirty.y*sy, dirty.w*sx, dirty.h*sy)];
    }
}

void ms_ui_present(void *ptr, bool activate) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        if (window.miniaturized) return;
        if (activate && (!window.visible || window.parentWindow)) {
            [NSApp activate];
            [window makeKeyAndOrderFront:nil];
            if (window.role == MSOverlayRole) {
                NSView *view = window.contentView;
                NSPoint point = [view convertPoint:window.mouseLocationOutsideOfEventStream fromView:nil];
                if (NSPointInRect(point,view.bounds)) {
                    MSSend((MSEvent){.window=window.token,.kind=MSMotion,.x=point.x,.y=point.y});
                }
            }
        } else if (!window.visible) {
            [window orderFrontRegardless];
        }
        [window displayIfNeeded];
    }
}

void ms_ui_hide(void *ptr) {
    @autoreleasepool {
        MSWindow *window = windowOf(ptr);
        if (window.parentWindow) return;
        [window orderOut:nil];
        [CATransaction flush];
    }
}
