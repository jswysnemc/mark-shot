#import <AppKit/AppKit.h>

typedef void (*MSWindowVisitor)(void *, double, double, double, double);

static CGWindowID visit_windows(pid_t front, void *context, MSWindowVisitor append) {
    NSArray *list = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    for (NSDictionary *window in list) {
        pid_t pid = [window[(id)kCGWindowOwnerPID] intValue];
        NSInteger layer = [window[(id)kCGWindowLayer] integerValue];
        if (pid == getpid() || layer < 0 || layer >= CGWindowLevelForKey(kCGMainMenuWindowLevelKey)
            || [window[(id)kCGWindowAlpha] doubleValue] <= 0) continue;
        CGRect rect;
        if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)window[(id)kCGWindowBounds],
                                                     &rect)
            || rect.size.width <= 1 || rect.size.height <= 1) continue;
        if (append) {
            append(context, rect.origin.x, rect.origin.y, rect.size.width, rect.size.height);
        } else if (pid == front && (layer == NSNormalWindowLevel || layer == NSModalPanelWindowLevel)) {
            return [window[(id)kCGWindowNumber] unsignedIntValue];
        }
    }
    return kCGNullWindowID;
}

CGWindowID ms_macos_active_window(void) {
    @autoreleasepool {
        pid_t front = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        return front > 0 ? visit_windows(front, NULL, NULL) : kCGNullWindowID;
    }
}

void ms_macos_window_list(void *context, MSWindowVisitor append) {
    @autoreleasepool {
        visit_windows(0, context, append);
    }
}
