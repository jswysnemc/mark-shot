#include "../../src/backend/macos/ui.m"
#include "../../src/backend/macos/input.m"
#include <assert.h>
static MSEvent last;
static NSString *text;
void ms_ui_receive(const MSEvent *event) {
    last = *event;
    text = event->bytes ? [[NSString alloc] initWithBytes:event->bytes length:event->length encoding:NSUTF8StringEncoding] : nil;
}

static NSEvent *pointer(NSWindow *window, NSEventType kind, CGFloat x, CGFloat y) {
    return [NSEvent mouseEventWithType:kind location:NSMakePoint(x,y) modifierFlags:0 timestamp:123.4
                        windowNumber:window.windowNumber context:nil eventNumber:9 clickCount:1 pressure:1];
}

static void checkGeometry(void *reference, MSWindow *window) {
    MSView *view = (MSView *)window.contentView;
    [view mouseDown:pointer(window, NSEventTypeLeftMouseDown, 30, 40)];
    assert(last.kind == MSButton && (last.flags & 1) && last.x == 30 && last.y == 87);
    [view rightMouseUp:pointer(window, NSEventTypeRightMouseUp, 20, 50)];
    assert(last.kind == MSButton && !(last.flags & 1) && last.code == 1);
    [window sendEvent:pointer(window, NSEventTypeLeftMouseDown, 8, 6)];
    ms_ui_action(reference, -1);
    [window sendEvent:pointer(window, NSEventTypeLeftMouseDragged, 28, -4)];
    MSRect rect = ms_ui_frame(reference);
    assert(rect.x == 35 && rect.y == 48 && rect.w == 190 && rect.h == 127);
    [window sendEvent:pointer(window, NSEventTypeLeftMouseDown, 0, 127)];
    ms_ui_action(reference, 3 | 16);
    [window sendEvent:pointer(window, NSEventTypeLeftMouseDragged, -190, 254)];
    rect = ms_ui_frame(reference);
    assert(rect.x == -155 && rect.y == -79 && rect.w == 380 && rect.h == 254);
    ms_ui_block(reference, true);
    [window sendEvent:pointer(window, NSEventTypeLeftMouseDragged, 11, 12)];
    assert(ms_ui_frame(reference).w == 380 && !window.canBecomeKeyWindow);
    ms_ui_block(reference, false);
    assert(window.canBecomeKeyWindow);
}

static NSEvent *key(MSWindow *window, unsigned short code, NSString *characters, NSEventModifierFlags flags) {
    return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags
        timestamp:10 windowNumber:window.windowNumber context:nil characters:characters
        charactersIgnoringModifiers:characters isARepeat:NO keyCode:code];
}

static void checkKeys(MSWindow *window) {
    assert([window performKeyEquivalent:key(window, 43, @",", NSEventModifierFlagCommand)]);
    assert(last.kind == MSKey && last.code == ',' && (last.flags & NSEventModifierFlagCommand));
    [window sendEvent:key(window, 126, @"\uf700", NSEventModifierFlagFunction | NSEventModifierFlagNumericPad)];
    assert(last.kind == MSKey && last.code == NSUpArrowFunctionKey);
    [window sendEvent:key(window, 117, @"\uf728", NSEventModifierFlagFunction)];
    assert(last.kind == MSKey && last.code == NSDeleteFunctionKey);
    [window sendEvent:key(window, 122, @"\uf704", NSEventModifierFlagFunction)];
    assert(last.kind == MSKey && last.code == NSF1FunctionKey);
    NSEventModifierFlags flags = NSEventModifierFlagCommand | NSEventModifierFlagShift;
    assert([window performKeyEquivalent:key(window, 8, @"C", flags)]);
    assert(last.kind == MSKey && last.code == 'c' && (last.flags & flags) == flags);
}

static void checkModal(void *reference, MSWindow *window) {
    ms_ui_block(reference, true);
    void *child = ms_ui_create(43, MSWindowRole, "child", (MSRect){25,48,90,95}, (MSRect){0,0,10,10}, reference);
    MSWindow *dialog = (__bridge MSWindow *)child;
    assert(dialog.parentWindow == window && !dialog.visible && dialog.canBecomeKeyWindow);
    last = (MSEvent){0};
    [window performKeyEquivalent:key(window, 8, @"c", NSEventModifierFlagCommand)];
    assert(last.kind != MSKey);
    ms_ui_hide(reference);
    ms_ui_hide(child);
    assert(dialog.parentWindow == window && !window.canBecomeKeyWindow);
    ms_ui_destroy(child);
    ms_ui_block(reference, false);
    assert(window.canBecomeKeyWindow && !window.childWindows.count);
}

static void checkPixels(MSView *view) {
    NSBitmapImageRep *copy = [view bitmapImageRepForCachingDisplayInRect:view.bounds];
    [view cacheDisplayInRect:view.bounds toBitmapImageRep:copy];
    assert([copy colorAtX:2 y:2].redComponent > 0.9);
    assert([copy colorAtX:copy.pixelsWide-2 y:2].greenComponent > 0.9);
    assert([copy colorAtX:2 y:copy.pixelsHigh-2].blueComponent > 0.9);
    assert([copy colorAtX:copy.pixelsWide-2 y:copy.pixelsHigh-2].alphaComponent == 0.0);
}

int main(void) {
    @autoreleasepool {
        for (int i = 0; i < 10; ++i) ms_ui_wake();
        assert(ms_ui_init());
        assert(ms_ui_dispatch(0) == 2);
        for (int i = 0; i < 10; ++i) ms_ui_wake();
        assert(ms_ui_dispatch(0) == 2);
        int pending;
        do { pending = ms_ui_dispatch(0); } while (pending == 1);
        assert(pending == 0);
        void *reference = ms_ui_create(42, 0, "test", (MSRect){15,38,190,127}, (MSRect){0,0,10,10}, NULL);
        MSWindow *window = (__bridge MSWindow *)reference;
        assert(!window.isVisible);
        MSRect frame = ms_ui_frame(reference);
        assert(frame.x == 15 && frame.y == 38 && frame.w == 190 && frame.h == 127);
        MSView *view = (MSView *)window.contentView;
        uint8_t *bytes = ms_ui_bitmap(reference, 2, 2, false);
        assert(bytes);
        memcpy(bytes, (uint8_t[]){255,0,0,255,0,255,0,255,0,0,255,255,0,0,0,0},16);
        assert([view.pixels colorAtX:0 y:0].redComponent > 0.9);
        checkPixels(view);
        bytes = ms_ui_bitmap(reference, 2, 2, false);
        bytes[0] = 0;
        bytes[2] = 255;
        ms_ui_dirty(reference, (MSRect){0,0,1,1});
        NSBitmapImageRep *copy = [view bitmapImageRepForCachingDisplayInRect:view.bounds];
        [view cacheDisplayInRect:view.bounds toBitmapImageRep:copy];
        assert([copy colorAtX:2 y:2].blueComponent > 0.9);
        checkGeometry(reference, window);
        checkModal(reference, window);
        ms_ui_input(reference, 14, (MSRect){10,5,2,14}, "你👋", 7,7,7,NULL,0);
        checkKeys(window);
        assert(view.selectedRange.location == 3);
        [view setMarkedText:@"中🎨" selectedRange:NSMakeRange(1,2) replacementRange:NSMakeRange(NSNotFound,0)];
        assert(last.kind == MSPreedit && last.window == 42 && last.target == 14 && last.start == 3 && last.end == 7);
        assert(view.markedRange.location == 3 && view.markedRange.length == 3);
        [view insertText:@"汉字" replacementRange:NSMakeRange(NSNotFound,0)];
        assert(last.kind == MSCommit && [text isEqualToString:@"汉字"] && !view.hasMarkedText);
        [view insertText:@"好" replacementRange:NSMakeRange(1,2)];
        assert(last.before == 4 && last.after == 0);
        [view setMarkedText:@"待选" selectedRange:NSMakeRange(2,0) replacementRange:NSMakeRange(NSNotFound,0)];
        [window windowDidResignKey:[NSNotification notificationWithName:NSWindowDidResignKeyNotification object:window]];
        [view unmarkText];
        assert(last.kind == MSFocus && !last.code && !view.target && !view.hasMarkedText);
        ms_ui_destroy(reference);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 10000000),dispatch_get_global_queue(0,0),^{ ms_ui_wake(); });
        for (;;) {
            int result = ms_ui_dispatch(2);
            assert(result != 0);
            if (result == 2) break;
        }
    }
    puts("AppKit hidden-window bridge passed");
}
