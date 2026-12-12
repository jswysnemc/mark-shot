#import "ui.h"

NSCursor *MSCursor(int cursor) {
    switch (cursor) {
        case 1: return NSCursor.crosshairCursor;
        case 2: return NSCursor.pointingHandCursor;
        case 3: {
            static NSCursor *busy;
            static dispatch_once_t once;
            dispatch_once(&once, ^{
                NSImage *image = [NSImage imageWithSystemSymbolName:@"hourglass" accessibilityDescription:nil];
                busy = [[NSCursor alloc] initWithImage:image hotSpot:NSMakePoint(5,5)];
            });
            return busy;
        }
        case 4: return NSCursor.IBeamCursor;
        case 5: return NSCursor.openHandCursor;
        case 6: return NSCursor.closedHandCursor;
        case 7: return NSCursor.rowResizeCursor;
        case 8: return NSCursor.columnResizeCursor;
        case 9: return [NSCursor frameResizeCursorFromPosition:NSCursorFrameResizePositionTopRight
                                                 inDirections:NSCursorFrameResizeDirectionsAll];
        case 10: return [NSCursor frameResizeCursorFromPosition:NSCursorFrameResizePositionTopLeft
                                                  inDirections:NSCursorFrameResizeDirectionsAll];
        default: return NSCursor.arrowCursor;
    }
}

static NSString *plain(id text) {
    return [text isKindOfClass:NSAttributedString.class] ? [text string] : text;
}

static uint32_t offset(NSString *text, NSUInteger index) {
    return (uint32_t)[[text substringToIndex:MIN(index,text.length)] lengthOfBytesUsingEncoding:NSUTF8StringEncoding];
}

static void sendText(MSEvent event, NSString *text) {
    NSData *bytes = [text dataUsingEncoding:NSUTF8StringEncoding];
    event.bytes = bytes.bytes;
    event.length = bytes.length;
    MSSend(event);
}

@implementation MSView
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (uint64_t)token { return ((MSWindow *)self.window).token; }
- (void)viewDidChangeEffectiveAppearance {
    [super viewDidChangeEffectiveAppearance];
    MSSend((MSEvent){.window=self.token, .kind=MSTheme});
}
- (void)drawRect:(NSRect)rect {
    NSGraphicsContext.currentContext.imageInterpolation = NSImageInterpolationNone;
    NSRectFillUsingOperation(rect, NSCompositingOperationClear);
    if (self.background)
        [self.background drawInRect:self.bounds fromRect:NSZeroRect operation:NSCompositingOperationCopy
                           fraction:1 respectFlipped:YES hints:nil];
    [self.pixels drawInRect:self.bounds fromRect:NSZeroRect operation:NSCompositingOperationSourceOver
                   fraction:1 respectFlipped:YES hints:nil];
}
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.tracking) [self removeTrackingArea:self.tracking];
    self.tracking = [[NSTrackingArea alloc] initWithRect:NSZeroRect options:
        NSTrackingActiveAlways | NSTrackingInVisibleRect | NSTrackingMouseEnteredAndExited |
        NSTrackingMouseMoved | NSTrackingCursorUpdate owner:self userInfo:nil];
    [self addTrackingArea:self.tracking];
}
- (void)cursorUpdate:(NSEvent *)event { [(self.pointer ?: NSCursor.arrowCursor) set]; }
- (MSEvent)pointerEvent:(NSEvent *)event kind:(uint32_t)kind {
    NSPoint point = [self convertPoint:event.locationInWindow fromView:nil];
    return (MSEvent){.window=self.token, .kind=kind, .x=point.x, .y=point.y,
        .time=(uint32_t)(uint64_t)(event.timestamp*1000), .flags=(uint32_t)(event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask)};
}
- (void)mouseMoved:(NSEvent *)event { MSSend([self pointerEvent:event kind:MSMotion]); }
- (void)mouseEntered:(NSEvent *)event { [self cursorUpdate:event]; [self mouseMoved:event]; }
- (void)mouseExited:(NSEvent *)event { MSSend([self pointerEvent:event kind:MSLeave]); }
- (void)mouseDragged:(NSEvent *)event { [self mouseMoved:event]; }
- (void)rightMouseDragged:(NSEvent *)event { [self mouseMoved:event]; }
- (void)otherMouseDragged:(NSEvent *)event { [self mouseMoved:event]; }
- (void)button:(NSEvent *)event down:(BOOL)down {
    MSEvent raw = [self pointerEvent:event kind:MSButton];
    raw.code = event.type == NSEventTypeRightMouseDown || event.type == NSEventTypeRightMouseUp ?
        1 : (uint32_t)event.buttonNumber;
    if (down) raw.flags |= 1;
    MSSend(raw);
}
- (void)mouseDown:(NSEvent *)event { [self button:event down:YES]; }
- (void)mouseUp:(NSEvent *)event { [self button:event down:NO]; }
- (void)rightMouseDown:(NSEvent *)event { [self button:event down:YES]; }
- (void)rightMouseUp:(NSEvent *)event { [self button:event down:NO]; }
- (void)otherMouseDown:(NSEvent *)event { [self button:event down:YES]; }
- (void)otherMouseUp:(NSEvent *)event { [self button:event down:NO]; }
- (void)scrollWheel:(NSEvent *)event {
    MSEvent raw = [self pointerEvent:event kind:MSWheel];
    raw.dx = event.scrollingDeltaX;
    raw.dy = event.scrollingDeltaY;
    raw.code = event.hasPreciseScrollingDeltas;
    MSSend(raw);
}
- (void)flagsChanged:(NSEvent *)event {
    MSSend((MSEvent){.window=self.token, .kind=MSFlags, .flags=(uint32_t)(event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask)});
}
- (void)key:(NSEvent *)event down:(BOOL)down {
    NSString *base = event.charactersIgnoringModifiers;
    unichar code = base.length ? [base characterAtIndex:0] : 0;
    if (code < NSUpArrowFunctionKey || code > NSModeSwitchFunctionKey)
        base = [event charactersByApplyingModifiers:0] ?: base;
    MSEvent raw = {.window=self.token, .kind=MSKey, .flags=(uint32_t)(event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask),
                   .code=base.length ? [base characterAtIndex:0] : 0};
    if (down) raw.flags |= 1;
    sendText(raw, event.characters);
}
- (void)keyDown:(NSEvent *)event {
    if (self.target && !(event.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagControl))) {
        self.command = NO;
        [self interpretKeyEvents:@[event]];
        if (!self.command) return;
    }
    [self key:event down:YES];
}
- (void)keyUp:(NSEvent *)event { [self key:event down:NO]; }
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    if (!(event.modifierFlags & NSEventModifierFlagCommand)) return NO;
    [self key:event down:YES];
    return YES;
}
- (void)doCommandBySelector:(SEL)selector { self.command = YES; }

- (void)deliver:(NSString *)text kind:(uint32_t)kind replacement:(NSRange)range {
    if (!self.target) return;
    MSEvent raw = {.window=self.token, .target=self.target, .kind=kind};
    if (kind == MSPreedit) {
        raw.start = offset(text, self.caret.location);
        raw.end = offset(text, NSMaxRange(self.caret));
    }
    if (!self.hasMarkedText && !self.selection.length && range.location <= self.selection.location &&
        range.length <= self.surrounding.length - range.location && NSMaxRange(range) >= self.selection.location) {
        uint32_t cursor = offset(self.surrounding, self.selection.location);
        raw.before = cursor - offset(self.surrounding, range.location);
        raw.after = offset(self.surrounding, NSMaxRange(range)) - cursor;
    }
    sendText(raw, text);
}
- (void)insertText:(id)string replacementRange:(NSRange)range {
    [self deliver:plain(string) kind:MSCommit replacement:range];
    self.marked = nil;
}
- (void)setMarkedText:(id)string selectedRange:(NSRange)caret replacementRange:(NSRange)range {
    if (!self.target) return;
    NSString *text = plain(string);
    self.caret = caret.location <= text.length && caret.length <= text.length - caret.location ?
        caret : NSMakeRange(text.length,0);
    [self deliver:text kind:MSPreedit replacement:range];
    self.marked = text;
}
- (void)clearInputTarget {
    if (!self.target) return;
    self.target = 0;
    self.marked = nil;
    [self.inputContext discardMarkedText];
}
- (void)unmarkText {
    if (self.hasMarkedText)
        [self insertText:self.marked replacementRange:NSMakeRange(NSNotFound,0)];
}
- (BOOL)hasMarkedText { return self.marked.length > 0; }
- (NSRange)markedRange {
    return self.hasMarkedText ? NSMakeRange(self.selection.location,self.marked.length) :
        NSMakeRange(NSNotFound,0);
}
- (NSRange)selectedRange {
    return self.hasMarkedText ? NSMakeRange(self.selection.location+self.caret.location,self.caret.length) :
        self.selection;
}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    NSString *text = self.surrounding;
    if (self.hasMarkedText) text = [text stringByReplacingCharactersInRange:self.selection withString:self.marked];
    if (!text || range.location >= text.length) return nil;
    range.length = MIN(range.length, text.length - range.location);
    if (actual) *actual = range;
    return [[NSAttributedString alloc] initWithString:[text substringWithRange:range]];
}
- (NSArray<NSAttributedStringKey> *)validAttributesForMarkedText { return @[]; }
- (NSInteger)windowLevel { return self.window.level; }
- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actual {
    NSRect rect = self.cursorRect;
    NSUInteger index = self.selectedRange.location;
    const MSCaret *points = self.carets.bytes;
    for (size_t i = 0; i < self.carets.length/sizeof(MSCaret); ++i) {
        if (range.location == self.selection.location + points[i].offset) {
            rect = MSLocal(points[i].rect);
            index = range.location;
            break;
        }
    }
    if (actual) *actual = NSMakeRange(index,0);
    return [self.window convertRectToScreen:[self convertRect:rect toView:nil]];
}
- (NSUInteger)characterIndexForPoint:(NSPoint)point {
    NSPoint local = [self convertPoint:[self.window convertPointFromScreen:point] fromView:nil];
    const MSCaret *points = self.carets.bytes;
    NSUInteger index = self.selectedRange.location;
    CGFloat distance = CGFLOAT_MAX;
    for (size_t i = 0; i < self.carets.length/sizeof(MSCaret); ++i) {
        NSRect rect = MSLocal(points[i].rect);
        CGFloat d = hypot(local.x - NSMinX(rect), local.y - NSMidY(rect));
        if (d < distance) {
            distance = d;
            index = self.selection.location + points[i].offset;
        }
    }
    return index;
}
@end

void ms_ui_input(void *ptr, uint64_t target, MSRect cursor, const char *text, size_t length,
                 size_t begin, size_t end, const MSCaret *points, size_t count) {
    @autoreleasepool {
        MSView *view = (MSView *)((__bridge MSWindow *)ptr).contentView;
        if (view.target != target) [view clearInputTarget];
        view.target = target;
        view.cursorRect = MSLocal(cursor);
        view.carets = [NSData dataWithBytes:points length:count*sizeof(MSCaret)];
        view.surrounding = [[NSString alloc] initWithBytes:text length:length encoding:NSUTF8StringEncoding];
        NSUInteger a = [[NSString alloc] initWithBytes:text length:begin encoding:NSUTF8StringEncoding].length;
        NSUInteger b = [[NSString alloc] initWithBytes:text length:end encoding:NSUTF8StringEncoding].length;
        view.selection = NSMakeRange(a,b-a);
        if (target) [view.inputContext invalidateCharacterCoordinates];
    }
}
