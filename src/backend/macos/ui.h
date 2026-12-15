#import <AppKit/AppKit.h>

typedef struct { int32_t x, y; uint32_t w, h; } MSRect;
typedef struct { uint32_t offset; MSRect rect; } MSCaret;
enum { MSWindowRole, MSOverlayRole, MSMenuRole, MSPanelRole, MSEdgeRole };
enum {
    MSMotion = 1, MSButton, MSLeave, MSWheel, MSKey, MSFlags, MSFocus,
    MSResize, MSClose, MSTheme, MSPreedit, MSCommit
};
typedef struct {
    uint64_t window, target;
    uint32_t kind, code, flags, time, start, end, before, after;
    double x, y, dx, dy;
    const uint8_t *bytes;
    size_t length;
} MSEvent;

void ms_ui_receive(const MSEvent *event);
void ms_ui_wake(void);
void MSSend(MSEvent event);
MSRect MSBounds(NSRect frame);
NSRect MSLocal(MSRect bounds);
NSCursor *MSCursor(int cursor);

@interface MSWindow : NSWindow <NSWindowDelegate>
@property uint64_t token;
@property int role;
@property int drag;
@property NSPoint start;
@property NSRect initial;
@property NSRect restore;
@property BOOL blocked;
@end

@interface MSView : NSView <NSTextInputClient>
@property(strong) NSBitmapImageRep *pixels;
@property(strong) NSBitmapImageRep *background;
@property(strong) NSCursor *pointer;
@property(strong) NSTrackingArea *tracking;
@property uint64_t target;
@property(copy) NSString *surrounding;
@property NSRange selection;
@property(copy) NSString *marked;
@property NSRange caret;
@property NSRect cursorRect;
@property(copy) NSData *carets;
@property BOOL command;
- (void)clearInputTarget;
@end
