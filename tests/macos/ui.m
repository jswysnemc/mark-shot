#include "../../src/backend/macos/ui.m"
#include "../../src/backend/macos/input.m"
#include <assert.h>
static MSEvent last;
static NSString *text;
void ms_ui_receive(const MSEvent *event) {
    last = *event;
    text = event->bytes ? [[NSString alloc] initWithBytes:event->bytes length:event->length encoding:NSUTF8StringEncoding] : nil;
}
int main(void) {
    @autoreleasepool {
        assert(ms_ui_init());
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
        ms_ui_input(reference, 14, (MSRect){10,5,2,14}, "你👋", 7,7,7,NULL,0);
        assert(view.selectedRange.location == 3);
        [view setMarkedText:@"中🎨" selectedRange:NSMakeRange(1,2) replacementRange:NSMakeRange(NSNotFound,0)];
        assert(last.kind == MSPreedit && last.window == 42 && last.target == 14 && last.start == 3 && last.end == 7);
        assert(view.markedRange.location == 3 && view.markedRange.length == 3);
        [view insertText:@"汉字" replacementRange:NSMakeRange(NSNotFound,0)];
        assert(last.kind == MSCommit && [text isEqualToString:@"汉字"] && !view.hasMarkedText);
        [view insertText:@"好" replacementRange:NSMakeRange(1,2)];
        assert(last.before == 4 && last.after == 0);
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
