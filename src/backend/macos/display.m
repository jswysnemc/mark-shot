#import <AppKit/AppKit.h>

void ms_macos_displays(void *context, void (*append)(void *, uint32_t, const char *,
                                                  int32_t, int32_t, int32_t, int32_t, float, float)) {
    @autoreleasepool {
        for (NSScreen *screen in NSScreen.screens) {
            CGDirectDisplayID display = [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
            CGRect frame = CGDisplayBounds(display);
            if (CGRectIsEmpty(frame) || !CGDisplayIsActive(display)) continue;
            append(context, display, screen.localizedName.UTF8String, frame.origin.x, frame.origin.y,
                   frame.size.width, frame.size.height, screen.backingScaleFactor, screen.safeAreaInsets.top);
        }
    }
}

bool ms_macos_pointer_location(int32_t *x, int32_t *y) {
    CGEventRef event = CGEventCreate(NULL);
    if (!event) return false;
    CGPoint point = CGEventGetLocation(event);
    CFRelease(event);
    *x = floor(point.x);
    *y = floor(point.y);
    return true;
}
